use std::{fs::File, path::Path};

use anyhow::Result;
use chrono::Duration;
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player};

struct AudioBackend {
    _device_sink: MixerDeviceSink,
    player: Player,
}

pub struct AudioPlayer {
    backend: Option<AudioBackend>,
}

impl AudioPlayer {
    pub fn new() -> Self {
        match DeviceSinkBuilder::open_default_sink() {
            Ok(device) => {
                let player = Player::connect_new(device.mixer());
                Self {
                    backend: Some(AudioBackend {
                        _device_sink: device,
                        player,
                    }),
                }
            }
            Err(err) => {
                eprintln!("Warning: audio output unavailable ({err}), running without audio");
                Self { backend: None }
            }
        }
    }

    pub fn play_file(&self, path: &Path) -> Result<()> {
        let Some(backend) = &self.backend else {
            anyhow::bail!("No audio output available");
        };
        let file = File::open(path)?;
        let source = Decoder::try_from(file)?;
        backend.player.clear();
        backend.player.append(source);
        backend.player.play();
        Ok(())
    }

    pub fn pause(&self) {
        let Some(backend) = &self.backend else {
            return;
        };
        if backend.player.is_paused() {
            backend.player.play();
        } else {
            backend.player.pause();
        }
    }

    pub fn is_pause(&self) -> bool {
        self.backend
            .as_ref()
            .is_none_or(|backend| backend.player.is_paused())
    }

    pub fn is_finished(&self) -> bool {
        self.backend
            .as_ref()
            .is_none_or(|backend| backend.player.empty())
    }

    pub fn set_volume(&self, volume: f32) {
        if let Some(backend) = &self.backend {
            backend.player.set_volume(volume);
        }
    }

    pub fn position(&self) -> Duration {
        let Some(backend) = &self.backend else {
            return Duration::zero();
        };
        Duration::from_std(backend.player.get_pos()).expect("Failed to get duration")
    }

    pub fn seek(&self, target: Duration) {
        if let Some(backend) = &self.backend {
            let _ = backend
                .player
                .try_seek(target.to_std().expect("Failed to convert duration"));
        }
    }
}
