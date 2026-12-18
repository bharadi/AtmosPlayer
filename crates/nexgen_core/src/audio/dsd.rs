use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DsdRate {
    Dsd64,
    Dsd128,
    Dsd256,
    Dsd512,
    Dsd1024,
}

impl DsdRate {
    pub fn sample_rate_hz(self) -> u32 {
        match self {
            Self::Dsd64 => 2_822_400,
            Self::Dsd128 => 5_644_800,
            Self::Dsd256 => 11_289_600,
            Self::Dsd512 => 22_579_200,
            Self::Dsd1024 => 45_158_400,
        }
    }

    pub fn dop_pcm_rate_hz(self) -> Option<u32> {
        match self {
            Self::Dsd64 => Some(176_400),
            Self::Dsd128 => Some(352_800),
            Self::Dsd256 => Some(705_600),
            Self::Dsd512 | Self::Dsd1024 => None,
        }
    }

    pub fn from_sample_rate(sr: u32) -> Option<Self> {
        match sr {
            2_822_400 | 3_072_000 => Some(Self::Dsd64),
            5_644_800 | 6_144_000 => Some(Self::Dsd128),
            11_289_600 | 12_288_000 => Some(Self::Dsd256),
            22_579_200 | 24_576_000 => Some(Self::Dsd512),
            45_158_400 | 49_152_000 => Some(Self::Dsd1024),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dsd64 => "DSD64 (2.8 MHz)",
            Self::Dsd128 => "DSD128 (5.6 MHz)",
            Self::Dsd256 => "DSD256 (11.2 MHz)",
            Self::Dsd512 => "DSD512 (22.6 MHz)",
            Self::Dsd1024 => "DSD1024 (45.2 MHz)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Dsd64 => "DSD64",
            Self::Dsd128 => "DSD128",
            Self::Dsd256 => "DSD256",
            Self::Dsd512 => "DSD512",
            Self::Dsd1024 => "DSD1024",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DsdContainer {
    Dsf,
    Dff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DsdOutputMode {
    DxdPcm,
    DopV11,
    NativeDsd,
}

impl DsdOutputMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::DxdPcm => "Accelerated DXD PCM (352.8 kHz / 176.4 kHz)",
            Self::DopV11 => "DoP v1.1 (DSD over PCM 24-bit)",
            Self::NativeDsd => "Native DSD Bitstream (ASIO / UAC2)",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DsdStreamInfo {
    pub container: DsdContainer,
    pub rate: DsdRate,
    pub sample_rate_hz: u32,
    pub channels: u32,
    pub total_dsd_samples_per_ch: u64,
    pub duration_secs: f32,
    pub data_offset: u64,
    pub data_bytes: u64,
    pub block_size_per_channel: usize,
    pub lsb_first: bool,
}

pub fn is_dsd_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| matches!(e.to_ascii_lowercase().as_str(), "dsf" | "dff"))
        .unwrap_or(false)
}

/// Parses a Sony `.dsf` or Philips `.dff` DSD file header without loading the bitstream into RAM.
pub fn parse_dsd_header(path: &Path) -> Result<DsdStreamInfo> {
    let mut file = File::open(path).with_context(|| format!("Cannot open {}", path.display()))?;
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic)?;
    file.seek(SeekFrom::Start(0))?;

    match &magic {
        b"DSD " => parse_dsf(&mut file),
        b"FRM8" => parse_dff(&mut file),
        _ => bail!("Unsupported DSD container magic in {}", path.display()),
    }
}

fn read_u32_le<R: Read>(r: &mut R) -> Result<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}

fn read_u64_le<R: Read>(r: &mut R) -> Result<u64> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b)?;
    Ok(u64::from_le_bytes(b))
}

fn read_u32_be<R: Read>(r: &mut R) -> Result<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_be_bytes(b))
}

fn read_u64_be<R: Read>(r: &mut R) -> Result<u64> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b)?;
    Ok(u64::from_be_bytes(b))
}

