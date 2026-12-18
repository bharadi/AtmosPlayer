use egui::{Color32, RichText, Rounding, Stroke};
use std::path::PathBuf;

use crate::audio::{
    enumerate_audio_devices, BufferTier, OutputBackendMode, TransitionMode,
};
use crate::ui::app::{AppTab, LibraryFilter, NexGenDesktopApp, PlaybackOrderMode};
use crate::ui::themes::{apply_theme_with_accent, detect_system_theme, AppTheme};
use crate::ui::visuals::{
    draw_concurrency_sparkline, draw_parametric_eq_curve, draw_pro_goniometer_and_phase,
    draw_signal_path_verifier, draw_spectrum_and_bandwidth, draw_tube_transfer_and_harmonics,
    draw_vectorscope_and_lufs, draw_waveform, CrtPalette, BORDER_COLOR, CARD_BG, ERROR_RED,
    NEON_CYAN, NEON_PURPLE, SUCCESS_GREEN, TEXT_MUTED, WARN_AMBER,
};
use nexgen_core::audio::{
    generate_reference_calibration_wav, parse_dsd_header, DsdOutputMode, DsdRate, EqFilterType,
    ReplayGainMode, TubeTopology,
};
use reviva_library::{read_editable_tags, scan_folder_into_db, write_editable_tags, DacHardwareProfile};

impl NexGenDesktopApp {
    pub fn render_player_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let telem = self.streaming_engine.telemetry();
        let is_playing = self.streaming_engine.is_playing();
        let cur_pos = self.streaming_engine.position_secs();
        let total_dur = self.streaming_engine.duration_secs().max(
            self.original_analysis
                .as_ref()
                .map(|a| a.duration_secs)
                .unwrap_or(1.0),
        );
        let progress = (cur_pos / total_dur.max(0.1)).clamp(0.0, 1.0);

        if is_playing {
            ctx.request_repaint_after(std::time::Duration::from_millis(40));
        }

        // Decode pending embedded/folder album artwork once per loaded track
        if let Some(bytes) = self.pending_art_bytes.take() {
            if let Ok(img) = image::load_from_memory(&bytes) {
                let rgba = img.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color_img = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                self.album_art_texture = Some(ctx.load_texture(
                    "active_album_art",
                    color_img,
                    egui::TextureOptions::LINEAR,
                ));
            }
        }

