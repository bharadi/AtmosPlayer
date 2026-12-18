# Reviva NexGen AtmosPlayer — Product Website Content & Feature Specification

## 1. Website Hero Section

- **Product Name:** Reviva NexGen **AtmosPlayer**
- **Version:** v1.0.1
- **Tagline:** Native Rust Audiophile DSD/PCM Player, 10-Stage Mastering DSP Console, USB DAC Studio & Offline AI Audio Restorer
- **Hero Summary:**
  > Experience bit-perfect Hi-Res PCM & Native DSD64–DSD1024 playback, a real-time 64-bit 10-stage mastering DSP rack, professional USB DAC diagnostics, and 100% offline ONNX neural audio restoration—built in pure Rust with zero telemetry and zero cloud uploads.
- **Primary Badges:** `Windows 10/11 x64` · `Linux x86_64 (.AppImage / .deb / .tar.gz)` · `Native DSD1024 & DoP v1.1` · `100% Offline & MIT Open-Source`
- **Primary CTA Buttons:**
  - `Download for Windows (Setup .exe / Portable .zip)`
  - `Download for Linux (.AppImage / .deb / .tar.gz)`
  - `View Source on GitHub`

---

## 2. Complete Feature List (For Website Product Cards)

### A. Audiophile Playback Engine & Format Support
- **Zero-Allocation Real-Time Audio Core (Rust):** Pre-allocated buffers, lock-free SPSC ring buffers, and atomic parameter updates for stutter-free playback even under heavy UI rendering or AI batch jobs.
- **Wide Format & Hi-Res Decoding:** MP3, FLAC, ALAC, WAV (16/24/32-bit PCM & 32-bit Float), AAC/M4A, OGG/Vorbis, Opus, AIFF, WavPack.
- **Native 1-Bit DSD & DoP:** Native `.dsf` / `.dff` playback (DSD64, DSD128, DSD256, DSD512, DSD1024) and live DoP v1.1 (`0x05/0xFA`) packing/detection.
- **Full Player Transport & Queue Management:**
  - Uniform `Prev`, `<< -10s`, `Play / Pause`, `Stop`, `+10s >>`, `Next` transport controls.
  - Persistent **Active Playlist & Queue** panel directly on the main Player screen, synchronized with Library and Folder views.
  - Playback Order Modes: **Sequential**, **Shuffle (Random)**, **Repeat One**, **Repeat All**.
  - Gapless Only (default), Smart Album Gapless, Overlapping Crossfade, and Sequential Fade transitions.
  - Interactive Waveform Scrubber with **A-B Loop** markers, **Synced `.lrc` Lyrics** viewer, **Compact HUD / Driving Mode**, and **Windows SMTC** media-key & taskbar integration.

### B. 10-Stage Real-Time Mastering DSP Rack
- **Stage 0 — ReplayGain 2.0:** Track / Album / Auto loudness normalization with preamp (`-12 to +12 dB`) and soft-clip peak protection.
- **Stage 1 — Mastering Rack & `fundsp` Analog SVF:** Real-time stereo width, warmth, and analog state-variable filtering.
- **Stage 2 — 12-Band Studio Parametric Equalizer:**
  - Interactive frequency-response curve (`20 Hz – 20 kHz`) with draggable band nodes, full dB (`+12` to `-12 dB`) & frequency (`32 Hz – 16 kHz`) scales, and 12 precision vertical sliders.
  - Preamp gain slider (`-12 to +12 dB`) with **CLIP / OK** LED indicator.
  - Instant target curves: **Flat**, **Warm V**, **Vocal Air**, **Harman 2019**, **Diffuse Field**.
  - **Slot A / Slot B** instant A/B auditioning + **LUFS Auto-Gain Lock**.