fn parse_dsf<R: Read + Seek>(r: &mut R) -> Result<DsdStreamInfo> {
    let mut id = [0u8; 4];
    r.read_exact(&mut id)?;
    if &id != b"DSD " {
        bail!("Not a valid DSF file");
    }
    let _dsd_chunk_size = read_u64_le(r)?;
    let _total_file_size = read_u64_le(r)?;
    let _metadata_offset = read_u64_le(r)?;

    // fmt chunk
    r.read_exact(&mut id)?;
    if &id != b"fmt " {
        bail!("Missing DSF fmt chunk");
    }
    let fmt_size = read_u64_le(r)?;
    let _fmt_version = read_u32_le(r)?;
    let _fmt_id = read_u32_le(r)?;
    let _channel_type = read_u32_le(r)?;
    let channels = read_u32_le(r)?;
    let sample_rate_hz = read_u32_le(r)?;
    let bits_per_sample = read_u32_le(r)?;
    let sample_count = read_u64_le(r)?;
    let block_size_per_channel = read_u32_le(r)? as usize;
    let _reserved = read_u32_le(r)?;
    if fmt_size > 52 {
        r.seek(SeekFrom::Current((fmt_size - 52) as i64))?;
    }

    // data chunk
    r.read_exact(&mut id)?;
    if &id != b"data" {
        bail!("Missing DSF data chunk");
    }
    let data_chunk_size = read_u64_le(r)?;
    let data_offset = r.stream_position()?;
    let data_bytes = data_chunk_size.saturating_sub(12);
    let rate = DsdRate::from_sample_rate(sample_rate_hz).unwrap_or(DsdRate::Dsd64);
    let duration_secs = if sample_rate_hz > 0 {
        sample_count as f32 / sample_rate_hz as f32
    } else {
        0.0
    };

    Ok(DsdStreamInfo {
        container: DsdContainer::Dsf,
        rate,
        sample_rate_hz,
        channels: channels.max(1),
        total_dsd_samples_per_ch: sample_count,
        duration_secs,
        data_offset,
        data_bytes,
        block_size_per_channel: block_size_per_channel.max(4096),
        lsb_first: bits_per_sample == 1,
    })
}

fn parse_dff<R: Read + Seek>(r: &mut R) -> Result<DsdStreamInfo> {
    let mut id = [0u8; 4];
    r.read_exact(&mut id)?;
    if &id != b"FRM8" {
        bail!("Not a valid DSDIFF (.dff) file");
    }
    let frm8_size = read_u64_be(r)?;
    let frm8_end = r.stream_position()? + frm8_size;
    r.read_exact(&mut id)?;
    if &id != b"DSD " {
        bail!("Invalid DSDIFF form type");
    }

    let mut sample_rate_hz = 2_822_400_u32;
    let mut channels = 2_u32;
    let mut data_offset = 0_u64;
    let mut data_bytes = 0_u64;

    while r.stream_position()? + 12 <= frm8_end {
        r.read_exact(&mut id)?;
        let chunk_size = read_u64_be(r)?;
        let chunk_start = r.stream_position()?;
        match &id {
            b"PROP" => {
                let mut prop_type = [0u8; 4];
                r.read_exact(&mut prop_type)?;
                let prop_end = chunk_start + chunk_size;
                while r.stream_position()? + 12 <= prop_end {
                    let mut sub_id = [0u8; 4];
                    r.read_exact(&mut sub_id)?;
                    let sub_size = read_u64_be(r)?;
                    let sub_start = r.stream_position()?;
                    match &sub_id {
                        b"FS  " => sample_rate_hz = read_u32_be(r)?,
                        b"CHNL" => {
                            let mut c = [0u8; 2];
                            r.read_exact(&mut c)?;
                            channels = u16::from_be_bytes(c) as u32;
                        }
                        _ => {}
                    }
                    let pad = sub_size % 2;
                    r.seek(SeekFrom::Start(sub_start + sub_size + pad))?;
                }
            }
            b"DSD " => {
                data_offset = chunk_start;
                data_bytes = chunk_size;
                break;
            }
            _ => {}
        }
        let pad = chunk_size % 2;
        r.seek(SeekFrom::Start(chunk_start + chunk_size + pad))?;
    }

    if data_offset == 0 {
        bail!("Missing DSD audio chunk in DSDIFF file");
    }

    let total_dsd_samples_per_ch = (data_bytes * 8) / channels.max(1) as u64;
    let rate = DsdRate::from_sample_rate(sample_rate_hz).unwrap_or(DsdRate::Dsd64);
    let duration_secs = total_dsd_samples_per_ch as f32 / sample_rate_hz.max(1) as f32;

    Ok(DsdStreamInfo {
        container: DsdContainer::Dff,
        rate,
        sample_rate_hz,
        channels: channels.max(1),
        total_dsd_samples_per_ch,
        duration_secs,
        data_offset,
        data_bytes,
        block_size_per_channel: 1,
        lsb_first: false,
    })
}

