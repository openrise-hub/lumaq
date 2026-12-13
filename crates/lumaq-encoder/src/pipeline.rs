use crate::detect::{detect_capabilities, resolve_codec_flag, HardwareEncoderCapabilities};
use crate::error::{EncoderError, EncoderResult};
use crossbeam_channel::Receiver;
use image::codecs::gif::{GifEncoder, Repeat};
use image::{Delay, Frame, RgbaImage};
use lumaq_audio::AudioChunk;
use lumaq_capture::RawVideoFrame;
use lumaq_core::config::{AppConfig, VideoFormat};
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tracing::{error, info, warn};

#[derive(Debug)]
pub struct EncoderSession {
    is_running: Arc<AtomicBool>,
    bytes_written: Arc<AtomicU64>,
    frames_written: Arc<AtomicU64>,
}

impl EncoderSession {
    #[must_use]
    pub fn new() -> Self {
        Self {
            is_running: Arc::new(AtomicBool::new(false)),
            bytes_written: Arc::new(AtomicU64::new(0)),
            frames_written: Arc::new(AtomicU64::new(0)),
        }
    }

    #[must_use]
    pub fn frames_written(&self) -> u64 {
        self.frames_written.load(Ordering::Relaxed)
    }

    #[must_use]
    pub fn bytes_written(&self) -> u64 {
        self.bytes_written.load(Ordering::Relaxed)
    }

    pub fn stop(&self) {
        self.is_running.store(false, Ordering::SeqCst);
    }

    pub fn start_encoding(
        &self,
        config: AppConfig,
        output_path: PathBuf,
        video_rx: Receiver<RawVideoFrame>,
        audio_rx: Receiver<AudioChunk>,
    ) -> EncoderResult<()> {
        let is_running = Arc::clone(&self.is_running);
        is_running.store(true, Ordering::SeqCst);

        let bytes_counter = Arc::clone(&self.bytes_written);
        let frames_counter = Arc::clone(&self.frames_written);
        let caps = detect_capabilities();

        let _handle = std::thread::Builder::new()
            .name("lumaq-encoder-worker".into())
            .spawn(move || {
                let ctx = EncoderContext {
                    config,
                    output_path,
                    video_rx,
                    _audio_rx: audio_rx,
                    is_running,
                    counters: EncoderCounters {
                        bytes: bytes_counter,
                        frames: frames_counter,
                    },
                    caps,
                };
                run_encoder_worker(&ctx);
            })
            .map_err(EncoderError::ThreadSpawn)?;

        Ok(())
    }
}

impl Default for EncoderSession {
    fn default() -> Self {
        Self::new()
    }
}

struct EncoderCounters {
    bytes: Arc<AtomicU64>,
    frames: Arc<AtomicU64>,
}

struct EncoderContext {
    config: AppConfig,
    output_path: PathBuf,
    video_rx: Receiver<RawVideoFrame>,
    _audio_rx: Receiver<AudioChunk>,
    is_running: Arc<AtomicBool>,
    counters: EncoderCounters,
    caps: HardwareEncoderCapabilities,
}

fn run_encoder_worker(ctx: &EncoderContext) {
    info!("Encoder worker started for {:?}", ctx.output_path);

    match ctx.config.output.format {
        VideoFormat::Gif => encode_gif(ctx),
        VideoFormat::Mp4 | VideoFormat::Mkv | VideoFormat::Webm => {
            if ctx.caps.ffmpeg_installed {
                encode_ffmpeg(ctx);
            } else {
                encode_raw_frames(ctx);
            }
        }
    }

    info!("Encoder worker finished for {:?}", ctx.output_path);
}

fn encode_gif(ctx: &EncoderContext) {
    let Ok(file) = File::create(&ctx.output_path) else {
        return;
    };

    let mut encoder = GifEncoder::new_with_speed(file, 10);
    let _ = encoder.set_repeat(Repeat::Infinite);
    let clamped_fps = u64::from(ctx.config.video.fps.clamp(1, 20));
    let frame_delay = Delay::from_saturating_duration(Duration::from_millis(1000 / clamped_fps));

    while ctx.is_running.load(Ordering::Relaxed) {
        if let Ok(vframe) = ctx.video_rx.recv_timeout(Duration::from_millis(100)) {
            if let Some(img) = RgbaImage::from_raw(vframe.width, vframe.height, vframe.data) {
                let frame = Frame::from_parts(img, 0, 0, frame_delay);
                if encoder.encode_frame(frame).is_ok() {
                    let _ = ctx.counters.frames.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
    }
}

fn encode_ffmpeg(ctx: &EncoderContext) {
    let codec = resolve_codec_flag(ctx.config.video.encoder, &ctx.caps);
    info!("Using encoder codec: {codec}");

    let Ok(first_frame) = ctx.video_rx.recv_timeout(Duration::from_secs(3)) else {
        return;
    };

    let mut cmd = Command::new("ffmpeg");
    let _ = cmd
        .arg("-y")
        .arg("-f")
        .arg("rawvideo")
        .arg("-pixel_format")
        .arg("rgba")
        .arg("-video_size")
        .arg(format!("{}x{}", first_frame.width, first_frame.height))
        .arg("-framerate")
        .arg(ctx.config.video.fps.to_string())
        .arg("-i")
        .arg("-")
        .arg("-c:v")
        .arg(codec)
        .arg("-pix_fmt")
        .arg("yuv420p")
        .arg("-movflags")
        .arg("+faststart+frag_keyframe+empty_moov")
        .arg(&ctx.output_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    match cmd.spawn() {
        Ok(mut child) => {
            if let Some(mut stdin) = child.stdin.take() {
                write_ffmpeg_frames(&mut stdin, &first_frame, ctx);
            }
            let _ = child.wait();
        }
        Err(err) => {
            error!("Failed to spawn ffmpeg: {err}");
        }
    }
}

fn write_ffmpeg_frames(stdin: &mut impl Write, first_frame: &RawVideoFrame, ctx: &EncoderContext) {
    if stdin.write_all(&first_frame.data).is_err() {
        return;
    }
    let first_len = u64::try_from(first_frame.data.len()).unwrap_or(u64::MAX);
    let _ = ctx.counters.bytes.fetch_add(first_len, Ordering::Relaxed);
    let _ = ctx.counters.frames.fetch_add(1, Ordering::Relaxed);

    while ctx.is_running.load(Ordering::Relaxed) {
        if let Ok(frame) = ctx.video_rx.recv_timeout(Duration::from_millis(50)) {
            if stdin.write_all(&frame.data).is_err() {
                break;
            }
            let frame_len = u64::try_from(frame.data.len()).unwrap_or(u64::MAX);
            let _ = ctx.counters.bytes.fetch_add(frame_len, Ordering::Relaxed);
            let _ = ctx.counters.frames.fetch_add(1, Ordering::Relaxed);
        }
    }
}

fn encode_raw_frames(ctx: &EncoderContext) {
    warn!("ffmpeg not installed on system. Writing raw frames to container directory.");
    let raw_dir = ctx.output_path.with_extension("frames");
    let _ = std::fs::create_dir_all(&raw_dir);

    let mut counter = 0u64;
    while ctx.is_running.load(Ordering::Relaxed) {
        if let Ok(vframe) = ctx.video_rx.recv_timeout(Duration::from_millis(50)) {
            if let Some(img) = RgbaImage::from_raw(vframe.width, vframe.height, vframe.data) {
                let path = raw_dir.join(format!("frame_{counter:06}.jpg"));
                let _ = img.save_with_format(path, image::ImageFormat::Jpeg);
                counter += 1;
                let _ = ctx.counters.frames.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}
