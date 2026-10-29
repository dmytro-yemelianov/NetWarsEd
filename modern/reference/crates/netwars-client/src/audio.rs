//! Small synthesized PCM effects; no asset downloads or simulation dependencies.
#[cfg(feature = "legacy-planar")]
use crate::effects::CueKind;

pub const SAMPLE_RATE: u32 = 44_100;

/// Original single-channel selector and timer-interrupt state.
pub struct PcSpeaker {
    tables: [Vec<u16>; 5],
    pub selected: Option<usize>,
    pub next: usize,
    pub remaining: i16,
    pub current: Option<u16>,
}

impl PcSpeaker {
    pub fn new(tables: [Vec<u16>; 5]) -> Self {
        assert!(tables
            .iter()
            .all(|t| !t.is_empty() && t.len() <= i16::MAX as usize));
        Self {
            tables,
            selected: None,
            next: 0,
            remaining: 0,
            current: None,
        }
    }

    /// The selector changes the queued sequence, not the tone already playing.
    pub fn select(&mut self, cue: crate::spatial::SpeakerCue, enabled: bool, shields: i16) {
        if !enabled || shields == 0 {
            return;
        }
        let index = speaker_index(cue);
        self.selected = Some(index);
        self.next = 0;
        self.remaining = self.tables[index].len() as i16;
    }

    /// Execute the IR-generated speaker ISR transition for one timer interrupt.
    pub fn interrupt(&mut self) -> Option<u16> {
        let divisor = if self.remaining != 0 {
            self.tables[self
                .selected
                .expect("positive count needs a selected table")][self.next]
        } else {
            0
        };
        let state = netwars_spatial::speaker_tick(self.remaining, divisor as i16);
        self.remaining = state.remaining;
        if state.enabled {
            self.next += 1;
            self.current = Some(state.divisor);
        } else {
            self.current = None;
        }
        self.current
    }

    pub fn reset(&mut self) {
        self.selected = None;
        self.next = 0;
        self.remaining = 0;
        self.current = None;
    }
}

/// Host timer phase is continuous across cue selections.
pub struct PcSpeakerClock {
    pub speaker: PcSpeaker,
    phase: f64,
}

impl PcSpeakerClock {
    pub fn new(tables: [Vec<u16>; 5]) -> Self {
        Self {
            speaker: PcSpeaker::new(tables),
            phase: 0.0,
        }
    }

    /// None means no interrupt; Some(None) is a gate-off interrupt.
    pub fn advance(&mut self, dt: f64) -> Option<Option<u16>> {
        if !dt.is_finite() || dt <= 0.0 {
            return None;
        }
        let elapsed = self.phase + dt;
        let count = (elapsed / crate::spatial::DISPLAY_STEP).floor() as usize;
        self.phase = elapsed % crate::spatial::DISPLAY_STEP;
        if count == 0 {
            return None;
        }
        let useful = count.min(self.speaker.remaining.max(0) as usize + 1);
        for _ in 0..useful {
            self.speaker.interrupt();
        }
        Some(self.speaker.current)
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.speaker.reset();
    }
}

fn speaker_index(cue: crate::spatial::SpeakerCue) -> usize {
    use crate::spatial::SpeakerCue::*;
    match cue {
        Explosion => 0,
        Damage => 1,
        Pickup => 2,
        Alert => 3,
        Shot => 4,
    }
}