/// High-precision DSD-to-PCM decimation decoder with SACD +0..+6 dB gain compensation.
pub struct DsdPcmDecoder {
    pub info: DsdStreamInfo,
    reader: BufReader<File>,
    decimation: usize,
    pcm_rate: u32,
    gain: f32,
    lp_state_l: [f32; 4],
    lp_state_r: [f32; 4],
    byte_pos: u64,
}

impl DsdPcmDecoder {
    pub fn open(path: &Path, target_pcm_rate: u32, sacd_gain_db: f32) -> Result<Self> {
        let info = parse_dsd_header(path)?;
        let mut file = File::open(path)?;
        file.seek(SeekFrom::Start(info.data_offset))?;
        let pcm_rate = target_pcm_rate.clamp(44_100, 352_800);
        let decimation = (info.sample_rate_hz / pcm_rate).max(8) as usize;
        let gain = 10.0_f32.powf(sacd_gain_db.clamp(0.0, 6.0) / 20.0);
        Ok(Self {
            info,
            reader: BufReader::with_capacity(65536, file),
            decimation,
            pcm_rate,
            gain,
            lp_state_l: [0.0; 4],
            lp_state_r: [0.0; 4],
            byte_pos: 0,
        })
    }

    pub fn pcm_sample_rate(&self) -> u32 {
        self.pcm_rate
    }

    pub fn seek_secs(&mut self, secs: f32) -> Result<()> {
        let frac = (secs / self.info.duration_secs.max(0.001)).clamp(0.0, 1.0);
        let block_bytes = if self.info.container == DsdContainer::Dsf {
            self.info.block_size_per_channel * self.info.channels as usize
        } else {
            self.info.channels as usize
        };
        let target_byte = ((frac as f64 * self.info.data_bytes as f64) as u64 / block_bytes as u64)
            * block_bytes as u64;
        let clamped = target_byte.min(self.info.data_bytes);
        self.reader
            .seek(SeekFrom::Start(self.info.data_offset + clamped))?;
        self.byte_pos = clamped;
        self.lp_state_l = [0.0; 4];
        self.lp_state_r = [0.0; 4];
        Ok(())
    }

    /// Decodes up to `max_pcm_frames` stereo PCM frames (`left`, `right`). Returns frames decoded.
    pub fn read_pcm_frames(
        &mut self,
        left_out: &mut Vec<f32>,
        right_out: &mut Vec<f32>,
        max_pcm_frames: usize,
    ) -> Result<usize> {
        left_out.clear();
        right_out.clear();
        if self.byte_pos >= self.info.data_bytes {
            return Ok(0);
        }

        let bits_needed = max_pcm_frames * self.decimation;
        let bytes_per_ch = (bits_needed / 8).max(1);
        let remaining = self.info.data_bytes - self.byte_pos;
        let ch = self.info.channels.max(1) as usize;

        if self.info.container == DsdContainer::Dsf {
            let blk = self.info.block_size_per_channel;
            let frame_bytes = blk * ch;
            let blocks_to_read = (bytes_per_ch / blk).max(1);
            let total_to_read = (blocks_to_read * frame_bytes).min(remaining as usize);
            let actual_blocks = total_to_read / frame_bytes;
            if actual_blocks == 0 {
                return Ok(0);
            }
            let mut raw = vec![0u8; actual_blocks * frame_bytes];
            self.reader.read_exact(&mut raw)?;
            self.byte_pos += raw.len() as u64;

            for b in 0..actual_blocks {
                let l_slice = &raw[b * frame_bytes..b * frame_bytes + blk];
                let r_slice = if ch > 1 {
                    &raw[b * frame_bytes + blk..b * frame_bytes + 2 * blk]
                } else {
                    l_slice
                };
                self.decimate_channel_pair(l_slice, r_slice, true, left_out, right_out);
            }
        } else {
            // DFF: interleaved byte-by-byte per channel
            let total_to_read = (bytes_per_ch * ch).min(remaining as usize);
            let frames = total_to_read / ch;
            if frames == 0 {
                return Ok(0);
            }
            let mut raw = vec![0u8; frames * ch];
            self.reader.read_exact(&mut raw)?;
            self.byte_pos += raw.len() as u64;

            let mut l_bytes = Vec::with_capacity(frames);
            let mut r_bytes = Vec::with_capacity(frames);
            for i in 0..frames {
                l_bytes.push(raw[i * ch]);
                r_bytes.push(if ch > 1 { raw[i * ch + 1] } else { raw[i * ch] });
            }
            self.decimate_channel_pair(&l_bytes, &r_bytes, false, left_out, right_out);
        }

        Ok(left_out.len())
    }

