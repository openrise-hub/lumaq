use crate::error::EncoderResult;
use lumaq_audio::AudioChunk;
use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

pub const TARGET_AUDIO_SAMPLE_RATE: u32 = 48_000;
pub const TARGET_AUDIO_CHANNELS: u16 = 2;
const MIX_WINDOW_FRAMES: usize = 48_000;
const SILENCE_FLUSH_CHUNK_FRAMES: usize = 4_096;

#[derive(Debug)]
pub struct StreamingWavMixer {
    writer: BufWriter<File>,
    window: Vec<f32>,
    flushed_frames: u64,
    base_timestamp_ns: Option<u64>,
    has_samples: bool,
}

impl StreamingWavMixer {
    pub fn create(path: &Path) -> EncoderResult<Self> {
        let file = File::create(path)?;
        let mut writer = BufWriter::new(file);
        write_wav_header(&mut writer, TARGET_AUDIO_SAMPLE_RATE, 0)?;

        Ok(Self {
            writer,
            window: Vec::with_capacity(MIX_WINDOW_FRAMES * 2),
            flushed_frames: 0,
            base_timestamp_ns: None,
            has_samples: false,
        })
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        !self.has_samples
    }

    #[must_use]
    pub fn buffered_frames(&self) -> usize {
        self.window.len() / usize::from(TARGET_AUDIO_CHANNELS)
    }

    #[must_use]
    pub fn total_frames(&self) -> u64 {
        let buffered = u64::try_from(self.buffered_frames()).unwrap_or(0);
        self.flushed_frames.saturating_add(buffered)
    }

    pub fn push_chunk(&mut self, chunk: &AudioChunk) -> EncoderResult<()> {
        if chunk.samples.is_empty() || chunk.channels == 0 || chunk.sample_rate == 0 {
            return Ok(());
        }

        let base_ns = *self.base_timestamp_ns.get_or_insert(chunk.timestamp_ns);
        let rel_ns = chunk.timestamp_ns.saturating_sub(base_ns);
        let resampled = resample_to_stereo_48k(&chunk.samples, chunk.channels, chunk.sample_rate);
        let chunk_frames = resampled.len() / usize::from(TARGET_AUDIO_CHANNELS);
        if chunk_frames == 0 {
            return Ok(());
        }

        let offset_frames_u128 =
            u128::from(rel_ns).saturating_mul(u128::from(TARGET_AUDIO_SAMPLE_RATE)) / 1_000_000_000;
        let raw_start_frame = u64::try_from(offset_frames_u128).unwrap_or(u64::MAX);

        let (start_frame, sample_slice) = if raw_start_frame < self.flushed_frames {
            let skipped_frames =
                usize::try_from(self.flushed_frames - raw_start_frame).unwrap_or(chunk_frames);
            if skipped_frames >= chunk_frames {
                return Ok(());
            }
            let start_sample = skipped_frames.saturating_mul(2);
            (
                self.flushed_frames,
                resampled.get(start_sample..).unwrap_or(&[]),
            )
        } else {
            (raw_start_frame, resampled.as_slice())
        };

        let remaining_frames = sample_slice.len() / 2;
        if remaining_frames == 0 {
            return Ok(());
        }

        let end_frame = start_frame.saturating_add(u64::try_from(remaining_frames).unwrap_or(0));
        let window_limit = self
            .flushed_frames
            .saturating_add(u64::try_from(MIX_WINDOW_FRAMES).unwrap_or(0));

        if end_frame > window_limit {
            let frames_to_advance = end_frame.saturating_sub(window_limit);
            self.advance_flushed_frames(frames_to_advance)?;
        }

        let rel_start = usize::try_from(start_frame.saturating_sub(self.flushed_frames))
            .unwrap_or(0)
            .saturating_mul(2);
        let Some(rel_end) = rel_start.checked_add(sample_slice.len()) else {
            return Ok(());
        };

        if self.window.len() < rel_end {
            self.window.resize(rel_end, 0.0);
        }

        if let Some(target_slice) = self.window.get_mut(rel_start..rel_end) {
            for (dst, src) in target_slice.iter_mut().zip(sample_slice.iter()) {
                *dst = (*dst + *src).clamp(-1.0, 1.0);
            }
        }

        self.has_samples = true;
        Ok(())
    }

    pub fn finalize(mut self) -> EncoderResult<u64> {
        let remaining_frames = self.buffered_frames();
        if remaining_frames > 0 {
            self.flush_window_prefix(remaining_frames)?;
        }

        self.writer.flush()?;
        let mut file = self
            .writer
            .into_inner()
            .map_err(|err| std::io::Error::other(err.to_string()))?;

        let total_bytes = self
            .flushed_frames
            .saturating_mul(u64::from(TARGET_AUDIO_CHANNELS))
            .saturating_mul(2);
        let data_bytes = u32::try_from(total_bytes).unwrap_or(u32::MAX);
        let riff_size = data_bytes.saturating_add(36);

        let _ = file.seek(SeekFrom::Start(4))?;
        file.write_all(&riff_size.to_le_bytes())?;
        let _ = file.seek(SeekFrom::Start(40))?;
        file.write_all(&data_bytes.to_le_bytes())?;
        file.flush()?;

        Ok(self.flushed_frames)
    }

