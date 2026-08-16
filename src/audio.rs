use std::io::Cursor;

const START_SOUND: &[u8] = include_bytes!("../assets/sounds/pomodoro-start.ogg");
const BREAK_SOUND: &[u8] = include_bytes!("../assets/sounds/pomodoro-break.ogg");
const FINISH_SOUND: &[u8] = include_bytes!("../assets/sounds/pomodoro-finish.ogg");

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SoundCue {
    Start,
    Break,
    Finish,
}

impl SoundCue {
    const fn bytes(self) -> &'static [u8] {
        match self {
            Self::Start => START_SOUND,
            Self::Break => BREAK_SOUND,
            Self::Finish => FINISH_SOUND,
        }
    }
}

pub struct AudioPlayer {
    stream: Option<rodio::OutputStream>,
    enabled: bool,
}

impl AudioPlayer {
    pub fn new(enabled: bool) -> Self {
        Self {
            stream: enabled
                .then(rodio::OutputStreamBuilder::open_default_stream)
                .and_then(Result::ok),
            enabled,
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if enabled && self.stream.is_none() {
            self.stream = rodio::OutputStreamBuilder::open_default_stream().ok();
        }
    }

    pub fn play(&self, cue: SoundCue) {
        if !self.enabled {
            return;
        }
        let Some(stream) = &self.stream else {
            return;
        };
        if let Ok(sink) = rodio::play(stream.mixer(), Cursor::new(cue.bytes())) {
            sink.set_volume(0.7);
            sink.detach();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_pomodoro_sounds_are_valid_audio() {
        for cue in [SoundCue::Start, SoundCue::Break, SoundCue::Finish] {
            rodio::Decoder::try_from(Cursor::new(cue.bytes())).expect("valid bundled OGG sound");
        }
    }
}
