use crate::error::EncoderResult;
use lumaq_audio::AudioChunk;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

pub const TARGET_AUDIO_SAMPLE_RATE: u32 = 48_000;
pub const TARGET_AUDIO_CHANNELS: u16 = 2;

#[derive(Debug, Default)]
pub struct AudioTimelineMixer {
    stereo_samples: Vec<f32>,
    base_timestamp_ns: Option<u64>,
}

impl AudioTimelineMixer {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            stereo_samples: Vec::new(),
            base_timestamp_ns: None,
        }
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.stereo_samples.is_empty()
    }

    #[must_use]
    pub const fn sample_count(&self) -> usize {
        self.stereo_samples.len()
    }

    pub fn push_chunk(&mut self, chunk: &AudioChunk) {
        if chunk.samples.is_empty() || chunk.channels == 0 || chunk.sample_rate == 0 {
            return;
        }

        let base_ns = *self.base_timestamp_ns.get_or_insert(chunk.timestamp_ns);
        let rel_ns = chunk.timestamp_ns.saturating_sub(base_ns);
        let resampled = resample_to_stereo_48k(&chunk.samples, chunk.channels, chunk.sample_rate);
        let offset_frames =
            u128::from(rel_ns).saturating_mul(u128::from(TARGET_AUDIO_SAMPLE_RATE)) / 1_000_000_000;
        let start_index = usize::try_from(offset_frames.saturating_mul(2)).unwrap_or(usize::MAX);

        let Some(end_index) = start_index.checked_add(resampled.len()) else {
            return;
        };

        if self.stereo_samples.len() < end_index {
            self.stereo_samples.resize(end_index, 0.0);
        }

        if let Some(target_slice) = self.stereo_samples.get_mut(start_index..end_index) {
            for (dst, src) in target_slice.iter_mut().zip(resampled.iter()) {
                *dst = (*dst + *src).clamp(-1.0, 1.0);
            }
        }
    }

    pub fn write_wav(&self, path: &Path) -> EncoderResult<usize> {
        write_stereo_wav(path, &self.stereo_samples, TARGET_AUDIO_SAMPLE_RATE)?;
        Ok(self.stereo_samples.len() / usize::from(TARGET_AUDIO_CHANNELS))
    }
}

#[must_use]
pub fn resample_to_stereo_48k(samples: &[f32], channels: u16, sample_rate: u32) -> Vec<f32> {
    let ch = usize::from(channels.max(1));
    let src_frames = samples.len() / ch;
    if src_frames == 0 || sample_rate == 0 {
        return Vec::new();
    }

    let mut stereo = Vec::with_capacity(src_frames * 2);
    for frame in samples.chunks_exact(ch) {
        let left = frame.first().copied().unwrap_or(0.0);
        let right = if ch > 1 {
            frame.get(1).copied().unwrap_or(left)
        } else {
            left
        };
        stereo.push(left.clamp(-1.0, 1.0));
        stereo.push(right.clamp(-1.0, 1.0));
    }

    if sample_rate == TARGET_AUDIO_SAMPLE_RATE {
        return stereo;
    }

    let dst_frames_u128 = (u128::try_from(src_frames)
        .unwrap_or(0)
        .saturating_mul(u128::from(TARGET_AUDIO_SAMPLE_RATE)))
        / u128::from(sample_rate);
    let dst_frames = usize::try_from(dst_frames_u128).unwrap_or(0).max(1);
    let mut out = Vec::with_capacity(dst_frames * 2);
    let ratio = f64::from(sample_rate) / f64::from(TARGET_AUDIO_SAMPLE_RATE);

    for dst_idx in 0..dst_frames {
        let dst_u32 = u32::try_from(dst_idx).unwrap_or(u32::MAX);
        let src_pos = f64::from(dst_u32) * ratio;
        let idx0 = usize::try_from(f64_to_u64_floor(src_pos))
            .unwrap_or(0)
            .min(src_frames - 1);
        let idx1 = (idx0 + 1).min(src_frames - 1);
        let frac = f64_to_f32_unit(src_pos - src_pos.floor());

        let l0 = stereo.get(idx0 * 2).copied().unwrap_or(0.0);
        let r0 = stereo.get(idx0 * 2 + 1).copied().unwrap_or(0.0);
        let l1 = stereo.get(idx1 * 2).copied().unwrap_or(l0);
        let r1 = stereo.get(idx1 * 2 + 1).copied().unwrap_or(r0);

        out.push(f32::mul_add(l1 - l0, frac, l0).clamp(-1.0, 1.0));
        out.push(f32::mul_add(r1 - r0, frac, r0).clamp(-1.0, 1.0));
    }

    out
}

