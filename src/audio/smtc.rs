use crossbeam_channel::{unbounded, Receiver};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtcCommand {
    Play,
    Pause,
    Toggle,
    Stop,
    Next,
    Previous,
}

#[cfg(windows)]
pub struct WindowsSmtc {
    controls: souvlaki::MediaControls,
    pub rx: Receiver<SmtcCommand>,
}

#[cfg(windows)]
impl WindowsSmtc {
    pub fn try_new(hwnd: Option<*mut std::ffi::c_void>) -> Option<Self> {
        let hwnd_ptr = hwnd?;
        use souvlaki::{MediaControlEvent, MediaControls, PlatformConfig};
        let config = PlatformConfig {
            dbus_name: "reviva_nexgen_atmosplayer",
            display_name: "Reviva NexGen AtmosPlayer",
            hwnd: Some(hwnd_ptr),
        };
        let mut controls = MediaControls::new(config).ok()?;
        let (tx, rx) = unbounded();
        controls
            .attach(move |event: MediaControlEvent| {
                let cmd = match event {
                    MediaControlEvent::Play => Some(SmtcCommand::Play),
                    MediaControlEvent::Pause => Some(SmtcCommand::Pause),
                    MediaControlEvent::Toggle => Some(SmtcCommand::Toggle),
                    MediaControlEvent::Stop => Some(SmtcCommand::Stop),
                    MediaControlEvent::Next => Some(SmtcCommand::Next),
                    MediaControlEvent::Previous => Some(SmtcCommand::Previous),
                    _ => None,
                };
                if let Some(c) = cmd {
                    let _ = tx.send(c);
                }
            })
            .ok()?;
        Some(Self { controls, rx })
    }

    pub fn set_metadata(&mut self, title: &str, artist: &str, album: &str) {
        let _ = self.controls.set_metadata(souvlaki::MediaMetadata {
            title: Some(title),
            artist: Some(artist),
            album: Some(album),
            ..Default::default()
        });
    }

    pub fn set_playback(&mut self, playing: bool) {
        let state = if playing {
            souvlaki::MediaPlayback::Playing { progress: None }
        } else {
            souvlaki::MediaPlayback::Paused { progress: None }
        };
        let _ = self.controls.set_playback(state);
    }
}

#[cfg(not(windows))]
pub struct WindowsSmtc {
    pub rx: Receiver<SmtcCommand>,
}

#[cfg(not(windows))]
impl WindowsSmtc {
    pub fn try_new(_hwnd: Option<*mut std::ffi::c_void>) -> Option<Self> {
        let (_tx, rx) = unbounded();
        Some(Self { rx })
    }
    pub fn set_metadata(&mut self, _title: &str, _artist: &str, _album: &str) {}
    pub fn set_playback(&mut self, _playing: bool) {}
}