/// A continuous tone is replaced only at a simulated timer interrupt.
pub fn synthesize_constant_speaker(divisor: u16) -> Vec<u8> {
    let count = SAMPLE_RATE / 4;
    let mut bytes = Vec::with_capacity(44 + count as usize * 2);
    bytes.extend(b"RIFF");
    bytes.extend((36 + count * 2).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16u32.to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(SAMPLE_RATE.to_le_bytes());
    bytes.extend((SAMPLE_RATE * 2).to_le_bytes());
    bytes.extend(2u16.to_le_bytes());
    bytes.extend(16u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend((count * 2).to_le_bytes());
    let period = if divisor == 0 {
        65536
    } else {
        u64::from(divisor)
    };
    let cycle = period * u64::from(SAMPLE_RATE);
    let mut phase = 0u64;
    for _ in 0..count {
        phase = (phase + 1_193_180) % cycle;
        let value: i16 = if phase * 2 < cycle { 6000 } else { -6000 };
        bytes.extend(value.to_le_bytes());
    }
    bytes
}

/// Render local DOS PIT divisors as a square wave. The first sound update is
/// delayed by one standard BIOS tick; wall-clock phase and PIT waveform are
/// approximations rather than an emulation of an entire PC audio device.
pub fn synthesize_speaker(divisors: &[u16]) -> Vec<u8> {
    let duration_ticks = divisors.len() as u64 + 1;
    let count = ((duration_ticks * u64::from(SAMPLE_RATE) * 65536) / 1_193_180) as u32;
    let mut bytes = Vec::with_capacity(44 + count as usize * 2);
    bytes.extend(b"RIFF");
    bytes.extend((36 + count * 2).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16u32.to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(SAMPLE_RATE.to_le_bytes());
    bytes.extend((SAMPLE_RATE * 2).to_le_bytes());
    bytes.extend(2u16.to_le_bytes());
    bytes.extend(16u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend((count * 2).to_le_bytes());
    let mut remaining = divisors.len() as i16;
    let mut phase = 0u64;
    let mut last_tick = u64::MAX;
    let mut period = 65536u64;
    let mut enabled = false;
    for sample in 0..count {
        let tick = (u64::from(sample) * 1_193_180) / (u64::from(SAMPLE_RATE) * 65536);
        if tick != last_tick {
            last_tick = tick;
            if tick > 0 {
                let divisor = divisors[(tick - 1) as usize];
                let state = netwars_spatial::speaker_tick(remaining, divisor as i16);
                remaining = state.remaining;
                enabled = state.enabled;
                period = if state.divisor == 0 {
                    65536
                } else {
                    u64::from(state.divisor)
                };
                phase = 0;
            }
        }
        let value: i16 = if enabled {
            let cycle = period * u64::from(SAMPLE_RATE);
            phase = (phase + 1_193_180) % cycle;
            if phase * 2 < cycle {
                6000
            } else {
                -6000
            }
        } else {
            0
        };
        bytes.extend(value.to_le_bytes());
    }
    bytes
}

#[cfg(feature = "gui")]
pub struct MissionSounds {
    source: MissionSoundSource,
    muted: bool,
}

#[cfg(feature = "gui")]
enum MissionSoundSource {
    Classic {
        clock: PcSpeakerClock,
        tones: Vec<(u16, macroquad::audio::Sound)>,
        playing: Option<u16>,
    },
    Fallback([macroquad::audio::Sound; 5]),
}

#[cfg(feature = "gui")]
fn output_speaker_tone(
    tones: &[(u16, macroquad::audio::Sound)],
    playing: &mut Option<u16>,
    next: Option<u16>,
) {
    use macroquad::audio::{play_sound, stop_sound, PlaySoundParams};
    if let Some(old) = playing.take() {
        if let Some((_, sound)) = tones.iter().find(|(divisor, _)| *divisor == old) {
            stop_sound(sound);
        }
    }
    if let Some(value) = next {
        let sound = &tones
            .iter()
            .find(|(divisor, _)| *divisor == value)
            .expect("known PIT divisor")
            .1;
        play_sound(
            sound,
            PlaySoundParams {
                looped: true,
                volume: 0.7,
            },
        );
        *playing = Some(value);
    }
}

#[cfg(feature = "gui")]
impl MissionSounds {
    pub async fn load() -> Result<Self, macroquad::Error> {
        use macroquad::audio::load_sound_from_bytes;
        let models = crate::classic_models::local_models();
        let source = if let Some(models) = models {
            let tables = models.speaker_tables().clone();
            let mut divisors: Vec<_> = tables.iter().flatten().copied().collect();
            divisors.sort_unstable();
            divisors.dedup();
            let mut tones = Vec::new();
            for divisor in divisors {
                tones.push((
                    divisor,
                    load_sound_from_bytes(&synthesize_constant_speaker(divisor)).await?,
                ));
            }
            MissionSoundSource::Classic {
                clock: PcSpeakerClock::new(tables),
                tones,
                playing: None,
            }
        } else {
            let mut sounds = Vec::new();
            for kind in [
                CueKind::Explosion,
                CueKind::Impact,
                CueKind::Shot,
                CueKind::Impact,
                CueKind::Shot,
            ] {
                sounds.push(load_sound_from_bytes(&synthesize(kind)).await?);
            }
            MissionSoundSource::Fallback(sounds.try_into().expect("five sounds"))
        };
        Ok(Self {
            source,
            muted: false,
        })
    }
    pub fn play(&mut self, cue: crate::spatial::SpeakerCue) {
        match &mut self.source {
            MissionSoundSource::Classic { clock, .. } => clock.speaker.select(cue, true, 1),
            MissionSoundSource::Fallback(sounds) if !self.muted => {
                for sound in sounds.iter() {
                    macroquad::audio::stop_sound(sound);
                }
                macroquad::audio::play_sound(
                    &sounds[speaker_index(cue)],
                    macroquad::audio::PlaySoundParams {
                        looped: false,
                        volume: 0.7,
                    },
                );
            }
            MissionSoundSource::Fallback(_) => {}
        }
    }

    /// Consume elapsed BIOS periods before accepting this frame's new events.
    pub fn advance(&mut self, dt: f64) {
        if let MissionSoundSource::Classic {
            clock,
            tones,
            playing,
        } = &mut self.source
        {
            if let Some(current) = clock.advance(dt) {
                output_speaker_tone(tones, playing, if self.muted { None } else { current });
            }
        }
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        match &mut self.source {
            MissionSoundSource::Classic {
                clock,
                tones,
                playing,
            } => {
                output_speaker_tone(
                    tones,
                    playing,
                    if muted { None } else { clock.speaker.current },
                );
            }
            MissionSoundSource::Fallback(sounds) if muted => {
                for sound in sounds {
                    macroquad::audio::stop_sound(sound);
                }
            }
            MissionSoundSource::Fallback(_) => {}
        }
    }

    pub fn stop(&mut self) {
        match &mut self.source {
            MissionSoundSource::Classic {
                clock,
                tones,
                playing,
            } => {
                output_speaker_tone(tones, playing, None);
                clock.reset();
            }
            MissionSoundSource::Fallback(sounds) => {
                for sound in sounds {
                    macroquad::audio::stop_sound(sound);
                }
            }
        }
    }
}

#[cfg(feature = "legacy-planar")]
pub fn synthesize(kind: CueKind) -> Vec<u8> {
    let duration = match kind {
        CueKind::Shot => 0.12,
        CueKind::Impact => 0.2,
        CueKind::Explosion => 0.65,
    };
    let count = (SAMPLE_RATE as f32 * duration) as u32;
    let mut bytes = Vec::with_capacity(44 + count as usize * 2);
    bytes.extend(b"RIFF");
    bytes.extend((36 + count * 2).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16u32.to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(SAMPLE_RATE.to_le_bytes());
    bytes.extend((SAMPLE_RATE * 2).to_le_bytes());
    bytes.extend(2u16.to_le_bytes());
    bytes.extend(16u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend((count * 2).to_le_bytes());
    let mut noise = 0x4e57_4152u32;
    let mut filtered = 0.0;
    let mut phase = 0.0f32;
    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let progress = i as f32 / (count - 1) as f32;
        noise ^= noise << 13;
        noise ^= noise >> 17;
        noise ^= noise << 5;
        let n = noise as f32 / u32::MAX as f32 * 2.0 - 1.0;
        filtered += (n - filtered) * 0.14;
        let hz = match kind {
            CueKind::Shot => 1100.0 * (1.0 - progress) + 180.0,
            CueKind::Impact => 150.0,
            CueKind::Explosion => 75.0 * (1.0 - progress) + 25.0,
        };
        phase += std::f32::consts::TAU * hz / SAMPLE_RATE as f32;
        let wave = match kind {
            CueKind::Shot => phase.sin() * 0.8 + n * 0.2,
            CueKind::Impact => n * 0.65 + phase.sin() * 0.25,
            CueKind::Explosion => filtered * 1.8 + phase.sin() * 0.35,
        };
        let envelope = (t / 0.004).min(1.0) * (1.0 - progress).powi(2);
        let sample = (wave * envelope * 0.65).clamp(-0.85, 0.85);
        bytes.extend(((sample * i16::MAX as f32) as i16).to_le_bytes());
    }
    bytes
}

#[cfg(feature = "gui")]
pub struct SoundBank {
    sounds: [macroquad::audio::Sound; 3],
}

#[cfg(feature = "gui")]
impl SoundBank {
    pub async fn load() -> Result<Self, macroquad::Error> {
        use macroquad::audio::load_sound_from_bytes;
        Ok(Self {
            sounds: [
                load_sound_from_bytes(&synthesize(CueKind::Shot)).await?,
                load_sound_from_bytes(&synthesize(CueKind::Impact)).await?,
                load_sound_from_bytes(&synthesize(CueKind::Explosion)).await?,
            ],
        })
    }
    pub fn play(&self, mix: [f32; 3], master: f32, muted: bool) {
        if muted {
            return;
        }
        for (sound, volume) in self.sounds.iter().zip(mix) {
            if volume > 0.001 {
                macroquad::audio::play_sound(
                    sound,
                    macroquad::audio::PlaySoundParams {
                        looped: false,
                        volume: volume * master.clamp(0.0, 1.0),
                    },
                );
            }
        }
    }
    pub fn stop(&self) {
        for sound in &self.sounds {
            macroquad::audio::stop_sound(sound);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spatial::{SpeakerCue, DISPLAY_STEP};

    fn tables() -> [Vec<u16>; 5] {
        [vec![100, 200], vec![300], vec![400], vec![500], vec![600]]
    }

    #[test]
    fn selection_replaces_future_ticks_without_cutting_the_current_tone() {
        let mut clock = PcSpeakerClock::new(tables());
        clock.speaker.select(SpeakerCue::Explosion, true, 32);
        assert_eq!(clock.advance(DISPLAY_STEP * 0.4), None);
        assert_eq!(clock.advance(DISPLAY_STEP * 0.7), Some(Some(100)));
        clock.speaker.select(SpeakerCue::Damage, true, 32);
        assert_eq!(clock.speaker.current, Some(100));
        assert_eq!(clock.advance(DISPLAY_STEP * 0.5), None);
        assert_eq!(clock.advance(DISPLAY_STEP * 0.5), Some(Some(300)));
        assert_eq!(clock.advance(DISPLAY_STEP * 10.0), Some(None));
    }

    #[test]
    fn disabled_or_zero_shield_selection_keeps_existing_sequence() {
        let mut speaker = PcSpeaker::new(tables());
        speaker.select(SpeakerCue::Explosion, true, 1);
        assert_eq!(speaker.interrupt(), Some(100));
        speaker.select(SpeakerCue::Damage, false, 1);
        speaker.select(SpeakerCue::Damage, true, 0);
        assert_eq!(speaker.interrupt(), Some(200));
        assert_eq!(speaker.interrupt(), None);
    }

    #[test]
    fn constant_tone_starts_immediately_and_has_both_square_wave_levels() {
        let bytes = synthesize_constant_speaker(1000);
        let mut reader = hound::WavReader::new(std::io::Cursor::new(bytes)).unwrap();
        assert_eq!(reader.spec().sample_rate, SAMPLE_RATE);
        let samples: Vec<i16> = reader.samples::<i16>().map(Result::unwrap).collect();
        assert_eq!(samples.len(), (SAMPLE_RATE / 4) as usize);
        assert_ne!(samples[0], 0);
        assert!(samples.contains(&6000) && samples.contains(&-6000));
    }
}