pub fn write_stereo_wav(
    path: &Path,
    stereo_samples: &[f32],
    sample_rate: u32,
) -> EncoderResult<()> {
    let file = File::create(path)?;
    let mut writer = BufWriter::new(file);

    let data_bytes = u32::try_from(stereo_samples.len().saturating_mul(2)).unwrap_or(u32::MAX);
    let riff_size = data_bytes.saturating_add(36);
    let byte_rate = sample_rate
        .saturating_mul(u32::from(TARGET_AUDIO_CHANNELS))
        .saturating_mul(2);
    let block_align = TARGET_AUDIO_CHANNELS.saturating_mul(2);

    writer.write_all(b"RIFF")?;
    writer.write_all(&riff_size.to_le_bytes())?;
    writer.write_all(b"WAVE")?;
    writer.write_all(b"fmt ")?;
    writer.write_all(&16u32.to_le_bytes())?;
    writer.write_all(&1u16.to_le_bytes())?;
    writer.write_all(&TARGET_AUDIO_CHANNELS.to_le_bytes())?;
    writer.write_all(&sample_rate.to_le_bytes())?;
    writer.write_all(&byte_rate.to_le_bytes())?;
    writer.write_all(&block_align.to_le_bytes())?;
    writer.write_all(&16u16.to_le_bytes())?;
    writer.write_all(b"data")?;
    writer.write_all(&data_bytes.to_le_bytes())?;

    for &sample in stereo_samples {
        let clamped = sample.clamp(-1.0, 1.0);
        let scaled = (f64::from(clamped) * 32_767.0).round();
        let pcm = f64_to_i16_clamped(scaled);
        writer.write_all(&pcm.to_le_bytes())?;
    }

    writer.flush()?;
    Ok(())
}

fn f64_to_u64_floor(value: f64) -> u64 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let out = value.floor() as u64;
    out
}

const fn f64_to_f32_unit(value: f64) -> f32 {
    let clamped = value.clamp(0.0, 1.0);
    #[allow(clippy::cast_possible_truncation)]
    let out = clamped as f32;
    out
}

fn f64_to_i16_clamped(value: f64) -> i16 {
    let clamped = value.clamp(f64::from(i16::MIN), f64::from(i16::MAX));
    #[allow(clippy::cast_possible_truncation)]
    let out = clamped as i16;
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::{resample_to_stereo_48k, AudioTimelineMixer, TARGET_AUDIO_SAMPLE_RATE};
    use lumaq_audio::{AudioChunk, AudioSourceKind};

    #[test]
    fn resamples_mono_44k_to_stereo_48k() {
        let mono = vec![0.5f32; 441];
        let stereo = resample_to_stereo_48k(&mono, 1, 44_100);
        assert_eq!(stereo.len(), 480 * 2);
        assert!((stereo.first().copied().unwrap() - 0.5).abs() < 1e-4);
    }

    #[test]
    fn mixes_mic_and_system_chunks_and_writes_valid_wav() {
        let mut mixer = AudioTimelineMixer::new();
        mixer.push_chunk(&AudioChunk {
            source: AudioSourceKind::Microphone,
            channels: 2,
            sample_rate: TARGET_AUDIO_SAMPLE_RATE,
            samples: vec![0.4; 960],
            timestamp_ns: 0,
        });
        mixer.push_chunk(&AudioChunk {
            source: AudioSourceKind::SystemLoopback,
            channels: 2,
            sample_rate: TARGET_AUDIO_SAMPLE_RATE,
            samples: vec![0.8; 960],
            timestamp_ns: 0,
        });

        assert_eq!(mixer.sample_count(), 960);
        let path = std::env::temp_dir().join("lumaq_test_mixer.wav");
        let frames = mixer.write_wav(&path).unwrap();
        assert_eq!(frames, 480);

        let bytes = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(bytes.get(0..4), Some(b"RIFF".as_slice()));
        assert_eq!(bytes.get(8..12), Some(b"WAVE".as_slice()));
        assert_eq!(bytes.len(), 44 + 960 * 2);
    }
}