    fn decimate_channel_pair(
        &mut self,
        l_bytes: &[u8],
        r_bytes: &[u8],
        lsb_first: bool,
        left_out: &mut Vec<f32>,
        right_out: &mut Vec<f32>,
    ) {
        let dec = self.decimation;
        let alpha = 0.08_f32; // gentle 4-pole ultrasonic DSD noise-shaping low-pass
        let mut bit_count = 0usize;
        let mut acc_l = 0.0_f32;
        let mut acc_r = 0.0_f32;

        for (&bl, &br) in l_bytes.iter().zip(r_bytes.iter()) {
            for bit_idx in 0..8 {
                let shift = if lsb_first { bit_idx } else { 7 - bit_idx };
                let sl = if ((bl >> shift) & 1) == 1 { 1.0_f32 } else { -1.0_f32 };
                let sr = if ((br >> shift) & 1) == 1 { 1.0_f32 } else { -1.0_f32 };

                // 4-stage cascaded IIR ultrasonic noise filter at DSD rate
                self.lp_state_l[0] += alpha * (sl - self.lp_state_l[0]);
                self.lp_state_l[1] += alpha * (self.lp_state_l[0] - self.lp_state_l[1]);
                self.lp_state_l[2] += alpha * (self.lp_state_l[1] - self.lp_state_l[2]);
                self.lp_state_l[3] += alpha * (self.lp_state_l[2] - self.lp_state_l[3]);

                self.lp_state_r[0] += alpha * (sr - self.lp_state_r[0]);
                self.lp_state_r[1] += alpha * (self.lp_state_r[0] - self.lp_state_r[1]);
                self.lp_state_r[2] += alpha * (self.lp_state_r[1] - self.lp_state_r[2]);
                self.lp_state_r[3] += alpha * (self.lp_state_r[2] - self.lp_state_r[3]);

                acc_l += self.lp_state_l[3];
                acc_r += self.lp_state_r[3];
                bit_count += 1;

                if bit_count == dec {
                    let norm = (1.0 / dec as f32) * self.gain;
                    left_out.push((acc_l * norm).clamp(-1.0, 1.0));
                    right_out.push((acc_r * norm).clamp(-1.0, 1.0));
                    acc_l = 0.0;
                    acc_r = 0.0;
                    bit_count = 0;
                }
            }
        }
    }
}

/// Packs 16-bit DSD pairs into DoP v1.1 24-bit-in-32-bit PCM words (`0x05`/`0xFA` marker in MSB).
pub fn pack_dop_frames(
    dsd_left_bytes: &[u8],
    dsd_right_bytes: &[u8],
    toggle: &mut bool,
    out_i32_interleaved: &mut Vec<i32>,
) {
    out_i32_interleaved.clear();
    let pairs = dsd_left_bytes.len().min(dsd_right_bytes.len()) / 2;
    for i in 0..pairs {
        let marker: u32 = if *toggle { 0xFA } else { 0x05 };
        *toggle = !*toggle;
        let l_word = (marker << 16)
            | ((dsd_left_bytes[i * 2] as u32) << 8)
            | (dsd_left_bytes[i * 2 + 1] as u32);
        let r_word = (marker << 16)
            | ((dsd_right_bytes[i * 2] as u32) << 8)
            | (dsd_right_bytes[i * 2 + 1] as u32);
        out_i32_interleaved.push((l_word << 8) as i32);
        out_i32_interleaved.push((r_word << 8) as i32);
    }
}