    fn advance_flushed_frames(&mut self, frames: u64) -> EncoderResult<()> {
        let buffered = self.buffered_frames();
        let from_window = usize::try_from(frames).unwrap_or(usize::MAX).min(buffered);
        if from_window > 0 {
            self.flush_window_prefix(from_window)?;
        }

        let silence_frames = frames.saturating_sub(u64::try_from(from_window).unwrap_or(0));
        if silence_frames > 0 {
            self.write_silence_frames(silence_frames)?;
        }
        Ok(())
    }

    fn flush_window_prefix(&mut self, frames: usize) -> EncoderResult<()> {
        let sample_count = frames.saturating_mul(2).min(self.window.len());
        if let Some(slice) = self.window.get(..sample_count) {
            write_pcm_i16_samples(&mut self.writer, slice)?;
        }
        let _ = self.window.drain(..sample_count);
        let flushed = u64::try_from(sample_count / 2).unwrap_or(0);
        self.flushed_frames = self.flushed_frames.saturating_add(flushed);
        Ok(())
    }

    fn write_silence_frames(&mut self, mut frames: u64) -> EncoderResult<()> {
        let zeros = [0u8; SILENCE_FLUSH_CHUNK_FRAMES * 4];
        while frames > 0 {
            let chunk = usize::try_from(frames)
                .unwrap_or(SILENCE_FLUSH_CHUNK_FRAMES)
                .min(SILENCE_FLUSH_CHUNK_FRAMES);
            let byte_len = chunk.saturating_mul(4);
            if let Some(slice) = zeros.get(..byte_len) {
                self.writer.write_all(slice)?;
            }
            let chunk_u64 = u64::try_from(chunk).unwrap_or(0);
            self.flushed_frames = self.flushed_frames.saturating_add(chunk_u64);
            frames = frames.saturating_sub(chunk_u64);
        }
        Ok(())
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

fn write_wav_header(
    writer: &mut impl Write,
    sample_rate: u32,
    data_bytes: u32,
) -> EncoderResult<()> {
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
    Ok(())
}

fn write_pcm_i16_samples(writer: &mut impl Write, stereo_samples: &[f32]) -> EncoderResult<()> {
    for &sample in stereo_samples {
        let clamped = sample.clamp(-1.0, 1.0);
        let scaled = (f64::from(clamped) * 32_767.0).round();
        let pcm = f64_to_i16_clamped(scaled);
        writer.write_all(&pcm.to_le_bytes())?;
    }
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
    use super::{
        resample_to_stereo_48k, StreamingWavMixer, MIX_WINDOW_FRAMES, TARGET_AUDIO_SAMPLE_RATE,
    };
    use lumaq_audio::{AudioChunk, AudioSourceKind};

    #[test]
    fn resamples_mono_44k_to_stereo_48k() {
        let mono = vec![0.5f32; 441];
        let stereo = resample_to_stereo_48k(&mono, 1, 44_100);
        assert_eq!(stereo.len(), 480 * 2);
        assert!((stereo.first().copied().unwrap() - 0.5).abs() < 1e-4);
    }

    #[test]
    fn streams_mixed_audio_to_disk_with_bounded_memory() {
        let path = std::env::temp_dir().join("lumaq_test_streaming_mixer.wav");
        let _ = std::fs::remove_file(&path);
        let mut mixer = StreamingWavMixer::create(&path).unwrap();

        for sec in 0u64..4 {
            let ts = sec * 1_000_000_000;
            mixer
                .push_chunk(&AudioChunk {
                    source: AudioSourceKind::Microphone,
                    channels: 2,
                    sample_rate: TARGET_AUDIO_SAMPLE_RATE,
                    samples: vec![0.4; 960],
                    timestamp_ns: ts,
                })
                .unwrap();
            mixer
                .push_chunk(&AudioChunk {
                    source: AudioSourceKind::SystemLoopback,
                    channels: 2,
                    sample_rate: TARGET_AUDIO_SAMPLE_RATE,
                    samples: vec![0.5; 960],
                    timestamp_ns: ts,
                })
                .unwrap();
            assert!(mixer.buffered_frames() <= MIX_WINDOW_FRAMES + 480);
        }

        let frames = mixer.finalize().unwrap();
        assert_eq!(frames, 3 * u64::from(TARGET_AUDIO_SAMPLE_RATE) + 480);

        let bytes = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(bytes.get(0..4), Some(b"RIFF".as_slice()));
        assert_eq!(bytes.get(8..12), Some(b"WAVE".as_slice()));
        let expected_len = 44 + usize::try_from(frames).unwrap() * 4;
        assert_eq!(bytes.len(), expected_len);
    }
}