- **Stage 3 — Studio Reverb & Partitioned FFT IR Convolver:** Algorithmic stereo reverb plus custom `.wav`/`.flac` Impulse Response convolution.
- **Stage 4 — 3D Binaural HRTF, Stereo Widener & FX:** Real-time HRTF binaural spatializer (azimuth & depth), crossfeed, Haas stereo widener, stereo chorus, and air exciter.
- **Stage 5 — 2x Oversampled Vacuum Tube Saturation:** Triode (Class-A), Pentode (EL34), and Push-Pull (Class-AB) topologies with Drive, Bias, and live transfer-curve + 2nd–5th harmonic distortion bars.
- **Stage 6 — Intelligent LUFS Auto Gain Lock & ISP Ceiling:** Real-time loudness matching with True-Peak ceiling (`-6.0 to -0.1 dBTP`).
- **Stage 7 — Playback Post-Processor:** EBU R128 leveling, L/R polarity, mono downmix, stereo balance.
- **Stage 8 — Signal Hygiene Guard:** 4th-order (`-24 dB/oct`) 64-bit DC Offset & Infrasonic High-Pass Filter.
- **Stage 9 — PCM Digital Reconstruction Filter:** Linear/Minimum Phase Fast/Slow, Apodizing, and NOS filter shapes.
- **Stage 10 — High-Rate DSD Modulator & Noise Filter:** Real-time PCM-to-DSD Delta-Sigma modulator (DSD128–DSD1024), **DSD512 Noise Filter** (`30–150 kHz` LPF with `30 / 50 / 70 / 150 kHz` quick presets), and **Doppler Phase Linearizer**.
- **DSP Chain JSON Import / Export:** Save, load, and share complete 10-stage DSP presets.

### C. USB DAC Studio & Professional Audio Diagnostics
- **USB-C DAC Connection Pill & Refresh:** Displays active device name, `VID:PID` / UAC2 identifier, routing badge (`Bit-Perfect`, `Direct Routing`, `USB Connected`, `Standby`), animated pulsing handshake halo when DSD Direct / DoP is active, and manual USB bus re-scan.
- **Quick-Access Playback & DSD Direct Bar:** Inline `Prev`, `Play/Pause`, `Next`, active track format & DSD bitrate detector strip, and one-tap **DSD Direct** toggle (engages Native DSD + Pure Direct DSP bypass + Unity 0.0 dB lock).
- **Live DAC Telemetry & Hardware Volume Control:** Live Sample Rate, Bit Depth, Async 16.16 Clock Sync status, and toggleable **Unity 0.0 dB Hardware Volume Lock** with `-60 to 0 dB` attenuation slider.
- **DSD Framing Switch & Backends:** WASAPI Shared, WASAPI Exclusive (Bit-Perfect), WASAPI Exclusive DoP v1.1, and ASIO Bridge; switch between `32-bit RAW_DATA Native DSD`, `24-bit DoP v1.1`, and `DXD 352.8 kHz PCM` with Per-DAC Hardware Profile saving.
- **4-Point DSD & USB Host Readiness Checklist + Session Event Log:** Live verification of host controller, UAC2/Exclusive descriptors, bit-perfect route lock, and DSD readiness, plus expandable USB/sample-rate history.
- **Inline DAC Latency & Underrun Benchmark Suite:** Non-disruptive hardware probe measuring Round-Trip Latency (`ms`), Buffer Underrun Rate (`/s`), Jitter (`±us`), Clock Drift (`ppm`), and HAL buffer tier with one-tap recommended `60 ms` tier application.
- **5-Node Live Signal-Path Flow & Audio Quality Verifier:** Traces `Source -> Decode/Stage -> DSP/Bypass -> Transport -> DAC Output` with **ENOB** bit-depth retention, **4x Oversampled ISP (`dBTP`)**, and **THD+N (`f0–5f0`)** harmonic verification.
- **Continuous Stereo Goniometer & Phase Correlation Meter:** Real-time Mid/Side Lissajous oscilloscope with 5 CRT phosphor palettes, configurable persistence decay (`100 ms – 2000 ms`), `-1.0 to +1.0` Phase Correlation bar (`MONO CHECK`, `MONO SAFE`, `WIDE FIELD`, `PHASE RISK`), Mid/Side RMS & Stereo Width readouts, and one-tap **Mono Sum Check**.

### D. Offline AI Neural Audio Restorer & Converter (Restore AI Lab)
- **ONNX Runtime Hardware Acceleration:** DirectML GPU (NVIDIA / AMD / Intel) and multi-core CPU inference.
- **Neural Models & Stem Separation:** DeepFilterNet3 (fast neural denoising), BS-RoFormer (vocal/instrumental demixing), HTDemucs v4 (4-stem separation: Vocals, Drums, Bass, Other).
- **Batch Conversion & High-Quality Export:** Export restored audio to **FLAC 24-bit**, **WAV 24-bit / 16-bit**, **MP3 320 kbps / VBR V0**, and **AAC 320 / 256 kbps (.m4a)** while preserving metadata tags and cover art.
- **AI Model Hub & Hardware Compute Telemetry:** Download/verify/manage `.onnx` models locally and monitor CPU cores, GPU availability, and memory usage.

