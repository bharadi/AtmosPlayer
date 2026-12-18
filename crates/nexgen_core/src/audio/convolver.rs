use anyhow::Result;
use realfft::{num_complex::Complex, RealFftPlanner, RealToComplex, ComplexToReal};
use std::path::Path;
use std::sync::Arc;

use crate::audio::io::{decode_audio_file, resample_stereo};

const BLOCK_SIZE: usize = 1024;
const FFT_SIZE: usize = BLOCK_SIZE * 2;

/// Zero-allocation (in `process_block`) Uniform Partitioned FFT Overlap-Save Convolver
/// for Headphone AutoEQ, Room Correction, and Acoustic Space Impulse Responses (.wav/.flac).
pub struct ImpulseConvolver {
    r2c: Arc<dyn RealToComplex<f32>>,
    c2r: Arc<dyn ComplexToReal<f32>>,
    ir_parts_l: Vec<Vec<Complex<f32>>>,
    ir_parts_r: Vec<Vec<Complex<f32>>>,
    fdl_l: Vec<Vec<Complex<f32>>>,
    fdl_r: Vec<Vec<Complex<f32>>>,
    fdl_pos: usize,
    in_buf_l: Vec<f32>,
    in_buf_r: Vec<f32>,
    in_fill: usize,
    out_fifo_l: Vec<f32>,
    out_fifo_r: Vec<f32>,
    out_read_pos: usize,
    // Pre-allocated scratch buffers (zero allocation in audio thread)
    time_scratch: Vec<f32>,
    freq_scratch: Vec<Complex<f32>>,
    accum_freq: Vec<Complex<f32>>,
    fft_scratch: Vec<Complex<f32>>,
    pub ir_name: Option<String>,
    pub sample_rate: u32,
}

impl ImpulseConvolver {
    pub fn new(sample_rate: u32) -> Self {
        let mut planner = RealFftPlanner::<f32>::new();
        let r2c = planner.plan_fft_forward(FFT_SIZE);
        let c2r = planner.plan_fft_inverse(FFT_SIZE);
        let bins = FFT_SIZE / 2 + 1;
        let scratch_len = r2c.get_scratch_len().max(c2r.get_scratch_len());

        Self {
            r2c,
            c2r,
            ir_parts_l: Vec::new(),
            ir_parts_r: Vec::new(),
            fdl_l: Vec::new(),
            fdl_r: Vec::new(),
            fdl_pos: 0,
            in_buf_l: vec![0.0; FFT_SIZE],
            in_buf_r: vec![0.0; FFT_SIZE],
            in_fill: 0,
            out_fifo_l: vec![0.0; BLOCK_SIZE],
            out_fifo_r: vec![0.0; BLOCK_SIZE],
            out_read_pos: BLOCK_SIZE,
            time_scratch: vec![0.0; FFT_SIZE],
            freq_scratch: vec![Complex::new(0.0, 0.0); bins],
            accum_freq: vec![Complex::new(0.0, 0.0); bins],
            fft_scratch: vec![Complex::new(0.0, 0.0); scratch_len],
            ir_name: None,
            sample_rate,
        }
    }

    pub fn is_loaded(&self) -> bool {
        !self.ir_parts_l.is_empty()
    }