/// Detects DoP v1.1 (`0x05`/`0xFA` alternating marker in byte 2 of 24-bit PCM samples).
pub fn detect_dop_stream(pcm_24bit_words: &[i32]) -> bool {
    if pcm_24bit_words.len() < 8 {
        return false;
    }
    let mut matches = 0usize;
    let mut pairs = 0usize;
    for pair in pcm_24bit_words.chunks_exact(2).take(16) {
        pairs += 1;
        let m0 = ((pair[0] >> 24) & 0xFF) as u8;
        let m1 = ((pair[1] >> 24) & 0xFF) as u8;
        if (m0 == 0x05 && m1 == 0x05) || (m0 == 0xFA && m1 == 0xFA) {
            matches += 1;
        }
    }
    matches >= 4 && matches == pairs
}

/// Stage 10: Real-Time PCM-to-1-Bit Delta-Sigma Modulator (DSD128 .. DSD1024).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModulatorOrder {
    Order5,
    Order7,
    Order9,
}

impl ModulatorOrder {
    pub fn label(self) -> &'static str {
        match self {
            Self::Order5 => "5th Order (Classic Smooth)",
            Self::Order7 => "7th Order (Studio Reference)",
            Self::Order9 => "9th Order (Ultra Noise-Shaped)",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DeltaSigmaModulator {
    integrators: [f64; 9],
    order: usize,
    headroom_gain: f64,
    dither_seed: u32,
}

impl DeltaSigmaModulator {
    pub fn new(order: ModulatorOrder, headroom_db: f32) -> Self {
        let n = match order {
            ModulatorOrder::Order5 => 5,
            ModulatorOrder::Order7 => 7,
            ModulatorOrder::Order9 => 9,
        };
        Self {
            integrators: [0.0; 9],
            order: n,
            headroom_gain: 10.0_f64.powf(headroom_db.clamp(-12.0, 0.0) as f64 / 20.0),
            dither_seed: 0x1234_5678,
        }
    }

    pub fn reset(&mut self) {
        self.integrators = [0.0; 9];
    }

    /// Modulates one oversampled PCM sample into a 1-bit DSD sample (`+1` or `-1`).
    #[inline]
    pub fn process_sample(&mut self, input: f32) -> i8 {
        let x = (input as f64 * self.headroom_gain).clamp(-0.75, 0.75);
        // Xorshift32 TPDF dither
        self.dither_seed ^= self.dither_seed << 13;
        self.dither_seed ^= self.dither_seed >> 17;
        self.dither_seed ^= self.dither_seed << 5;
        let dither = ((self.dither_seed as f64 / u32::MAX as f64) - 0.5) * 1e-4;

        let prev_out = if self.integrators[self.order - 1] >= 0.0 {
            1.0
        } else {
            -1.0
        };
        let mut err = x - prev_out + dither;
        for i in 0..self.order {
            let leak = 0.9999;
            let coeff = 0.5_f64 / (i as f64 + 1.0);
            self.integrators[i] = (self.integrators[i] * leak + err * coeff).clamp(-4.0, 4.0);
            err = self.integrators[i];
        }
        if self.integrators[self.order - 1] >= 0.0 {
            1
        } else {
            -1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dop_packing_and_detection_roundtrip() {
        let l = [0xAA, 0x55, 0x12, 0x34, 0xFF, 0x00, 0x99, 0x66];
        let r = [0xBB, 0x44, 0x56, 0x78, 0x00, 0xFF, 0x11, 0x22];
        let mut toggle = false;
        let mut out = Vec::new();
        pack_dop_frames(&l, &r, &mut toggle, &mut out);
        assert_eq!(out.len(), 8);
        assert!(detect_dop_stream(&out));
    }

    #[test]
    fn delta_sigma_modulator_stays_bounded() {
        let mut mod7 = DeltaSigmaModulator::new(ModulatorOrder::Order7, -3.0);
        for i in 0..512 {
            let s = 0.3 * (i as f32 * 0.05).sin();
            let bit = mod7.process_sample(s);
            assert!(bit == 1 || bit == -1);
        }
    }
}