### E. Library, Tagging, Bluetooth v5+ & Adaptive Themes
- **Fast Local Library & Folder Browser:** Browse by All Songs, Folder hierarchy, Albums, Artists, Favorites, and Restored Tracks with SQLite persistence, M3U/M3U8 import/export, and embedded metadata/artwork extraction (`lofty`).
- **Bluetooth v5+ & LE Audio Suite:** Active Bluetooth route/codec detection (`LE Audio LC3` / `A2DP`), Safe Startup Volume Cap, Spatializer Sync, and Delayed Auto-Resume on Connect.
- **Multi-Threading Worker Engine:** Bounded parallel worker pools for EBU R128 loudness scanning and lossless indexing with live 30 s concurrency sparkline.
- **7 Curated Themes + Custom Hex Accent:** AMOLED Black (with Google Pastel Shading), Studio Dark, and 5 Soft Pastel Light themes (Lavender, Sky, Sage, Peach, Rose).

---

## 3. Download & Installation Details (For Website Download Section)

| Platform | Package | Filename | How to Install / Run |
| :--- | :--- | :--- | :--- |
| **Windows 10 / 11 (x64)** | Installer | `Reviva-NexGen-AtmosPlayer-Setup-v1.0.1.exe` | Run the installer wizard; creates Start Menu & optional Desktop shortcuts. |
| **Windows 10 / 11 (x64)** | Portable | `Reviva-NexGen-AtmosPlayer-Portable-v1.0.1-win64.zip` | Extract anywhere and run `Reviva-NexGen-AtmosPlayer.exe` (no installation needed). |
| **Linux (x86_64)** | AppImage | `Reviva-NexGen-AtmosPlayer-x86_64.AppImage` | `chmod +x Reviva-NexGen-AtmosPlayer-x86_64.AppImage && ./Reviva-NexGen-AtmosPlayer-x86_64.AppImage` |
| **Ubuntu / Debian** | `.deb` Package | `Reviva-NexGen-AtmosPlayer_1.0.1_amd64.deb` | `sudo apt install ./Reviva-NexGen-AtmosPlayer_1.0.1_amd64.deb` |
| **Linux (Universal)** | Tarball | `Reviva-NexGen-AtmosPlayer-Linux-x86_64.tar.gz` | Extract and run `./install.sh` to install to `~/.local`. |

---

## 4. Recommended Website Page Structure & SEO Metadata

### Suggested Page Layout
1. **Hero Banner:** Dark AMOLED `#000000` background, **`Reviva NexGen `** (white bold) + **`AtmosPlayer`** (light orange `#FFB74D`), screenshot/preview, Windows & Linux download buttons.
2. **Core Pillars (4-Column Grid):** Hi-Res & DSD1024 Playback | 10-Stage 64-Bit DSP Rack | USB DAC Studio & Scopes | Offline AI Neural Restorer.
3. **Interactive Feature Tabs / Deep-Dive:**
   - Tab 1: **Player & Library** (Queue, Waveform Scrubber, Synced Lyrics, Folder Browser)
   - Tab 2: **10-Stage Mastering DSP** (12-Band Parametric EQ, 2x Tube Saturation, 3D Binaural HRTF)
   - Tab 3: **DAC Studio** (USB-C VID:PID Pill, DSD Direct, Readiness Checklist, Benchmark Suite, Goniometer & Phase Meter)
   - Tab 4: **AI Restore Lab** (ONNX DirectML, DeepFilterNet3, HTDemucs 4-Stem, Batch Export)
4. **Downloads & System Requirements Table:** Windows Setup/Portable + Linux AppImage/DEB/Tarball links pointing to your GitHub Releases (`v1.0.1`).
5. **Privacy & Open-Source Footer:** Zero telemetry, 100% local processing, MIT License, Developer contact (`Dr. Vinayak Ashok Bharadi` — `vinayagaurang@zohomail.in`).

### HTML Meta / SEO Tags
```html
<title>Reviva NexGen AtmosPlayer — Audiophile DSD/PCM Player, Mastering DSP & AI Audio Restorer</title>
<meta name="description" content="Reviva NexGen AtmosPlayer is a native Rust audiophile music player for Windows & Linux featuring DSD64-DSD1024, DoP v1.1, a 10-stage 64-bit mastering DSP rack, USB DAC diagnostics, and offline ONNX neural audio restoration." />
<meta name="keywords" content="Reviva NexGen AtmosPlayer, DSD player Windows, DoP v1.1, USB DAC studio, 12-band parametric EQ, ONNX audio restorer, Rust audio player, Hi-Res FLAC player" />
```