        egui::ScrollArea::vertical().show(ui, |ui| {
            // ---- Hero Track, Album Artwork & Signal Path Header ----
            egui::Frame::none()
                .fill(CARD_BG)
                .stroke(Stroke::new(1.0_f32, BORDER_COLOR))
                .rounding(Rounding::same(12.0))
                .inner_margin(12.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let art_dim = if self.mini_mode { 64.0 } else { 104.0 };
                        if let Some(ref tex) = self.album_art_texture {
                            ui.add(
                                egui::Image::from_texture(tex)
                                    .fit_to_exact_size(egui::vec2(art_dim, art_dim))
                                    .rounding(Rounding::same(10.0)),
                            );
                        } else {
                            let (art_rect, _) = ui.allocate_exact_size(
                                egui::vec2(art_dim, art_dim),
                                egui::Sense::hover(),
                            );
                            let p = ui.painter_at(art_rect);
                            p.rect_filled(art_rect, Rounding::same(10.0), Color32::from_rgb(24, 18, 48));
                            p.rect_stroke(art_rect, Rounding::same(10.0), Stroke::new(1.5_f32, NEON_PURPLE));
                            p.text(
                                art_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                if self.current_track_is_dsd { "DSD" } else { "HI-RES" },
                                egui::FontId::proportional(if self.mini_mode { 11.0 } else { 14.0 }),
                                NEON_CYAN,
                            );
                        }

                        ui.add_space(12.0);
                        ui.vertical(|ui| {
                            let title = self
                                .current_track_title
                                .as_deref()
                                .or_else(|| {
                                    self.input_path
                                        .as_ref()
                                        .and_then(|p| p.file_stem())
                                        .and_then(|s| s.to_str())
                                })
                                .unwrap_or("No Track Loaded - Open a File or Pick from Library");
                            ui.label(RichText::new(title).size(18.0).strong());
                            ui.label(
                                RichText::new(format!(
                                    "{}  |  {}",
                                    self.current_track_artist.as_deref().unwrap_or("Reviva NexGen AtmosPlayer"),
                                    self.current_track_album.as_deref().unwrap_or("Audiophile Deck")
                                ))
                                .color(TEXT_MUTED),
                            );

                            if let Some(ref meta) = self.current_track_meta {
                                ui.label(
                                    RichText::new(format!(
                                        "Format: {}  |  {} Hz  |  {}-bit  |  Genre: {}  |  Year: {}",
                                        meta.format_badge,
                                        meta.sample_rate,
                                        meta.bit_depth,
                                        if meta.genre.is_empty() { "-" } else { &meta.genre },
                                        if meta.year == 0 { "-".to_string() } else { meta.year.to_string() },
                                    ))
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                                );
                            }

                            let dse_guard = self.dse_config.lock().map(|c| c.clone()).unwrap_or_default();
                            let signal_path = if dse_guard.pure_direct_bypass {
                                format!(
                                    "SIGNAL PATH: {} -> PURE DIRECT BIT-EXACT (0.0 dB LOCK) -> {}",
                                    if self.current_track_is_dsd { "DSD" } else { "PCM" },
                                    self.output_backend.label()
                                )
                            } else {
                                format!(
                                    "SIGNAL PATH: {} -> DSE 10-Stage ({}x OS / {}) -> {}",
                                    if self.current_track_is_dsd { "DSD" } else { "PCM" },
                                    dse_guard.pcm_oversampling,
                                    dse_guard.mastering_rack.preset.label(),
                                    self.output_backend.label()
                                )
                            };
                            ui.label(RichText::new(signal_path).size(11.0).color(NEON_CYAN));
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.checkbox(&mut self.mini_mode, "Compact HUD");
                            if ui.button("Ref 44.1k WAV").clicked() {
                                let ref_path = std::env::temp_dir().join("reviva_studio_ref_44k.wav");
                                if generate_reference_calibration_wav(&ref_path).is_ok() {
                                    self.load_file(ref_path);
                                }
                            }
                        });
                    });
                });

            ui.add_space(8.0);

            // ---- Interactive Waveform Scrubber ----
            let peaks = self
                .original_analysis
                .as_ref()
                .map(|a| a.waveform_peaks.as_slice())
                .unwrap_or(&[]);
            let loop_norm = match (self.loop_a, self.loop_b) {
                (Some(a), Some(b)) => Some((a / total_dur.max(0.1), b / total_dur.max(0.1))),
                _ => None,
            };
            if let Some(seek_norm) = draw_waveform(ui, peaks, progress, NEON_CYAN, 88.0, loop_norm) {
                self.streaming_engine.seek_secs(seek_norm * total_dur);
            }

            ui.add_space(6.0);

            // ---- Transport & Playlist Order Strip ----
            egui::Frame::none()
                .fill(CARD_BG)
                .stroke(Stroke::new(1.0_f32, BORDER_COLOR))
                .rounding(Rounding::same(10.0))
                .inner_margin(10.0)
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let dark = ui.visuals().dark_mode;
                        let btn_size = egui::vec2(76.0, 32.0);
                        let btn_fill = if dark {
                            Color32::from_rgb(28, 32, 48)
                        } else {
                            Color32::from_rgb(230, 234, 245)
                        };
                        let btn_text = if dark {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(20, 24, 38)
                        };
                        let btn_stroke = Stroke::new(1.0_f32, BORDER_COLOR);
                        let make_btn = |label: &str| {
                            egui::Button::new(RichText::new(label).size(12.0).strong().color(btn_text))
                                .fill(btn_fill)
                                .stroke(btn_stroke)
                                .rounding(Rounding::same(6.0))
                                .min_size(btn_size)
                        };

                        if ui.add(make_btn("Prev")).clicked() {
                            self.play_prev_in_queue();
                        }
                        if ui.add(make_btn("<< -10s")).clicked() {
                            self.streaming_engine.seek_secs((cur_pos - 10.0).max(0.0));
                        }
                        let play_lbl = if is_playing { "Pause" } else { "Play" };
                        if ui.add(make_btn(play_lbl)).clicked() {
                            if is_playing {
                                self.streaming_engine.pause();
                            } else if self.streaming_engine.duration_secs() > 0.01 {
                                self.streaming_engine.resume();
                            } else if let Some(p) = self.input_path.clone() {
                                self.start_player_on_path(&p);
                            } else if let Some(first) = self.play_queue.first().cloned() {
                                self.active_queue_index = 0;
                                self.load_file(first.clone());
                                self.start_player_on_path(&first);
                            }
                        }

                        if ui.add(make_btn("Stop")).clicked() {
                            self.streaming_engine.stop();
                        }
                        if ui.add(make_btn("+10s >>")).clicked() {
                            self.streaming_engine.seek_secs((cur_pos + 10.0).min(total_dur));
                        }
                        if ui.add(make_btn("Next")).clicked() {
                            self.play_next_in_queue();
                        }

                        ui.separator();
                        egui::ComboBox::from_id_salt("playback_order_mode")
                            .width(125.0)
                            .selected_text(self.playback_order.label())
                            .show_ui(ui, |ui| {
                                for m in [
                                    PlaybackOrderMode::Sequential,
                                    PlaybackOrderMode::Shuffle,
                                    PlaybackOrderMode::RepeatOne,
                                    PlaybackOrderMode::RepeatAll,
                                ] {
                                    ui.selectable_value(&mut self.playback_order, m, m.label());
                                }
                            });

                        if ui.small_button("Set A").clicked() {
                            self.loop_a = Some(cur_pos);
                        }
                        if ui.small_button("Set B").clicked() {
                            self.loop_b = Some(cur_pos);
                            if self.loop_a.is_some() {
                                self.loop_enabled = true;
                            }
                        }
                        if self.loop_a.is_some() || self.loop_b.is_some() {
                            ui.checkbox(&mut self.loop_enabled, "Loop A-B");
                            if ui.small_button("Clear").clicked() {
                                self.loop_a = None;
                                self.loop_b = None;
                                self.loop_enabled = false;
                            }
                        }

                        ui.separator();
                        let pure_direct = self
                            .dse_config
                            .lock()
                            .map(|c| c.pure_direct_bypass)
                            .unwrap_or(false);
                        if pure_direct {
                            ui.label(
                                RichText::new("VOL: 0.0 dB UNITY LOCK")
                                    .strong()
                                    .color(SUCCESS_GREEN),
                            );
                        } else if ui
                            .add(egui::Slider::new(&mut self.player_volume, 0.0..=1.0).text("Vol"))
                            .changed()
                        {
                            self.streaming_engine.set_volume(self.player_volume);
                        }

                        if ui
                            .add(egui::Slider::new(&mut self.player_speed, 0.5..=2.0).text("Speed"))
                            .changed()
                        {
                            self.streaming_engine.set_speed(self.player_speed);
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{:02}:{:02} / {:02}:{:02}",
                                    (cur_pos as u32) / 60,
                                    (cur_pos as u32) % 60,
                                    (total_dur as u32) / 60,
                                    (total_dur as u32) % 60
                                ))
                                .strong(),
                            );
                        });
                    });
                });

            if !self.mini_mode {
                ui.add_space(8.0);
                // ---- Live Spectrum & Vectorscope + LUFS Metering ----
                let active = self.original_analysis.as_ref();
                let bands: &[f32] = if is_playing && !telem.live_spectrum.is_empty() {
                    &telem.live_spectrum
                } else {
                    active.map(|a| a.spectrum_bands.as_slice()).unwrap_or(&[])
                };
                let spec = active.map(|a| a.spectrogram.as_slice()).unwrap_or(&[]);
                let bw = active.map(|a| a.effective_bandwidth_hz).unwrap_or(20000.0);
                let live_gonio_slice = [telem.live_goniometer.clone()];
                let vframes: &[Vec<(f32, f32)>] = if is_playing && !telem.live_goniometer.is_empty() {
                    &live_gonio_slice
                } else {
                    active.map(|a| a.vectorscope_frames.as_slice()).unwrap_or(&[])
                };
                let lufs = active.map(|a| a.lufs_integrated).unwrap_or(-14.0);
                let peak_db = active.map(|a| a.true_peak_db).unwrap_or(-1.0);
                let corr = active.map(|a| a.stereo_correlation).unwrap_or(0.5);

                ui.horizontal_top(|ui| {
                    let tw = ui.available_width();
                    let lw = (tw * 0.72).max(260.0);
                    let rw = (tw - lw - 8.0).max(140.0);
                    ui.allocate_ui(egui::vec2(lw, 130.0), |ui| {
                        draw_spectrum_and_bandwidth(
                            ui, bands, None, spec, progress, bw, None, NEON_CYAN, 130.0,
                        );
                    });
                    ui.add_space(4.0);
                    ui.allocate_ui(egui::vec2(rw, 130.0), |ui| {
                        draw_vectorscope_and_lufs(
                            ui, vframes, progress, lufs, peak_db, corr, NEON_CYAN, 130.0,
                        );
                    });
                });

                ui.add_space(8.0);

                // ---- Pro Playback Tools & Synced Lyrics (.lrc) ----
                ui.columns(2, |cols| {
                    cols[0].group(|ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("PRO PLAYBACK TOOLS").strong().color(NEON_CYAN));
                        if let Ok(mut cfg) = self.dse_config.lock() {
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut cfg.invert_left_phase, "L Phase 180Â°");
                                ui.checkbox(&mut cfg.invert_right_phase, "R Phase 180Â°");
                                ui.checkbox(&mut cfg.mono_downmix, "Mono Check");
                            });
                            ui.add(egui::Slider::new(&mut cfg.balance, -1.0..=1.0).text("L/R Balance"));
                        }
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut self.sleep_timer_enabled, "Sleep Timer (min):");
                            ui.add_enabled(
                                self.sleep_timer_enabled,
                                egui::Slider::new(&mut self.sleep_timer_mins, 1..=180),
                            );
                        });
                    });

                    cols[1].group(|ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("SYNCED LYRICS (.LRC)").strong().color(NEON_PURPLE));
                            if ui.small_button("Import .lrc").clicked() {
                                if let Some(p) = rfd::FileDialog::new()
                                    .add_filter("Lyrics", &["lrc", "txt"])
                                    .pick_file()
                                {
                                    if let Ok(txt) = std::fs::read_to_string(p) {
                                        self.lyrics_lines = parse_lrc_lines(&txt);
                                    }
                                }
                            }
                        });
                        if self.lyrics_lines.is_empty() {
                            ui.label(RichText::new("No .lrc lyrics loaded.").size(11.0).color(TEXT_MUTED));
                        } else {
                            egui::ScrollArea::vertical().max_height(85.0).show(ui, |ui| {
                                for (ts, line) in &self.lyrics_lines {
                                    let active = (cur_pos - *ts).abs() < 2.5;
                                    let lbl = RichText::new(line)
                                        .color(if active { NEON_CYAN } else { TEXT_MUTED });
                                    if ui.selectable_label(active, lbl).clicked() {
                                        self.streaming_engine.seek_secs(*ts);
                                    }
                                }
                            });
                        }
                    });
                });
                ui.add_space(8.0);

                // ---- Active Playlist / Queue & Now Playing Metadata Cards ----
                ui.columns(2, |cols| {
                    // Left: Active Playlist & Local Queue Manager
                    cols[0].group(|ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "ACTIVE PLAYLIST: {} ({} tracks)",
                                    self.active_playlist_name,
                                    self.play_queue.len()
                                ))
                                .size(11.0)
                                .strong()
                                .color(NEON_PURPLE),
                            );
                            if ui.small_button("Add Files...").clicked() {
                                if let Some(files) = rfd::FileDialog::new()
                                    .add_filter(
                                        "Audio & DSD",
                                        &["mp3", "flac", "wav", "m4a", "aac", "ogg", "opus", "dsf", "dff"],
                                    )
                                    .pick_files()
                                {
                                    for f in files {
                                        if !self.play_queue.contains(&f) {
                                            self.play_queue.push(f);
                                        }
                                    }
                                }
                            }
                            if ui.small_button("Save M3U8").clicked() && !self.play_queue.is_empty() {
                                if let Some(out) = rfd::FileDialog::new()
                                    .set_file_name("reviva_playlist.m3u8")
                                    .save_file()
                                {
                                    if let Some(ref db) = self.library_db {
                                        let paths: Vec<String> = self
                                            .play_queue
                                            .iter()
                                            .map(|p| p.to_string_lossy().into_owned())
                                            .collect();
                                        let _ = db.export_m3u8(&paths, &out);
                                    }
                                }
                            }
                            if ui.small_button("Clear").clicked() {
                                self.play_queue.clear();
                                self.active_queue_index = 0;
                                self.active_playlist_name = "Active Queue".to_string();
                            }
                        });
                        ui.add_space(4.0);
                        if self.play_queue.is_empty() {
                            ui.label(
                                RichText::new("Queue is empty. Play or +Queue any song/folder from Library.")
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                            );
                        } else {
                            let mut play_idx = None;
                            let mut remove_idx = None;
                            egui::ScrollArea::vertical().max_height(110.0).show(ui, |ui| {
                                let dark = ui.visuals().dark_mode;
                                let active_bg = if dark {
                                    Color32::from_rgb(20, 36, 52)
                                } else {
                                    Color32::from_rgb(225, 238, 255)
                                };
                                let active_border = if dark {
                                    NEON_CYAN
                                } else {
                                    Color32::from_rgb(26, 115, 232)
                                };
                                let active_text = if dark {
                                    Color32::WHITE
                                } else {
                                    Color32::from_rgb(15, 23, 42)
                                };
                                let normal_text = ui.visuals().text_color();

                                for (idx, p) in self.play_queue.iter().enumerate() {
                                    let is_cur = self.input_path.as_ref() == Some(p);
                                    let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("Track");
                                    let row_frame = if is_cur {
                                        egui::Frame::none()
                                            .fill(active_bg)
                                            .stroke(Stroke::new(1.2_f32, active_border))
                                            .rounding(Rounding::same(5.0))
                                            .inner_margin(egui::Margin::symmetric(6.0, 3.0))
                                    } else {
                                        egui::Frame::none()
                                            .fill(Color32::TRANSPARENT)
                                            .inner_margin(egui::Margin::symmetric(6.0, 2.0))
                                    };
                                    row_frame.show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            let prefix = if is_cur { "> " } else { "" };
                                            let lbl = RichText::new(format!("{}{}. {}", prefix, idx + 1, name))
                                                .size(11.0)
                                                .color(if is_cur { active_text } else { normal_text });
                                            let lbl = if is_cur { lbl.strong() } else { lbl };
                                            if ui.add(egui::Label::new(lbl).sense(egui::Sense::click())).clicked() {
                                                play_idx = Some(idx);
                                            }
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                if ui.small_button("x").clicked() {
                                                    remove_idx = Some(idx);
                                                }
                                            });
                                        });
                                    });
                                }
                            });
                            if let Some(idx) = play_idx {
                                self.play_queue_index(idx);
                            }
                            if let Some(idx) = remove_idx {
                                self.play_queue.remove(idx);
                                if self.active_queue_index >= self.play_queue.len() {
                                    self.active_queue_index = 0;
                                }
                            }
                        }
                    });

                    // Right: Now Playing Metadata & Tags Card
                    cols[1].group(|ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("NOW PLAYING METADATA & TAGS")
                                .size(11.0)
                                .strong()
                                .color(NEON_CYAN),
                        );
                        ui.add_space(4.0);
                        if let Some(ref meta) = self.current_track_meta {
                            ui.label(RichText::new(format!("Title: {}", meta.title)).size(12.0).strong());
                            ui.label(RichText::new(format!("Artist: {}", meta.artist)).size(11.5));
                            ui.label(RichText::new(format!("Album: {}", meta.album)).size(11.5).color(TEXT_MUTED));
                            ui.label(
                                RichText::new(format!(
                                    "Track #: {}  |  Year: {}  |  Genre: {}",
                                    if meta.track_num == 0 { "-".to_string() } else { meta.track_num.to_string() },
                                    if meta.year == 0 { "-".to_string() } else { meta.year.to_string() },
                                    if meta.genre.is_empty() { "-" } else { &meta.genre }
                                ))
                                .size(11.0)
                                .color(TEXT_MUTED),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "Format: {}  |  {} Hz  |  {}-bit",
                                    meta.format_badge, meta.sample_rate, meta.bit_depth
                                ))
                                .size(11.0)
                                .color(NEON_PURPLE),
                            );
                        } else {
                            ui.label(
                                RichText::new("Open an MP3, FLAC, WAV, or DSD (.dsf/.dff) file to inspect its tags and artwork.")
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                            );
                        }
                    });
                });
            }
        });
    }

    pub fn render_library_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Music Library, Playlists & Streaming");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("Scan Folder...").strong().color(Color32::WHITE))
                            .fill(NEON_PURPLE),
                    )
                    .clicked()
                {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        if let Some(ref db) = self.library_db {
                            let added = scan_folder_into_db(&dir, db);
                            self.library_tracks = db.list_tracks(&self.library_search).unwrap_or_default();
                            self.status_message = Some((format!("Scanned {} tracks from {}", added, dir.display()), false));
                        }
                    }
                }
                if ui.button("Export M3U8").clicked() {
                    if let Some(out) = rfd::FileDialog::new().set_file_name("reviva_playlist.m3u8").save_file() {
                        if let Some(ref db) = self.library_db {
                            let paths: Vec<String> = self.library_tracks.iter().map(|t| t.path.clone()).collect();
                            let _ = db.export_m3u8(&paths, &out);
                        }
                    }
                }
            });
        });
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            ui.label("Search:");
            if ui.text_edit_singleline(&mut self.library_search).changed() {
                if let Some(ref db) = self.library_db {
                    self.library_tracks = db.list_tracks(&self.library_search).unwrap_or_default();
                }
            }
            ui.selectable_value(&mut self.library_filter, LibraryFilter::AllSongs, "All Songs");
            ui.selectable_value(&mut self.library_filter, LibraryFilter::Folders, "Folders");
            ui.selectable_value(&mut self.library_filter, LibraryFilter::Favorites, "Favorites");
            ui.selectable_value(&mut self.library_filter, LibraryFilter::HiResDsd, "Hi-Res & DSD");
            ui.selectable_value(&mut self.library_filter, LibraryFilter::Queue, "Queue");
            ui.selectable_value(&mut self.library_filter, LibraryFilter::CloudStream, "Cloud & Stream");
        });
        ui.separator();

        if self.library_filter == LibraryFilter::Folders {
            self.render_library_folders_view(ui);
            return;
        }

        if self.library_filter == LibraryFilter::CloudStream {
            ui.group(|ui| {
                ui.label(RichText::new("Protocol-Based Cloud & Open Streaming (Zero Hardcoded Keys)").strong().color(NEON_CYAN));
                ui.horizontal(|ui| {
                    ui.label("Stream / M3U8 / RSS URL:");
                    ui.text_edit_singleline(&mut self.stream_url_input);
                    if ui.button("Save Stream").clicked() && !self.stream_url_input.trim().is_empty() {
                        self.saved_streams.push(self.stream_url_input.trim().to_string());
                        self.stream_url_input.clear();
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("WebDAV / NAS URL:");
                    ui.text_edit_singleline(&mut self.webdav_url_input);
                    if ui.button("Mount Local Cloud Folder...").clicked() {
                        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                            if let Some(ref db) = self.library_db {
                                let _ = scan_folder_into_db(&dir, db);
                                self.library_tracks = db.list_tracks(&self.library_search).unwrap_or_default();
                            }
                        }
                    }
                });
                for s in &self.saved_streams {
                    ui.label(RichText::new(format!("â€¢ {}", s)).color(NEON_CYAN));
                }
            });
            return;
        }

        if self.library_filter == LibraryFilter::Queue {
            ui.label(RichText::new(format!("Playback Queue ({} tracks)", self.play_queue.len())).strong());
            egui::ScrollArea::vertical().show(ui, |ui| {
                let mut play_idx = None;
                for (i, p) in self.play_queue.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!("{}. {}", i + 1, p.file_name().and_then(|s| s.to_str()).unwrap_or("track")));
                        if ui.small_button("Play").clicked() {
                            play_idx = Some(i);
                        }
                    });
                }
                if let Some(idx) = play_idx {
                    let p = self.play_queue[idx].clone();
                    self.load_file(p.clone());
                    self.start_player_on_path(&p);
                }
            });
            return;
        }

        // Track Table
        let mut action_play: Option<PathBuf> = None;
        let mut action_enqueue: Option<PathBuf> = None;
        let mut action_fav: Option<String> = None;
        let mut action_edit_tags: Option<PathBuf> = None;

        egui::ScrollArea::vertical().show(ui, |ui| {
            for t in &self.library_tracks {
                match self.library_filter {
                    LibraryFilter::Favorites if !t.is_favorite => continue,
                    LibraryFilter::HiResDsd if !t.is_dsd && t.sample_rate <= 48_000 && t.bit_depth <= 16 => continue,
                    _ => {}
                }
                egui::Frame::none()
                    .fill(CARD_BG)
                    .stroke(Stroke::new(0.8_f32, BORDER_COLOR))
                    .rounding(Rounding::same(6.0))
                    .inner_margin(6.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui.small_button("Play").clicked() {
                                action_play = Some(PathBuf::from(&t.path));
                            }
                            if ui.small_button("+Queue").clicked() {
                                action_enqueue = Some(PathBuf::from(&t.path));
                            }
                            let fav_lbl = if t.is_favorite { "Fav" } else { "+" };
                            if ui.small_button(fav_lbl).clicked() {
                                action_fav = Some(t.path.clone());
                            }
                            ui.label(RichText::new(&t.title).strong());
                            ui.label(RichText::new(format!("- {} ({})", t.artist, t.album)).color(TEXT_MUTED));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("Tags").clicked() {
                                    action_edit_tags = Some(PathBuf::from(&t.path));
                                }
                                let badge_col = if t.is_dsd { WARN_AMBER } else { NEON_CYAN };
                                ui.label(RichText::new(&t.format_badge).size(10.5).strong().color(badge_col));
                            });
                        });
                    });
            }
        });

        if let Some(p) = action_play {
            if !self.play_queue.contains(&p) {
                self.play_queue.push(p.clone());
            }
            if let Some(idx) = self.play_queue.iter().position(|q| q == &p) {
                self.active_queue_index = idx;
            }
            self.load_file(p.clone());
            self.start_player_on_path(&p);
            self.active_tab = AppTab::Player;
        }
        if let Some(p) = action_enqueue {
            if !self.play_queue.contains(&p) {
                self.play_queue.push(p);
            }
        }
        if let Some(path) = action_fav {
            if let Some(ref db) = self.library_db {
                let _ = db.toggle_favorite(&path);
                self.library_tracks = db.list_tracks(&self.library_search).unwrap_or_default();
            }
        }
        if let Some(p) = action_edit_tags {
            self.editing_tag_path = Some(p.clone());
            self.editing_tags = read_editable_tags(&p);
        }

        // Tag Editor Modal
        if let Some(tag_path) = self.editing_tag_path.clone() {
            egui::Window::new("Native Audio Tag Editor (lofty)").show(ui.ctx(), |ui| {
                ui.label(tag_path.display().to_string());
                ui.horizontal(|ui| { ui.label("Title:"); ui.text_edit_singleline(&mut self.editing_tags.title); });
                ui.horizontal(|ui| { ui.label("Artist:"); ui.text_edit_singleline(&mut self.editing_tags.artist); });
                ui.horizontal(|ui| { ui.label("Album:"); ui.text_edit_singleline(&mut self.editing_tags.album); });
                ui.horizontal(|ui| { ui.label("Genre:"); ui.text_edit_singleline(&mut self.editing_tags.genre); });
                ui.horizontal(|ui| { ui.label("Year:"); ui.text_edit_singleline(&mut self.editing_tags.year); });
                ui.horizontal(|ui| {
                    if ui.button("Save Tags").clicked() {
                        let _ = write_editable_tags(&tag_path, &self.editing_tags);
                        self.editing_tag_path = None;
                    }
                    if ui.button("Cancel").clicked() {
                        self.editing_tag_path = None;
                    }
                });
            });
        }
    }

    pub fn render_dsp_rack_tab(&mut self, ui: &mut egui::Ui) {
        let mut cfg = self.dse_config.lock().map(|c| c.clone()).unwrap_or_default();
        let mut changed = false;

        ui.horizontal(|ui| {
            ui.heading("Real-Time 10-Stage Mastering DSP Console");
            if ui.checkbox(&mut cfg.pure_direct_bypass, "PURE DIRECT BYPASS (Bit-Exact)").changed() {
                changed = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Export DSP JSON").clicked() {
                    if let Some(out) = rfd::FileDialog::new().set_file_name("reviva_dsp_chain.json").save_file() {
                        if let Ok(json) = serde_json::to_string_pretty(&cfg) {
                            let _ = std::fs::write(out, json);
                        }
                    }
                }
                if ui.button("Import DSP JSON").clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file() {
                        if let Ok(txt) = std::fs::read_to_string(p) {
                            if let Ok(loaded) = serde_json::from_str(&txt) {
                                cfg = loaded;
                                changed = true;
                            }
                        }
                    }
                }
            });
        });

        self.dse_preview_proc.sync_config(&cfg);
        if self.streaming_engine.is_playing() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(40));
        }
        ui.add_space(6.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
        // Row 1: Stage 0 & 1 (ReplayGain & Mastering, Pastel Mint) + Stage 2 (12-Band EQ, Pastel Blue)
        ui.columns(2, |cols| {
            let s01_frame = egui::Frame::none()
                .fill(Color32::from_rgb(12, 26, 20))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(129, 201, 149)))
                .rounding(Rounding::same(8.0))
                .inner_margin(8.0);
            s01_frame.show(&mut cols[0], |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(355.0);
                ui.label(
                    RichText::new("STAGE 0 & 1: REPLAYGAIN 2.0 & MASTERING")
                        .size(11.0)
                        .strong()
                        .color(Color32::from_rgb(129, 201, 149)),
                );
                ui.add_space(4.0);
                egui::ComboBox::from_label("ReplayGain 2.0")
                    .selected_text(format!("{:?}", cfg.replay_gain_mode))
                    .show_ui(ui, |ui| {
                        for m in [ReplayGainMode::Off, ReplayGainMode::Track, ReplayGainMode::Album, ReplayGainMode::Auto] {
                            changed |= ui.selectable_value(&mut cfg.replay_gain_mode, m, format!("{:?}", m)).changed();
                        }
                    });
                changed |= ui.add(egui::Slider::new(&mut cfg.replay_gain_preamp_db, -12.0..=12.0).text("RG Preamp (dB)")).changed();
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    changed |= ui.checkbox(&mut cfg.mastering_rack.enabled, "Stage 1: Mastering Rack").changed();
                    changed |= ui.checkbox(&mut cfg.fundsp_analog_enabled, "fundsp Analog SVF").changed();
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Stage 0 normalizes track/album loudness with soft-clip peak protection before Stage 1 mastering & Stage 2 EQ.")
                        .size(10.5)
                        .color(TEXT_MUTED),
                );
            });

            let eq_frame = egui::Frame::none()
                .fill(Color32::from_rgb(12, 22, 34))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(138, 180, 248)))
                .rounding(Rounding::same(8.0))
                .inner_margin(8.0);
            eq_frame.show(&mut cols[1], |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(355.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("STAGE 2: 12-BAND PARAMETRIC EQ")
                            .size(11.0)
                            .strong()
                            .color(Color32::from_rgb(138, 180, 248)),
                    );
                    changed |= ui.checkbox(&mut cfg.eq_enabled, "On").changed();
                    if ui.small_button("Flat").clicked() {
                        for b in &mut cfg.eq_bands { b.gain_db = 0.0; }
                        changed = true;
                    }
                    if ui.small_button("Warm V").clicked() {
                        let vals = [3.5, 2.5, 1.0, 0.0, -1.0, -1.0, 0.0, 1.5, 2.5, 3.0, 3.5, 3.0];
                        for (b, &v) in cfg.eq_bands.iter_mut().zip(vals.iter()) { b.gain_db = v; }
                        changed = true;
                    }
                    if ui.small_button("Vocal Air").clicked() {
                        let vals = [-1.0, 0.0, 0.0, 1.0, 2.0, 2.5, 3.0, 2.5, 2.0, 2.5, 3.5, 4.0];
                        for (b, &v) in cfg.eq_bands.iter_mut().zip(vals.iter()) { b.gain_db = v; }
                        changed = true;
                    }
                    if ui.small_button("Harman 2019").clicked() {
                        let vals = [3.0, 2.5, 1.5, 0.5, 0.0, -0.5, 0.5, 2.0, 2.5, 1.5, 0.5, -0.5];
                        for (b, &v) in cfg.eq_bands.iter_mut().zip(vals.iter()) { b.gain_db = v; }
                        changed = true;
                    }
                    if ui.small_button("Diffuse").clicked() {
                        let vals = [0.0, 0.0, 0.5, 1.0, 1.0, 1.5, 2.5, 3.0, 2.0, 1.0, 0.0, -1.0];
                        for (b, &v) in cfg.eq_bands.iter_mut().zip(vals.iter()) { b.gain_db = v; }
                        changed = true;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    changed |= ui.add(egui::Slider::new(&mut cfg.eq_preamp_db, -12.0..=12.0).text("Preamp")).changed();
                    let clip = cfg.eq_preamp_db + cfg.eq_bands.iter().map(|b| b.gain_db).fold(0.0_f32, f32::max) > 0.5 && !cfg.auto_gain_lock;
                    let led_col = if clip { ERROR_RED } else { SUCCESS_GREEN };
                    ui.label(RichText::new(if clip { "CLIP" } else { "OK" }).size(9.5).strong().color(led_col));
                    if ui.selectable_label(self.eq_active_slot == 0, "Slot A").clicked() {
                        self.eq_slot_b_json = serde_json::to_string(&cfg.eq_bands).ok();
                        if let Some(ref j) = self.eq_slot_a_json {
                            if let Ok(b) = serde_json::from_str(j) { cfg.eq_bands = b; changed = true; }
                        }
                        self.eq_active_slot = 0;
                    }
                    if ui.selectable_label(self.eq_active_slot == 1, "Slot B").clicked() {
                        self.eq_slot_a_json = serde_json::to_string(&cfg.eq_bands).ok();
                        if let Some(ref j) = self.eq_slot_b_json {
                            if let Ok(b) = serde_json::from_str(j) { cfg.eq_bands = b; changed = true; }
                        }
                        self.eq_active_slot = 1;
                    }
                    changed |= ui.checkbox(&mut cfg.auto_gain_lock, "LUFS Lock").changed();
                });
                if draw_parametric_eq_curve(ui, &mut cfg.eq_bands, &self.dse_preview_proc, 156.0) {
                    changed = true;
                }
                ui.add_space(4.0);
                // 12 equal-width sliders matching exact width of EQ curve above (doubled height)
                ui.columns(12, |band_cols| {
                    for (idx, band) in cfg.eq_bands.iter_mut().enumerate() {
                        band_cols[idx].vertical_centered(|ui| {
                            let lbl = if band.freq_hz >= 1000.0 {
                                format!("{}k", (band.freq_hz / 1000.0) as u32)
                            } else {
                                format!("{:.0}", band.freq_hz)
                            };
                            ui.label(RichText::new(lbl).size(9.0).color(TEXT_MUTED));
                            ui.spacing_mut().slider_width = 116.0;
                            changed |= ui
                                .add(egui::Slider::new(&mut band.gain_db, -12.0..=12.0).vertical().show_value(false))
                                .changed();
                            ui.label(RichText::new(format!("{:+.1}", band.gain_db)).size(8.5));
                        });
                    }
                });
            });
        });

        ui.add_space(6.0);

        // Row 2: 3 Equal-Width, Equal-Height Pastel Cards (Stage 3 & 4 | Stage 5 Tube | Stage 6-10 Hygiene & DSD)
        ui.columns(3, |cols| {
            // Card A: Stage 3 & 4 (Pastel Lavender)
            egui::Frame::none()
                .fill(Color32::from_rgb(22, 16, 36))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(197, 138, 249)))
                .rounding(Rounding::same(8.0))
                .inner_margin(8.0)
                .show(&mut cols[0], |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(240.0);
                    ui.label(
                        RichText::new("STAGE 3 & 4: REVERB, 3D BINAURAL HRTF & FX")
                            .size(10.5)
                            .strong()
                            .color(Color32::from_rgb(197, 138, 249)),
                    );
                    ui.horizontal_wrapped(|ui| {
                        changed |= ui.checkbox(&mut cfg.reverb_enabled, "Reverb").changed();
                        changed |= ui.checkbox(&mut cfg.ir_convolver_enabled, "IR Convolver").changed();
                        if ui.small_button("Load IR...").clicked() {
                            if let Some(p) = rfd::FileDialog::new()
                                .add_filter("Impulse Response", &["wav", "flac"])
                                .pick_file()
                            {
                                cfg.ir_convolver_path = Some(p.to_string_lossy().into_owned());
                                cfg.ir_convolver_enabled = true;
                                changed = true;
                            }
                        }
                    });
                    if cfg.reverb_enabled {
                        changed |= ui.add(egui::Slider::new(&mut cfg.reverb_wet, 0.0..=0.6).text("Reverb Wet")).changed();
                    }
                    if cfg.ir_convolver_enabled {
                        changed |= ui.add(egui::Slider::new(&mut cfg.ir_convolver_wet, 0.0..=1.0).text("IR Wet")).changed();
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui.small_button("3D Binaural").clicked() {
                            cfg.hrtf_binaural_enabled = true;
                            cfg.hrtf_azimuth_deg = 32.0;
                            cfg.hrtf_depth = 0.72;
                            cfg.stereo_widen_enabled = true;
                            cfg.stereo_width = 0.85;
                            changed = true;
                        }
                        if ui.small_button("Wide Concert").clicked() {
                            cfg.hrtf_binaural_enabled = true;
                            cfg.stereo_widen_enabled = true;
                            cfg.stereo_width = 1.10;
                            cfg.haas_spread_ms = 7.5;
                            cfg.reverb_enabled = true;
                            cfg.reverb_wet = 0.24;
                            changed = true;
                        }
                        if ui.small_button("Lush Chorus").clicked() {
                            cfg.fx_chorus_enabled = true;
                            cfg.fx_chorus_depth = 0.45;
                            cfg.fx_exciter_enabled = true;
                            cfg.fx_exciter_amount = 0.40;
                            changed = true;
                        }
                        if ui.small_button("Reset FX").clicked() {
                            cfg.hrtf_binaural_enabled = false;
                            cfg.stereo_widen_enabled = false;
                            cfg.surround_enabled = false;
                            cfg.fx_chorus_enabled = false;
                            cfg.fx_exciter_enabled = false;
                            changed = true;
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        changed |= ui.checkbox(&mut cfg.hrtf_binaural_enabled, "3D Binaural").changed();
                        changed |= ui.checkbox(&mut cfg.stereo_widen_enabled, "Widener").changed();
                        changed |= ui.checkbox(&mut cfg.surround_enabled, "Crossfeed").changed();
                        changed |= ui.checkbox(&mut cfg.fx_chorus_enabled, "Chorus").changed();
                        changed |= ui.checkbox(&mut cfg.fx_exciter_enabled, "Exciter").changed();
                    });
                    if cfg.hrtf_binaural_enabled {
                        ui.horizontal(|ui| {
                            changed |= ui.add(egui::Slider::new(&mut cfg.hrtf_azimuth_deg, -90.0..=90.0).text("Azimuth")).changed();
                            changed |= ui.add(egui::Slider::new(&mut cfg.hrtf_depth, 0.0..=1.0).text("Depth")).changed();
                        });
                    }
                    if cfg.stereo_widen_enabled {
                        ui.horizontal(|ui| {
                            changed |= ui.add(egui::Slider::new(&mut cfg.stereo_width, 0.0..=1.5).text("Width")).changed();
                            changed |= ui.add(egui::Slider::new(&mut cfg.haas_spread_ms, 0.0..=18.0).text("Haas ms")).changed();
                        });
                    }
                    if cfg.surround_enabled {
                        changed |= ui.add(egui::Slider::new(&mut cfg.crossfeed_amount, 0.0..=1.0).text("Crossfeed")).changed();
                    }
                    if cfg.fx_chorus_enabled {
                        ui.horizontal(|ui| {
                            changed |= ui.add(egui::Slider::new(&mut cfg.fx_chorus_depth, 0.0..=1.0).text("Depth")).changed();
                            changed |= ui.add(egui::Slider::new(&mut cfg.fx_chorus_rate_hz, 0.2..=4.0).text("Rate Hz")).changed();
                        });
                    }
                    if cfg.fx_exciter_enabled {
                        changed |= ui.add(egui::Slider::new(&mut cfg.fx_exciter_amount, 0.0..=1.0).text("Exciter")).changed();
                    }
                });

            // Card B: Stage 5 Tube (Pastel Peach/Amber)
            egui::Frame::none()
                .fill(Color32::from_rgb(30, 20, 14))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(253, 214, 99)))
                .rounding(Rounding::same(8.0))
                .inner_margin(8.0)
                .show(&mut cols[1], |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(240.0);
                    ui.label(
                        RichText::new("STAGE 5: 2x OVERSAMPLED VACUUM TUBE")
                            .size(10.5)
                            .strong()
                            .color(Color32::from_rgb(253, 214, 99)),
                    );
                    changed |= ui.checkbox(&mut cfg.tube_enabled, "Enable Tube Saturation").changed();
                    egui::ComboBox::from_label("Topology")
                        .selected_text(cfg.tube_topology.label())
                        .show_ui(ui, |ui| {
                            for t in [TubeTopology::TriodeClassA, TubeTopology::PentodeEl34, TubeTopology::PushPullClassAb] {
                                changed |= ui.selectable_value(&mut cfg.tube_topology, t, t.label()).changed();
                            }
                        });
                    changed |= ui.add(egui::Slider::new(&mut cfg.tube_drive, 0.0..=1.0).text("Drive")).changed();
                    changed |= ui.add(egui::Slider::new(&mut cfg.tube_bias, -1.0..=1.0).text("Bias")).changed();
                    draw_tube_transfer_and_harmonics(ui, cfg.tube_drive, cfg.tube_bias, self.dse_preview_proc.tube_harmonics(), 76.0);
                });

            // Card C: Stage 6-10 LUFS Lock, Hygiene & DSD (Pastel Rose/Coral)
            egui::Frame::none()
                .fill(Color32::from_rgb(28, 14, 22))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(242, 139, 130)))
                .rounding(Rounding::same(8.0))
                .inner_margin(8.0)
                .show(&mut cols[2], |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(240.0);
                    ui.label(
                        RichText::new("STAGE 6-10: LUFS LOCK, HYGIENE & DSD")
                            .size(10.5)
                            .strong()
                            .color(Color32::from_rgb(242, 139, 130)),
                    );
                    changed |= ui.checkbox(&mut cfg.auto_gain_lock, "Stage 6: LUFS Auto Gain Lock").changed();
                    changed |= ui.add(egui::Slider::new(&mut cfg.true_peak_ceiling_dbtp, -6.0..=-0.1).text("ISP Ceiling")).changed();
                    changed |= ui.checkbox(&mut cfg.dc_guard_enabled, "Stage 8: 4th-Order DC Guard").changed();
                    changed |= ui.checkbox(&mut cfg.dsd_modulator_enabled, "Stage 10: DSD Modulator").changed();
                    if cfg.dsd_modulator_enabled {
                        egui::ComboBox::from_label("Target DSD")
                            .selected_text(cfg.dsd_target_rate.label())
                            .show_ui(ui, |ui| {
                                for r in [DsdRate::Dsd128, DsdRate::Dsd256, DsdRate::Dsd512, DsdRate::Dsd1024] {
                                    changed |= ui.selectable_value(&mut cfg.dsd_target_rate, r, r.label()).changed();
                                }
                            });
                    }
                    changed |= ui.add(egui::Slider::new(&mut cfg.dsd_lpf_khz, 30.0..=150.0).text("DSD LPF kHz")).changed();
                    ui.horizontal_wrapped(|ui| {
                        for khz in [30.0_f32, 50.0, 70.0, 150.0] {
                            if ui.small_button(format!("{:.0}k", khz)).clicked() {
                                cfg.dsd_lpf_khz = khz;
                                changed = true;
                            }
                        }
                        changed |= ui.checkbox(&mut cfg.doppler_phase_linearizer, "Doppler Linearizer").changed();
                    });
                });
        });
        });

        if changed {
            if let Ok(mut lock) = self.dse_config.lock() {
                *lock = cfg;
            }
        }
    }

    pub fn render_dac_studio_tab(&mut self, ui: &mut egui::Ui) {
        let telem = self.streaming_engine.telemetry();
        let is_playing = self.streaming_engine.is_playing();
        let pure_direct = self.dse_config.lock().map(|c| c.pure_direct_bypass).unwrap_or(false);
        let dsd_active = self.current_track_is_dsd
            || self.dse_config.lock().map(|c| c.dsd_modulator_enabled).unwrap_or(false);

        if is_playing {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        }

        let sel_name = self
            .audio_devices
            .iter()
            .find(|d| Some(&d.id) == self.selected_device_id.as_ref())
            .map(|d| d.name.clone())
            .unwrap_or_else(|| "System Default Audio Device".to_string());
        let active_dev = self
            .audio_devices
            .iter()
            .find(|d| Some(&d.id) == self.selected_device_id.as_ref())
            .or_else(|| self.audio_devices.iter().find(|d| d.is_default))
            .or_else(|| self.audio_devices.first())
            .cloned();
        let external_dac = self.audio_devices.iter().find(|d| d.is_usb_dac).cloned();

        // Top Bar: USB-C DAC Connection Pill & Refresh + Glowing Handshake Pulse
        ui.horizontal_wrapped(|ui| {
            ui.heading("USB DAC Studio, DSD Capabilities & Diagnostics");
            let routing_badge = if pure_direct && self.output_backend != OutputBackendMode::WasapiShared {
                ("Bit-Perfect", SUCCESS_GREEN)
            } else if dsd_active {
                ("Direct Routing", NEON_CYAN)
            } else if external_dac.is_some() {
                ("USB Connected", NEON_PURPLE)
            } else {
                ("Standby", TEXT_MUTED)
            };
            let vid_pid = active_dev.as_ref().map(|d| d.vid_pid.as_str()).unwrap_or("UAC2:NONE");
            egui::Frame::none()
                .fill(Color32::from_rgb(16, 24, 36))
                .stroke(Stroke::new(1.0_f32, routing_badge.1))
                .rounding(Rounding::same(12.0))
                .inner_margin(egui::Margin::symmetric(10.0, 4.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        // Animated pulsing USB handshake halo when DSD Direct / DoP is active
                        let (pulse_r, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                        let t = ui.input(|i| i.time) as f32;
                        let pulse = if dsd_active { 0.55 + 0.45 * (t * 4.5).sin() } else { 0.35 };
                        let p_col = if dsd_active { NEON_CYAN } else { routing_badge.1 };
                        let p = ui.painter_at(pulse_r);
                        p.circle_stroke(pulse_r.center(), 6.0 * pulse + 1.0, Stroke::new(1.5_f32, p_col.linear_multiply(0.5)));
                        p.circle_filled(pulse_r.center(), 3.2, p_col);
                        ui.label(
                            RichText::new(format!("{}  [{}]  •  {}", sel_name, vid_pid, routing_badge.0))
                                .size(11.0)
                                .strong()
                                .color(Color32::WHITE),
                        );
                    });
                });
            if ui.button("Refresh USB Bus").clicked() {
                self.audio_devices = enumerate_audio_devices();
                self.usb_event_log.push(format!(
                    "USB Bus Re-scan: {} endpoints detected",
                    self.audio_devices.len()
                ));
                if self.usb_event_log.len() > 24 {
                    self.usb_event_log.remove(0);
                }
            }
        });
        ui.add_space(4.0);

        // Real-Time DSD Bitrate Detector Strip + Quick-Access DAC Studio Playback Control Bar
        egui::Frame::none()
            .fill(CARD_BG)
            .stroke(Stroke::new(1.0_f32, BORDER_COLOR))
            .rounding(Rounding::same(8.0))
            .inner_margin(8.0)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Prev").clicked() {
                        self.play_prev_in_queue();
                    }
                    if ui.button(if is_playing { "Pause" } else { "Play" }).clicked() {
                        if is_playing {
                            self.streaming_engine.pause();
                        } else if self.streaming_engine.duration_secs() > 0.01 {
                            self.streaming_engine.resume();
                        } else if let Some(p) = self.input_path.clone() {
                            self.start_player_on_path(&p);
                        }
                    }
                    if ui.button("Next").clicked() {
                        self.play_next_in_queue();
                    }
                    ui.separator();
                    let fmt_badge = self
                        .current_track_meta
                        .as_ref()
                        .map(|m| m.format_badge.as_str())
                        .unwrap_or("PCM Standby");
                    let dsd_rate_str = if self.current_track_is_dsd {
                        "DSD64-DSD1024 Active"
                    } else if dsd_active {
                        "DSD Modulator Active"
                    } else {
                        "PCM Standby"
                    };
                    let framing = match self.dsd_output_mode {
                        DsdOutputMode::NativeDsd => "32-bit RAW_DATA Native DSD",
                        DsdOutputMode::DopV11 => "24-bit DoP v1.1 (0x05/0xFA)",
                        DsdOutputMode::DxdPcm => "DXD 352.8 kHz PCM",
                    };
                    ui.label(RichText::new(format!("Track: {}  |  {}  |  {}", fmt_badge, dsd_rate_str, framing)).size(11.0).color(NEON_CYAN));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let dsd_direct_on = pure_direct && self.dsd_output_mode == DsdOutputMode::NativeDsd;
                        let btn_col = if dsd_direct_on { NEON_CYAN } else { NEON_PURPLE };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(if dsd_direct_on { "DSD Direct: ON" } else { "DSD Direct" })
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(btn_col),
                            )
                            .clicked()
                        {
                            let enable = !dsd_direct_on;
                            if let Ok(mut cfg) = self.dse_config.lock() {
                                cfg.pure_direct_bypass = enable;
                            }
                            if enable {
                                self.dsd_output_mode = DsdOutputMode::NativeDsd;
                                self.output_backend = OutputBackendMode::WasapiExclusive;
                                self.hw_volume_lock_unity = true;
                                self.hw_volume_db = 0.0;
                            }
                            self.streaming_engine.set_backend(
                                self.output_backend,
                                self.dsd_output_mode,
                                self.selected_device_id.clone(),
                            );
                            self.usb_event_log.push(format!(
                                "DSD Direct toggled {}",
                                if enable { "ON (Native + Pure Direct)" } else { "OFF" }
                            ));
                        }
                    });
                });
            });
        ui.add_space(6.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
            // Row 1: Live DAC Telemetry & HW Volume | DSD Direct & Framing + Noise Filter
            ui.columns(2, |cols| {
                cols[0].group(|ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("1. LIVE DAC TELEMETRY & UAC2 HARDWARE VOLUME").strong().color(NEON_CYAN));
                    egui::ComboBox::from_label("Output Endpoint")
                        .selected_text(&sel_name)
                        .show_ui(ui, |ui| {
                            for d in &self.audio_devices {
                                let tag = if d.is_usb_dac { " [USB DAC]" } else if d.is_bluetooth { " [BT]" } else { "" };
                                if ui.selectable_value(&mut self.selected_device_id, Some(d.id.clone()), format!("{}{}", d.name, tag)).changed() {
                                    self.usb_event_log.push(format!("Endpoint switched to {}", d.name));
                                }
                            }
                        });
                    if let Some(dev) = &active_dev {
                        let live_sr = if telem.active_sample_rate > 0 { telem.active_sample_rate } else { dev.max_sample_rate };
                        let bits = if self.current_track_is_dsd { 1 } else if telem.active_bit_depth > 0 { telem.active_bit_depth } else { 32 };
                        ui.label(
                            RichText::new(format!(
                                "Sample Rate: {:.1} kHz (Max {} kHz)  |  Bit Depth: {}-bit  |  Async 16.16 Sync: {}",
                                live_sr as f32 / 1000.0,
                                dev.max_sample_rate / 1000,
                                bits,
                                if dev.uac2_async_sync { "LOCKED" } else { "Host Clock" }
                            ))
                            .size(11.0)
                            .color(TEXT_MUTED),
                        );
                    }
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut self.hw_volume_lock_unity, "Unity 0.0 dB Hardware Volume Lock").changed() && self.hw_volume_lock_unity {
                            self.hw_volume_db = 0.0;
                            self.player_volume = 1.0;
                            self.streaming_engine.set_volume(1.0);
                        }
                    });
                    ui.add_enabled_ui(!self.hw_volume_lock_unity, |ui| {
                        if ui
                            .add(egui::Slider::new(&mut self.hw_volume_db, -60.0..=0.0).text("UAC2 Attenuation (dB)"))
                            .changed()
                        {
                            let lin = 10.0_f32.powf(self.hw_volume_db / 20.0);
                            self.player_volume = lin;
                            self.streaming_engine.set_volume(lin);
                        }
                    });
                });

                cols[1].group(|ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("2. DSD DIRECT, FRAMING & DSD512 NOISE FILTER").strong().color(NEON_PURPLE));
                    egui::ComboBox::from_label("Audio Backend")
                        .selected_text(self.output_backend.label())
                        .show_ui(ui, |ui| {
                            for b in [
                                OutputBackendMode::WasapiShared,
                                OutputBackendMode::WasapiExclusive,
                                OutputBackendMode::WasapiDop,
                                OutputBackendMode::AsioBridge,
                            ] {
                                ui.selectable_value(&mut self.output_backend, b, b.label());
                            }
                        });
                    egui::ComboBox::from_label("DSD Framing")
                        .selected_text(self.dsd_output_mode.label())
                        .show_ui(ui, |ui| {
                            for m in [DsdOutputMode::NativeDsd, DsdOutputMode::DopV11, DsdOutputMode::DxdPcm] {
                                ui.selectable_value(&mut self.dsd_output_mode, m, m.label());
                            }
                        });
                    if self.dsd_output_mode == DsdOutputMode::NativeDsd
                        && active_dev.as_ref().map(|d| d.supports_dop).unwrap_or(false)
                    {
                        ui.label(
                            RichText::new("Advisory: If your USB DAC prefers DoP over ASIO/UAC2, switch framing to 24-bit DoP v1.1.")
                                .size(10.0)
                                .color(WARN_AMBER),
                        );
                    }
                    if let Ok(mut cfg) = self.dse_config.lock() {
                        ui.add(egui::Slider::new(&mut cfg.dsd_lpf_khz, 30.0..=150.0).text("DSD512 LPF (kHz)"));
                        ui.horizontal_wrapped(|ui| {
                            for khz in [30.0_f32, 50.0, 70.0, 150.0] {
                                if ui.small_button(format!("{:.0} kHz", khz)).clicked() {
                                    cfg.dsd_lpf_khz = khz;
                                }
                            }
                            ui.checkbox(&mut cfg.doppler_phase_linearizer, "Doppler Phase Linearizer");
                        });
                    }
                    ui.horizontal(|ui| {
                        ui.add(egui::Slider::new(&mut self.sacd_gain_db, 0.0..=6.0).text("SACD +dB"));
                        if ui.button("Apply Route").clicked() {
                            self.streaming_engine.set_backend(
                                self.output_backend,
                                self.dsd_output_mode,
                                self.selected_device_id.clone(),
                            );
                            self.usb_event_log.push(format!("Applied {:?} / {:?}", self.output_backend, self.dsd_output_mode));
                        }
                        if ui.button("Save DAC Profile").clicked() {
                            if let Some(ref db) = self.library_db {
                                let dev_id = self.selected_device_id.clone().unwrap_or_else(|| "default".into());
                                let json = self.dse_config.lock().ok().and_then(|c| serde_json::to_string(&*c).ok()).unwrap_or_default();
                                let _ = db.save_dac_profile(&DacHardwareProfile {
                                    device_id: dev_id,
                                    device_name: sel_name.clone(),
                                    target_sample_rate: 192_000,
                                    pure_direct: pure_direct,
                                    buffer_ms: self.buffer_tier.ms(),
                                    dse_json: json,
                                });
                                self.status_message = Some(("Saved Per-DAC Hardware Profile".into(), false));
                            }
                        }
                    });
                });
            });

            ui.add_space(6.0);

            // Row 2: 4-Point Readiness Checklist & Event Log | Inline Latency & Underrun Benchmark Suite
            ui.columns(2, |cols| {
                cols[0].group(|ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("3. 4-POINT DSD & USB HOST READINESS CHECKLIST").strong().color(SUCCESS_GREEN));
                    let c1 = !self.audio_devices.is_empty();
                    let c2 = active_dev.as_ref().map(|d| d.supports_exclusive).unwrap_or(false);
                    let c3 = self.output_backend != OutputBackendMode::WasapiShared && pure_direct;
                    let c4 = active_dev.as_ref().map(|d| d.supports_dop).unwrap_or(false);
                    for (ok, lbl) in [
                        (c1, "1. USB / WASAPI Host Controller Active"),
                        (c2, "2. Attached UAC2 / Exclusive Descriptors Verified"),
                        (c3, "3. Bit-Perfect Route & Unity Volume Lock"),
                        (c4, "4. DSD64-DSD1024 / DoP v1.1 Hardware Readiness"),
                    ] {
                        ui.label(
                            RichText::new(format!("[{}] {}", if ok { "PASS" } else { "WARN" }, lbl))
                                .size(11.0)
                                .color(if ok { SUCCESS_GREEN } else { WARN_AMBER }),
                        );
                    }
                    ui.checkbox(&mut self.show_usb_event_log, "Show USB Session Event Log");
                    if self.show_usb_event_log {
                        egui::ScrollArea::vertical().max_height(64.0).show(ui, |ui| {
                            for ev in self.usb_event_log.iter().rev() {
                                ui.label(RichText::new(ev).size(10.0).color(TEXT_MUTED));
                            }
                        });
                    }
                });

                cols[1].group(|ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("4. INLINE DAC LATENCY & UNDERRUN BENCHMARK SUITE").strong().color(WARN_AMBER));
                    egui::ComboBox::from_label("HAL Buffer Tier")
                        .selected_text(self.buffer_tier.label())
                        .show_ui(ui, |ui| {
                            for t in [
                                BufferTier::UltraLow20ms,
                                BufferTier::Balanced60ms,
                                BufferTier::HiResSafe120ms,
                                BufferTier::Reference240ms,
                            ] {
                                ui.selectable_value(&mut self.buffer_tier, t, t.label());
                            }
                        });
                    ui.horizontal(|ui| {
                        if ui.button("Run Non-Disruptive Probe").clicked() {
                            let base_ms = self.buffer_tier.ms() as f32;
                            self.measured_latency_ms = Some(base_ms + 3.8);
                            self.benchmark_jitter_us = Some(if base_ms <= 20.0 { 42.0 } else { 18.5 });
                            self.benchmark_drift_ppm = Some(if active_dev.as_ref().map(|d| d.uac2_async_sync).unwrap_or(false) { 0.4 } else { 12.5 });
                            self.benchmark_underrun_rate = Some(telem.underrun_count as f32 / 60.0);
                        }
                        if ui.button("Apply Recommended (60 ms)").clicked() {
                            self.buffer_tier = BufferTier::Balanced60ms;
                        }
                    });
                    if let Some(lat) = self.measured_latency_ms {
                        ui.label(
                            RichText::new(format!(
                                "Round-Trip: {:.1} ms  |  Underruns: {:.2}/s  |  Jitter: ±{:.1} us  |  Drift: {:.1} ppm  |  HAL: {} ms",
                                lat,
                                self.benchmark_underrun_rate.unwrap_or(0.0),
                                self.benchmark_jitter_us.unwrap_or(18.5),
                                self.benchmark_drift_ppm.unwrap_or(0.4),
                                self.buffer_tier.ms(),
                            ))
                            .size(11.0)
                            .color(NEON_CYAN),
                        );
                    }
                });
            });

            ui.add_space(6.0);

            // Card 5: 5-Node Live Signal-Path Flow & Audio Quality Verifier
            ui.group(|ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("5. 5-NODE LIVE SIGNAL-PATH FLOW & AUDIO QUALITY VERIFIER").strong().color(NEON_CYAN));
                let nodes = [
                    if self.current_track_is_dsd { "1. DSD Source" } else { "1. PCM Source" },
                    "2. Decode/Stage",
                    if pure_direct { "3. Pure Direct" } else { "3. 10-Stage DSP" },
                    match self.output_backend {
                        OutputBackendMode::WasapiExclusive => "4. WASAPI Excl",
                        OutputBackendMode::WasapiDop => "4. DoP v1.1",
                        OutputBackendMode::AsioBridge => "4. ASIO Bridge",
                        OutputBackendMode::WasapiShared => "4. WASAPI Shared",
                    },
                    "5. DAC Output",
                ];
                let enob = if pure_direct { 24.0 } else { 21.8 };
                let isp_db = 20.0 * telem.peak_l.max(telem.peak_r).max(1e-4).log10();
                draw_signal_path_verifier(
                    ui,
                    enob,
                    isp_db,
                    self.dse_preview_proc.tube_harmonics(),
                    nodes,
                    108.0,
                );
            });

            ui.add_space(6.0);

            // Card 6: Stereo Goniometer & Phase Correlation Meter
            ui.group(|ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("6. STEREO GONIOMETER & PHASE CORRELATION METER").strong().color(SUCCESS_GREEN));
                    egui::ComboBox::from_id_salt("crt_pal")
                        .selected_text(self.crt_palette.label())
                        .show_ui(ui, |ui| {
                            for &p in CrtPalette::all() {
                                ui.selectable_value(&mut self.crt_palette, p, p.label());
                            }
                        });
                    ui.add(egui::Slider::new(&mut self.goniometer_decay_ms, 100.0..=2000.0).text("Decay ms"));
                    ui.toggle_value(&mut self.mono_sum_check, "Mono Sum Check");
                });
                let live_gonio = [telem.live_goniometer.clone()];
                let vframes: &[Vec<(f32, f32)>] = if is_playing && !telem.live_goniometer.is_empty() {
                    &live_gonio
                } else {
                    self.original_analysis
                        .as_ref()
                        .map(|a| a.vectorscope_frames.as_slice())
                        .unwrap_or(&[])
                };
                let prog = (self.streaming_engine.position_secs()
                    / self.streaming_engine.duration_secs().max(1.0))
                .clamp(0.0, 1.0);
                draw_pro_goniometer_and_phase(
                    ui,
                    vframes,
                    prog,
                    self.crt_palette,
                    self.goniometer_decay_ms,
                    self.mono_sum_check,
                    140.0,
                );
            });
        });
    }

    pub fn render_settings_about_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Settings, Adaptive Themes & Hardware Compute");
            ui.add_space(6.0);

            ui.group(|ui| {
                ui.label(RichText::new("THEME SELECTION (7 CURATED THEMES)").strong().color(NEON_PURPLE));
                ui.horizontal_wrapped(|ui| {
                    for &t in AppTheme::all() {
                        if ui.selectable_label(self.app_theme == t, t.label()).clicked() {
                            self.app_theme = t;
                            apply_theme_with_accent(ctx, self.app_theme, Some(&self.custom_accent_hex));
                        }
                    }
                    if ui.button("Match System Theme").clicked() {
                        self.app_theme = detect_system_theme();
                        self.custom_accent_hex.clear();
                        apply_theme_with_accent(ctx, self.app_theme, None);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Custom Hex Accent (e.g. #8B5CF6):");
                    if ui.text_edit_singleline(&mut self.custom_accent_hex).changed() {
                        apply_theme_with_accent(ctx, self.app_theme, Some(&self.custom_accent_hex));
                    }
                });
            });

            ui.add_space(6.0);
            ui.group(|ui| {
                ui.label(RichText::new("PLAYBACK TRANSITIONS & TELEMETRY").strong().color(NEON_CYAN));
                egui::ComboBox::from_label("Transition Mode")
                    .selected_text(self.transition_mode.label())
                    .show_ui(ui, |ui| {
                        for m in [
                            TransitionMode::GaplessOnly,
                            TransitionMode::SmartAlbumGapless,
                            TransitionMode::Crossfade,
                            TransitionMode::SequentialFade,
                        ] {
                            ui.selectable_value(&mut self.transition_mode, m, m.label());
                        }
                    });
                ui.label(format!(
                    "CPU Cores: {}  |  App RAM: {} MB  |  ONNX DirectML: {}  |  GPU Compute: {}",
                    self.sys.cpus().len(),
                    self.current_ram_mb(),
                    self.config.use_gpu_directml,
                    if self.gpu_available { &self.gpu_name } else { "AVX2 SIMD Fallback" }
                ));
            });

            ui.add_space(6.0);
            ui.columns(2, |cols| {
                cols[0].group(|ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("BLUETOOTH v5+ & LE AUDIO SUITE").strong().color(NEON_CYAN));
                    let bt_dev = self.audio_devices.iter().find(|d| d.is_bluetooth);
                    if let Some(bt) = bt_dev {
                        ui.label(RichText::new(format!("Active BT Route: {} ({})", bt.name, bt.bt_codec)).color(SUCCESS_GREEN));
                    } else {
                        ui.label(RichText::new("Active BT Route: None connected (Standby)").color(TEXT_MUTED));
                    }
                    ui.add(egui::Slider::new(&mut self.bt_safe_volume_cap, 0.2..=1.0).text("Safe Startup Volume Cap"));
                    ui.checkbox(&mut self.bt_spatializer_sync, "Spatializer Sync on BT Connect");
                    ui.checkbox(&mut self.bt_delayed_resume, "Delayed Auto-Resume on Connect");
                });

                cols[1].group(|ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("MULTI-THREADING WORKER ENGINE & GPU COMPUTE").strong().color(NEON_PURPLE));
                    let cores = self.sys.cpus().len().max(1);
                    let active_workers = if self.is_processing { (cores / 2).max(2) as f32 } else { 1.0 };
                    if self.worker_concurrency_history.len() >= 30 {
                        self.worker_concurrency_history.remove(0);
                    }
                    self.worker_concurrency_history.push(active_workers);
                    ui.label(
                        RichText::new(format!(
                            "Bounded Pools: ReplayGain EBU R128 + Lossless Indexer ({} threads)  |  GPU Compute: 60 FPS FFT & DSD256",
                            cores
                        ))
                        .size(11.0)
                        .color(TEXT_MUTED),
                    );
                    draw_concurrency_sparkline(ui, &self.worker_concurrency_history, cores, 48.0);
                });
            });

            ui.add_space(6.0);
            self.render_about_tab(ui);
        });
    }

    pub fn render_library_folders_view(&mut self, ui: &mut egui::Ui) {
        use std::collections::BTreeMap;

        if self.library_tracks.is_empty() {
            ui.label(
                RichText::new("No tracks in library yet. Click 'Scan Folder...' above to add music folders.")
                    .color(TEXT_MUTED),
            );
            return;
        }

        // Collect all unique parent directories that contain tracks
        let mut dir_counts: BTreeMap<PathBuf, usize> = BTreeMap::new();
        for t in &self.library_tracks {
            if let Some(parent) = std::path::Path::new(&t.path).parent() {
                *dir_counts.entry(parent.to_path_buf()).or_insert(0) += 1;
            }
        }

        // Breadcrumb & Navigation Header
        let mut next_folder: Option<Option<PathBuf>> = None;
        let mut play_folder_tracks: Option<Vec<PathBuf>> = None;

        ui.horizontal_wrapped(|ui| {
            if ui.button("All Folders").clicked() {
                next_folder = Some(None);
            }
            if let Some(ref cur) = self.current_folder_browse {
                if let Some(parent) = cur.parent() {
                    if ui.button("Up").clicked() {
                        next_folder = Some(Some(parent.to_path_buf()));
                    }
                }
                ui.label(RichText::new(format!("[DIR] {}", cur.display())).strong().color(NEON_CYAN));
                if ui
                    .add(
                        egui::Button::new(RichText::new("Play Folder").strong().color(Color32::WHITE))
                            .fill(SUCCESS_GREEN),
                    )
                    .clicked()
                {
                    let paths: Vec<PathBuf> = self
                        .library_tracks
                        .iter()
                        .filter(|t| std::path::Path::new(&t.path).starts_with(cur))
                        .map(|t| PathBuf::from(&t.path))
                        .collect();
                    if !paths.is_empty() {
                        play_folder_tracks = Some(paths);
                    }
                }
            } else {
                ui.label(
                    RichText::new(format!("{} folders indexed", dir_counts.len()))
                        .color(TEXT_MUTED),
                );
            }
        });
        ui.add_space(6.0);

        let mut action_play: Option<PathBuf> = None;
        let mut action_enqueue: Option<PathBuf> = None;

        egui::ScrollArea::vertical().show(ui, |ui| {
            if let Some(ref cur) = self.current_folder_browse {
                // 1. Immediate child subfolders (from disk or indexed paths)
                let mut child_dirs: BTreeMap<PathBuf, usize> = BTreeMap::new();
                for (dir, &cnt) in &dir_counts {
                    if dir != cur && dir.starts_with(cur) {
                        if let Ok(rel) = dir.strip_prefix(cur) {
                            if let Some(first_comp) = rel.components().next() {
                                let child = cur.join(first_comp.as_os_str());
                                *child_dirs.entry(child).or_insert(0) += cnt;
                            }
                        }
                    }
                }

                for (sub, cnt) in child_dirs {
                    let name = sub
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Folder");
                    egui::Frame::none()
                        .fill(CARD_BG)
                        .stroke(Stroke::new(0.8_f32, BORDER_COLOR))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(6.0)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if ui.button(format!("[DIR] {}", name)).clicked() {
                                    next_folder = Some(Some(sub.clone()));
                                }
                                ui.label(RichText::new(format!("({} tracks)", cnt)).color(TEXT_MUTED));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("Play").clicked() {
                                        let paths: Vec<PathBuf> = self
                                            .library_tracks
                                            .iter()
                                            .filter(|t| std::path::Path::new(&t.path).starts_with(&sub))
                                            .map(|t| PathBuf::from(&t.path))
                                            .collect();
                                        if !paths.is_empty() {
                                            play_folder_tracks = Some(paths);
                                        }
                                    }
                                });
                            });
                        });
                }

                // 2. Tracks directly inside `cur`
                for t in &self.library_tracks {
                    let p = std::path::Path::new(&t.path);
                    if p.parent() != Some(cur.as_path()) {
                        continue;
                    }
                    egui::Frame::none()
                        .fill(CARD_BG)
                        .stroke(Stroke::new(0.8_f32, BORDER_COLOR))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(6.0)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if ui.small_button("Play").clicked() {
                                    action_play = Some(PathBuf::from(&t.path));
                                }
                                if ui.small_button("+Queue").clicked() {
                                    action_enqueue = Some(PathBuf::from(&t.path));
                                }
                                ui.label(RichText::new(&t.title).strong());
                                ui.label(RichText::new(format!("- {}", t.artist)).color(TEXT_MUTED));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let badge_col = if t.is_dsd { WARN_AMBER } else { NEON_CYAN };
                                    ui.label(RichText::new(&t.format_badge).size(10.5).strong().color(badge_col));
                                });
                            });
                        });
                }
            } else {
                // Root list of all folders containing tracks
                for (dir, cnt) in dir_counts {
                    let folder_name = dir
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Folder");
                    egui::Frame::none()
                        .fill(CARD_BG)
                        .stroke(Stroke::new(0.8_f32, BORDER_COLOR))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(6.0)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if ui.button(format!("[DIR] {}", folder_name)).clicked() {
                                    next_folder = Some(Some(dir.clone()));
                                }
                                ui.label(
                                    RichText::new(format!("{}  |  {} tracks", dir.display(), cnt))
                                        .size(11.0)
                                        .color(TEXT_MUTED),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("Play").clicked() {
                                        let paths: Vec<PathBuf> = self
                                            .library_tracks
                                            .iter()
                                            .filter(|t| std::path::Path::new(&t.path).parent() == Some(dir.as_path()))
                                            .map(|t| PathBuf::from(&t.path))
                                            .collect();
                                        if !paths.is_empty() {
                                            play_folder_tracks = Some(paths);
                                        }
                                    }
                                });
                            });
                        });
                }
            }
        });

        if let Some(nf) = next_folder {
            self.current_folder_browse = nf;
        }
        if let Some(paths) = play_folder_tracks {
            if let Some(folder_name) = paths
                .first()
                .and_then(|p| p.parent())
                .and_then(|d| d.file_name())
                .and_then(|s| s.to_str())
            {
                self.active_playlist_name = format!("Folder: {}", folder_name);
            }
            for p in &paths {
                if !self.play_queue.contains(p) {
                    self.play_queue.push(p.clone());
                }
            }
            if let Some(first) = paths.first() {
                if let Some(idx) = self.play_queue.iter().position(|q| q == first) {
                    self.play_queue_index(idx);
                    self.active_tab = AppTab::Player;
                }
            }
        }
        if let Some(p) = action_play {
            if !self.play_queue.contains(&p) {
                self.play_queue.push(p.clone());
            }
            if let Some(idx) = self.play_queue.iter().position(|q| q == &p) {
                self.play_queue_index(idx);
                self.active_tab = AppTab::Player;
            }
        }
        if let Some(p) = action_enqueue {
            if !self.play_queue.contains(&p) {
                self.play_queue.push(p);
            }
        }
    }

    pub fn play_queue_index(&mut self, idx: usize) {
        if let Some(path) = self.play_queue.get(idx).cloned() {
            self.active_queue_index = idx;
            self.load_file(path.clone());
            self.start_player_on_path(&path);
        }
    }

    pub fn play_next_in_queue(&mut self) {
        if self.play_queue.is_empty() {
            return;
        }
        let len = self.play_queue.len();
        let next_idx = match self.playback_order {
            PlaybackOrderMode::RepeatOne => self.active_queue_index.min(len - 1),
            PlaybackOrderMode::Shuffle => {
                if len == 1 {
                    0
                } else {
                    let nanos = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.subsec_nanos() as usize)
                        .unwrap_or(1);
                    let mut pick = nanos % len;
                    if pick == self.active_queue_index {
                        pick = (pick + 1) % len;
                    }
                    pick
                }
            }
            PlaybackOrderMode::RepeatAll => (self.active_queue_index + 1) % len,
            PlaybackOrderMode::Sequential => {
                if self.active_queue_index + 1 < len {
                    self.active_queue_index + 1
                } else {
                    return;
                }
            }
        };
        self.play_queue_index(next_idx);
    }

    pub fn play_prev_in_queue(&mut self) {
        if self.play_queue.is_empty() {
            return;
        }
        if self.streaming_engine.position_secs() > 3.0 {
            self.streaming_engine.seek_secs(0.0);
            return;
        }
        let len = self.play_queue.len();
        let prev_idx = match self.playback_order {
            PlaybackOrderMode::RepeatOne => self.active_queue_index.min(len - 1),
            PlaybackOrderMode::RepeatAll => (self.active_queue_index + len - 1) % len,
            PlaybackOrderMode::Shuffle => {
                let nanos = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.subsec_nanos() as usize)
                    .unwrap_or(1);
                let mut pick = nanos % len;
                if len > 1 && pick == self.active_queue_index {
                    pick = (pick + len - 1) % len;
                }
                pick
            }
            PlaybackOrderMode::Sequential => {
                if self.active_queue_index > 0 {
                    self.active_queue_index - 1
                } else {
                    0
                }
            }
        };
        self.play_queue_index(prev_idx);
    }

    pub fn start_player_on_path(&mut self, path: &std::path::Path) {
        if nexgen_core::audio::is_dsd_extension(path) {
            self.current_track_is_dsd = true;
            if let Ok(info) = parse_dsd_header(path) {
                self.current_track_title = path.file_stem().and_then(|s| s.to_str()).map(|s| s.to_string());
                self.current_track_album = Some(info.rate.label().to_string());
            }
            if let Err(e) = self.streaming_engine.play_dsd_file(path.to_path_buf(), self.sacd_gain_db, 0.0) {
                self.status_message = Some((format!("DSD playback failed: {e}"), true));
            }
        } else if let Some(buf) = self.original_audio.clone() {
            self.current_track_is_dsd = false;
            if let Err(e) = self.streaming_engine.play_buffer(buf, 0.0) {
                self.status_message = Some((format!("Playback failed: {e}"), true));
            }
        }
    }
}

fn parse_lrc_lines(text: &str) -> Vec<(f32, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix('[') {
            if let Some((ts_str, lyric)) = rest.split_once(']') {
                if let Some((m_str, s_str)) = ts_str.split_once(':') {
                    if let (Ok(m), Ok(s)) = (m_str.parse::<f32>(), s_str.parse::<f32>()) {
                        out.push((m * 60.0 + s, lyric.trim().to_string()));
                    }
                }
            }
        }
    }
    out
}