    pub fn load_ir_file(&mut self, path: &Path, target_sr: u32) -> Result<()> {
        let mut buf = decode_audio_file(path)?;
        if buf.sample_rate != target_sr {
            buf = resample_stereo(buf, target_sr)?;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("IR")
            .to_string();
        self.load_ir_samples(&buf.left, &buf.right, target_sr, Some(name));
        Ok(())
    }

    pub fn load_ir_samples(&mut self, ir_l: &[f32], ir_r: &[f32], sr: u32, name: Option<String>) {
        self.sample_rate = sr;
        self.ir_name = name;
        let max_len = (sr as usize * 2).min(65_536);
        let len = ir_l.len().min(ir_r.len()).min(max_len);
        if len == 0 {
            self.ir_parts_l.clear();
            self.ir_parts_r.clear();
            return;
        }

        // Normalize IR total RMS energy so convolution preserves loudness
        let energy: f32 = ir_l[..len].iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
        let norm = (1.0 / energy).min(4.0);

        let num_parts = len.div_ceil(BLOCK_SIZE);
        let bins = FFT_SIZE / 2 + 1;
        self.ir_parts_l = Vec::with_capacity(num_parts);
        self.ir_parts_r = Vec::with_capacity(num_parts);

        for p in 0..num_parts {
            let start = p * BLOCK_SIZE;
            let end = (start + BLOCK_SIZE).min(len);

            self.time_scratch.fill(0.0);
            for (i, &v) in ir_l[start..end].iter().enumerate() {
                self.time_scratch[i] = v * norm;
            }
            let mut spec_l = vec![Complex::new(0.0, 0.0); bins];
            let _ = self.r2c.process_with_scratch(&mut self.time_scratch, &mut spec_l, &mut self.fft_scratch);
            self.ir_parts_l.push(spec_l);

            self.time_scratch.fill(0.0);
            for (i, &v) in ir_r[start..end].iter().enumerate() {
                self.time_scratch[i] = v * norm;
            }
            let mut spec_r = vec![Complex::new(0.0, 0.0); bins];
            let _ = self.r2c.process_with_scratch(&mut self.time_scratch, &mut spec_r, &mut self.fft_scratch);
            self.ir_parts_r.push(spec_r);
        }

        self.fdl_l = vec![vec![Complex::new(0.0, 0.0); bins]; num_parts];
        self.fdl_r = vec![vec![Complex::new(0.0, 0.0); bins]; num_parts];
        self.fdl_pos = 0;
        self.in_buf_l.fill(0.0);
        self.in_buf_r.fill(0.0);
        self.in_fill = 0;
        self.out_fifo_l.fill(0.0);
        self.out_fifo_r.fill(0.0);
        self.out_read_pos = BLOCK_SIZE;
    }

    /// Zero-allocation real-time block convolution with wet/dry mix.
    pub fn process_block(&mut self, left: &mut [f32], right: &mut [f32], wet: f32) {
        if !self.is_loaded() || wet <= 0.001 {
            return;
        }
        let n = left.len().min(right.len());
        let wet = wet.clamp(0.0, 1.0);
        let dry = 1.0 - wet;

        for i in 0..n {
            let dl = left[i];
            let dr = right[i];

            self.in_buf_l[BLOCK_SIZE + self.in_fill] = dl;
            self.in_buf_r[BLOCK_SIZE + self.in_fill] = dr;
            self.in_fill += 1;

            let conv_l = if self.out_read_pos < BLOCK_SIZE {
                self.out_fifo_l[self.out_read_pos]
            } else {
                0.0
            };
            let conv_r = if self.out_read_pos < BLOCK_SIZE {
                self.out_fifo_r[self.out_read_pos]
            } else {
                0.0
            };
            self.out_read_pos += 1;

            left[i] = (dl * dry + conv_l * wet).clamp(-1.0, 1.0);
            right[i] = (dr * dry + conv_r * wet).clamp(-1.0, 1.0);

            if self.in_fill == BLOCK_SIZE {
                self.convolve_partition();
                // Shift input overlap buffer left by BLOCK_SIZE
                self.in_buf_l.copy_within(BLOCK_SIZE..FFT_SIZE, 0);
                self.in_buf_r.copy_within(BLOCK_SIZE..FFT_SIZE, 0);
                self.in_fill = 0;
                self.out_read_pos = 0;
            }
        }
    }

    fn convolve_partition(&mut self) {
        let num_parts = self.ir_parts_l.len();
        let bins = FFT_SIZE / 2 + 1;
        let inv_scale = 1.0 / FFT_SIZE as f32;

        // Forward FFT of input Left -> fdl_l[fdl_pos]
        self.time_scratch.copy_from_slice(&self.in_buf_l);
        let _ = self.r2c.process_with_scratch(
            &mut self.time_scratch,
            &mut self.fdl_l[self.fdl_pos],
            &mut self.fft_scratch,
        );

        // Forward FFT of input Right -> fdl_r[fdl_pos]
        self.time_scratch.copy_from_slice(&self.in_buf_r);
        let _ = self.r2c.process_with_scratch(
            &mut self.time_scratch,
            &mut self.fdl_r[self.fdl_pos],
            &mut self.fft_scratch,
        );

        // Accumulate Left partitions
        self.accum_freq.fill(Complex::new(0.0, 0.0));
        for p in 0..num_parts {
            let f_idx = (self.fdl_pos + num_parts - p) % num_parts;
            let fdl = &self.fdl_l[f_idx];
            let ir = &self.ir_parts_l[p];
            for b in 0..bins {
                self.accum_freq[b] += fdl[b] * ir[b];
            }
        }
        let _ = self.c2r.process_with_scratch(
            &mut self.accum_freq,
            &mut self.time_scratch,
            &mut self.fft_scratch,
        );
        for i in 0..BLOCK_SIZE {
            self.out_fifo_l[i] = self.time_scratch[BLOCK_SIZE + i] * inv_scale;
        }

        // Accumulate Right partitions
        self.accum_freq.fill(Complex::new(0.0, 0.0));
        for p in 0..num_parts {
            let f_idx = (self.fdl_pos + num_parts - p) % num_parts;
            let fdl = &self.fdl_r[f_idx];
            let ir = &self.ir_parts_r[p];
            for b in 0..bins {
                self.accum_freq[b] += fdl[b] * ir[b];
            }
        }
        let _ = self.c2r.process_with_scratch(
            &mut self.accum_freq,
            &mut self.time_scratch,
            &mut self.fft_scratch,
        );
        for i in 0..BLOCK_SIZE {
            self.out_fifo_r[i] = self.time_scratch[BLOCK_SIZE + i] * inv_scale;
        }

        self.fdl_pos = (self.fdl_pos + 1) % num_parts;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convolver_identity_impulse_preserves_signal() {
        let mut conv = ImpulseConvolver::new(44_100);
        let mut ir = vec![0.0_f32; 256];
        ir[0] = 1.0;
        conv.load_ir_samples(&ir, &ir, 44_100, Some("Dirac".into()));
        assert!(conv.is_loaded());

        let mut l = vec![0.25_f32; 2048];
        let mut r = vec![-0.25_f32; 2048];
        conv.process_block(&mut l, &mut r, 1.0);
        // After the 1-block latency (1024 samples), output matches input
        assert!((l[1500] - 0.25).abs() < 1e-3);
        assert!((r[1500] + 0.25).abs() < 1e-3);
    }
}
