//! Real-time square-wave output driven by the reconstructed PC-speaker clock.
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, SizedSample,
};
use netwars_client::{audio::PcSpeakerClock, classic_models::local_models, spatial::SpeakerCue};
use std::sync::{
    atomic::{AtomicU32, Ordering},
    Arc,
};

pub struct Audio {
    _stream: cpal::Stream,
    tone: Arc<AtomicU32>,
    volume: Arc<AtomicU32>,
    clock: PcSpeakerClock,
}

fn output_stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    tone: Arc<AtomicU32>,
    volume_level: Arc<AtomicU32>,
) -> Result<cpal::Stream, cpal::BuildStreamError>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = usize::from(config.channels);
    let sample_rate = config.sample_rate.0 as f64;
    let mut phase = 0.0f64;
    let mut volume = 0.0f32;
    device.build_output_stream(
        config,
        move |output: &mut [T], _| {
            let encoded = tone.load(Ordering::Relaxed);
            let frequency = if encoded == 0 {
                0.0
            } else {
                let divisor = encoded - 1;
                1_193_180.0 / f64::from(if divisor == 0 { 65536 } else { divisor })
            };
            let master_gain = (volume_level.load(Ordering::Relaxed).min(100) as f32) / 100.0f32;
            let target_vol = if frequency == 0.0 {
                0.0f32
            } else {
                master_gain
            };
            for frame in output.chunks_mut(channels) {
                if frequency > 0.0 {
                    phase = (phase + frequency / sample_rate).fract();
                }
                volume += (target_vol - volume) * 0.05f32;
                let wave = if phase < 0.5 { 0.12f32 } else { -0.12f32 };
                let sample = wave * volume;
                for channel in frame {
                    *channel = T::from_sample(sample);
                }
            }
        },
        |error| eprintln!("Modern audio stream: {error}"),
        None,
    )
}

impl Audio {
    pub fn new() -> Result<Self, String> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("no audio output device")?;
        let supported = device
            .default_output_config()
            .map_err(|error| error.to_string())?;
        let config: cpal::StreamConfig = supported.clone().into();
        let tone = Arc::new(AtomicU32::new(0));
        let volume = Arc::new(AtomicU32::new(100));
        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => {
                output_stream::<f32>(&device, &config, tone.clone(), volume.clone())
            }
            cpal::SampleFormat::I16 => {
                output_stream::<i16>(&device, &config, tone.clone(), volume.clone())
            }
            cpal::SampleFormat::U16 => {
                output_stream::<u16>(&device, &config, tone.clone(), volume.clone())
            }
            format => return Err(format!("unsupported output sample format {format:?}")),
        }
        .map_err(|error| error.to_string())?;
        stream.play().map_err(|error| error.to_string())?;
        // Original tables stay local; generic frequencies keep the client audible without them.
        let tables = local_models()
            .map(|models| models.speaker_tables().clone())
            .unwrap_or_else(|| {
                [
                    vec![1500, 1800, 2200, 3000],
                    vec![700, 900],
                    vec![1600, 1100],
                    vec![1400, 1000, 1400],
                    vec![900, 1200],
                ]
            });
        Ok(Self {
            _stream: stream,
            tone,
            volume,
            clock: PcSpeakerClock::new(tables),
        })
    }

    #[allow(dead_code)]
    pub fn volume(&self) -> u32 {
        self.volume.load(Ordering::Relaxed)
    }

    #[allow(dead_code)]
    pub fn set_volume(&self, pct: u32) {
        self.volume.store(pct.min(100), Ordering::Relaxed);
    }

    pub fn advance(
        &mut self,
        dt: f64,
        paused: bool,
        muted: bool,
        volume: u32,
        cue: Option<SpeakerCue>,
        shields: i16,
    ) {
        self.volume.store(volume.min(100), Ordering::Relaxed);
        self.tone.store(
            clock_step(&mut self.clock, dt, paused, muted, cue, shields),
            Ordering::Relaxed,
        );
    }

    pub fn stop(&mut self) {
        self.clock.reset();
        self.tone.store(0, Ordering::Relaxed);
    }
}

fn clock_step(
    clock: &mut PcSpeakerClock,
    dt: f64,
    paused: bool,
    muted: bool,
    cue: Option<SpeakerCue>,
    shields: i16,
) -> u32 {
    if paused {
        clock.reset();
        return 0;
    }
    clock.advance(dt);
    let current = if muted {
        0
    } else {
        clock
            .speaker
            .current
            .map_or(0, |divisor| u32::from(divisor) + 1)
    };
    if let Some(cue) = cue {
        clock.speaker.select(cue, true, shields);
    }
    current
}

#[cfg(test)]
mod tests {
    use super::*;
    use netwars_client::spatial::DISPLAY_STEP;

    #[test]
    fn muted_clock_advances_and_pause_clears_the_current_tone() {
        let mut clock = PcSpeakerClock::new(std::array::from_fn(|_| vec![1000, 2000]));
        assert_eq!(
            clock_step(&mut clock, 0.0, false, true, Some(SpeakerCue::Shot), 32),
            0
        );
        assert_eq!(
            clock_step(&mut clock, DISPLAY_STEP, false, true, None, 32),
            0
        );
        assert_eq!(clock_step(&mut clock, 0.0, false, false, None, 32), 1001);
        assert_eq!(
            clock_step(&mut clock, DISPLAY_STEP, false, false, None, 32),
            2001
        );
        assert_eq!(clock_step(&mut clock, 0.0, true, false, None, 32), 0);
        assert_eq!(
            clock_step(&mut clock, DISPLAY_STEP, false, false, None, 32),
            0
        );
    }

    #[test]
    fn volume_clamping_and_storage_behavior() {
        let volume = Arc::new(AtomicU32::new(100));
        assert_eq!(volume.load(Ordering::Relaxed), 100);
        volume.store(50, Ordering::Relaxed);
        assert_eq!(volume.load(Ordering::Relaxed), 50);
        let requested: u32 = 150;
        volume.store(requested.min(100), Ordering::Relaxed);
        assert_eq!(volume.load(Ordering::Relaxed), 100);
    }
}
