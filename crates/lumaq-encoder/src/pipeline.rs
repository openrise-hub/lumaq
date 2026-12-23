use crate::audio_wav::StreamingWavMixer;
use crate::detect::{detect_capabilities, resolve_video_codec, HardwareEncoderCapabilities};
use crate::error::{EncoderError, EncoderResult};
use crossbeam_channel::Receiver;
use image::codecs::gif::{GifEncoder, Repeat};
use image::imageops::FilterType;
use image::{Delay, Frame, RgbaImage};
use lumaq_audio::AudioChunk;
use lumaq_capture::RawVideoFrame;
use lumaq_core::config::{AppConfig, QualityPreset, VideoFormat};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tracing::{info, warn};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EncodingSummary {
    pub output_path: PathBuf,
    pub frames_written: u64,
    pub bytes_written: u64,
    pub has_audio: bool,
}

#[derive(Debug)]
pub struct EncoderStartRequest {
    pub config: AppConfig,
    pub output_path: PathBuf,
    pub video_rx: Receiver<RawVideoFrame>,
    pub audio_rx: Receiver<AudioChunk>,
    pub caps: HardwareEncoderCapabilities,
}

#[derive(Debug)]
pub struct EncoderSession {
    is_running: Arc<AtomicBool>,
    is_paused: Arc<AtomicBool>,
    bytes_written: Arc<AtomicU64>,
    frames_written: Arc<AtomicU64>,
    worker: Mutex<Option<JoinHandle<EncoderResult<EncodingSummary>>>>,
}

impl EncoderSession {
    #[must_use]
    pub fn new() -> Self {
        Self {
            is_running: Arc::new(AtomicBool::new(false)),
            is_paused: Arc::new(AtomicBool::new(false)),
            bytes_written: Arc::new(AtomicU64::new(0)),
            frames_written: Arc::new(AtomicU64::new(0)),
            worker: Mutex::new(None),
        }
    }

    #[must_use]
    pub fn is_active(&self) -> bool {
        self.is_running.load(Ordering::SeqCst)
    }

    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.is_paused.load(Ordering::SeqCst)
    }

    #[must_use]
    pub fn frames_written(&self) -> u64 {
        self.frames_written.load(Ordering::Relaxed)
    }

    #[must_use]
    pub fn bytes_written(&self) -> u64 {
        self.bytes_written.load(Ordering::Relaxed)
    }

    pub fn pause(&self) {
        self.is_paused.store(true, Ordering::SeqCst);
    }

    pub fn resume(&self) {
        self.is_paused.store(false, Ordering::SeqCst);
    }

    pub fn stop(&self) {
        self.is_running.store(false, Ordering::SeqCst);
        self.is_paused.store(false, Ordering::SeqCst);
    }

    pub fn finish(&self) -> EncoderResult<EncodingSummary> {
        self.stop();
        let handle = self.worker.lock().take();
        let Some(worker) = handle else {
            return Err(EncoderError::EncodingFailed(
                "encoder session is not running".to_string(),
            ));
        };
        worker.join().map_err(|_| EncoderError::WorkerPanicked)?
    }

    pub fn start_encoding(
        &self,
        config: AppConfig,
        output_path: PathBuf,
        video_rx: Receiver<RawVideoFrame>,
        audio_rx: Receiver<AudioChunk>,
    ) -> EncoderResult<()> {
        let caps = detect_capabilities();
        self.start_encoding_with_caps(EncoderStartRequest {
            config,
            output_path,
            video_rx,
            audio_rx,
            caps,
        })
    }

    pub fn start_encoding_with_caps(&self, request: EncoderStartRequest) -> EncoderResult<()> {
        if request.config.output.format != VideoFormat::Gif && !request.caps.ffmpeg_installed {
            return Err(EncoderError::FfmpegMissing);
        }

        if self
            .is_running
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(EncoderError::AlreadyRunning);
        }

        self.is_paused.store(false, Ordering::SeqCst);
        self.bytes_written.store(0, Ordering::Relaxed);
        self.frames_written.store(0, Ordering::Relaxed);

        let ctx = EncoderContext {
            config: request.config,
            output_path: request.output_path,
            video_rx: request.video_rx,
            audio_rx: request.audio_rx,
            is_running: Arc::clone(&self.is_running),
            is_paused: Arc::clone(&self.is_paused),
            counters: EncoderCounters {
                bytes: Arc::clone(&self.bytes_written),
                frames: Arc::clone(&self.frames_written),
            },
            caps: request.caps,
        };

        let spawn_result = std::thread::Builder::new()
            .name("lumaq-encoder-worker".into())
            .spawn(move || {
                let result = run_encoder_worker(&ctx);
                ctx.is_running.store(false, Ordering::SeqCst);
                result
            });

        match spawn_result {
            Ok(handle) => {
                *self.worker.lock() = Some(handle);
                Ok(())
            }
            Err(err) => {
                self.is_running.store(false, Ordering::SeqCst);
                Err(EncoderError::ThreadSpawn(err))
            }
        }
    }
}

impl Default for EncoderSession {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for EncoderSession {
    fn drop(&mut self) {
        self.stop();
        let handle = self.worker.lock().take();
        if let Some(worker) = handle {
            let _ = worker.join();
        }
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
    audio_rx: Receiver<AudioChunk>,
    is_running: Arc<AtomicBool>,
    is_paused: Arc<AtomicBool>,
    counters: EncoderCounters,
    caps: HardwareEncoderCapabilities,
}

#[derive(Debug, Clone, Copy)]
pub struct VideoStreamSpec {
    pub raw_width: u32,
    pub raw_height: u32,
    pub target_width: u32,
    pub target_height: u32,
    pub fps: u32,
}

#[must_use]
pub fn compute_target_dimensions(raw_w: u32, raw_h: u32, scale_factor: f32) -> (u32, u32) {
    let clamped_scale = if scale_factor.is_finite() {
        f64::from(scale_factor.clamp(0.25, 2.0))
    } else {
        1.0
    };
    let scaled_w = round_even_min_two(f64::from(raw_w.max(2)) * clamped_scale);
    let scaled_h = round_even_min_two(f64::from(raw_h.max(2)) * clamped_scale);
    (scaled_w, scaled_h)
}

fn round_even_min_two(value: f64) -> u32 {
    let rounded = value.round().clamp(2.0, f64::from(u32::MAX - 1));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let integer = rounded as u32;
    let even = (integer + 1) & !1;
    even.max(2)
}

#[must_use]
pub fn normalize_frame_rgba(frame: &RawVideoFrame, target_w: u32, target_h: u32) -> Vec<u8> {
    let expected_len = usize::try_from(target_w)
        .unwrap_or(0)
        .saturating_mul(usize::try_from(target_h).unwrap_or(0))
        .saturating_mul(4);

    if frame.width == target_w && frame.height == target_h && frame.data.len() == expected_len {
        return frame.data.clone();
    }

    let Some(source) = RgbaImage::from_raw(frame.width, frame.height, frame.data.clone()) else {
        return vec![0u8; expected_len];
    };

    image::imageops::resize(&source, target_w, target_h, FilterType::Triangle).into_raw()
}

#[must_use]
pub fn build_video_ffmpeg_args(
    spec: VideoStreamSpec,
    format: VideoFormat,
    quality: QualityPreset,
    codec: &str,
    output_path: &Path,
) -> Vec<OsString> {
    let mut args = vec![
        OsString::from("-y"),
        OsString::from("-hide_banner"),
        OsString::from("-loglevel"),
        OsString::from("error"),
        OsString::from("-f"),
        OsString::from("rawvideo"),
        OsString::from("-pixel_format"),
        OsString::from("rgba"),
        OsString::from("-video_size"),
        OsString::from(format!("{}x{}", spec.raw_width, spec.raw_height)),
        OsString::from("-framerate"),
        OsString::from(spec.fps.clamp(1, 240).to_string()),
        OsString::from("-i"),
        OsString::from("-"),
    ];

    if spec.target_width != spec.raw_width || spec.target_height != spec.raw_height {
        args.push(OsString::from("-vf"));
        args.push(OsString::from(format!(
            "scale={}:{}:flags=lanczos",
            spec.target_width, spec.target_height
        )));
    }

    args.push(OsString::from("-c:v"));
    args.push(OsString::from(codec));
    append_codec_quality_args(&mut args, format, quality, codec);
    args.push(OsString::from("-pix_fmt"));
    args.push(OsString::from("yuv420p"));

    if format == VideoFormat::Mp4 {
        args.push(OsString::from("-movflags"));
        args.push(OsString::from("+faststart"));
    }

    args.push(output_path.as_os_str().to_os_string());
    args
}

fn append_codec_quality_args(
    args: &mut Vec<OsString>,
    format: VideoFormat,
    quality: QualityPreset,
    codec: &str,
) {
    match format {
        VideoFormat::Webm => {
            let crf = match quality {
                QualityPreset::Ultra => "24",
                QualityPreset::High => "30",
                QualityPreset::Medium => "36",
                QualityPreset::Low => "42",
            };
            args.extend([
                OsString::from("-b:v"),
                OsString::from("0"),
                OsString::from("-crf"),
                OsString::from(crf),
                OsString::from("-deadline"),
                OsString::from("realtime"),
                OsString::from("-cpu-used"),
                OsString::from("4"),
            ]);
        }
        VideoFormat::Mp4 | VideoFormat::Mkv => append_h264_quality_args(args, quality, codec),
        VideoFormat::Gif => {}
    }
}

fn append_h264_quality_args(args: &mut Vec<OsString>, quality: QualityPreset, codec: &str) {
    let q_val = match quality {
        QualityPreset::Ultra => "16",
        QualityPreset::High => "20",
        QualityPreset::Medium => "24",
        QualityPreset::Low => "28",
    };

    match codec {
        "h264_nvenc" => args.extend([
            OsString::from("-preset"),
            OsString::from("p4"),
            OsString::from("-cq"),
            OsString::from(q_val),
        ]),
        "h264_qsv" | "h264_amf" | "h264_vaapi" => {
            args.extend([OsString::from("-qp"), OsString::from(q_val)]);
        }
        "h264_videotoolbox" => {
            let bitrate = match quality {
                QualityPreset::Ultra => "16M",
                QualityPreset::High => "10M",
                QualityPreset::Medium => "6M",
                QualityPreset::Low => "3M",
            };
            args.extend([OsString::from("-b:v"), OsString::from(bitrate)]);
        }
        _ => args.extend([
            OsString::from("-preset"),
            OsString::from("veryfast"),
            OsString::from("-crf"),
            OsString::from(q_val),
        ]),
    }
}

#[must_use]
pub fn build_mux_ffmpeg_args(
    video_path: &Path,
    audio_wav_path: &Path,
    output_path: &Path,
    format: VideoFormat,
) -> Vec<OsString> {
    let mut args = vec![
        OsString::from("-y"),
        OsString::from("-hide_banner"),
        OsString::from("-loglevel"),
        OsString::from("error"),
        OsString::from("-i"),
        video_path.as_os_str().to_os_string(),
        OsString::from("-i"),
        audio_wav_path.as_os_str().to_os_string(),
        OsString::from("-map"),
        OsString::from("0:v:0"),
        OsString::from("-map"),
        OsString::from("1:a:0"),
        OsString::from("-c:v"),
        OsString::from("copy"),
    ];

    match format {
        VideoFormat::Webm => args.extend([
            OsString::from("-c:a"),
            OsString::from("libopus"),
            OsString::from("-b:a"),
            OsString::from("128k"),
        ]),
        VideoFormat::Mp4 | VideoFormat::Mkv | VideoFormat::Gif => args.extend([
            OsString::from("-c:a"),
            OsString::from("aac"),
            OsString::from("-b:a"),
            OsString::from("192k"),
        ]),
    }

    args.push(OsString::from("-shortest"));
    if format == VideoFormat::Mp4 {
        args.push(OsString::from("-movflags"));
        args.push(OsString::from("+faststart"));
    }
    args.push(output_path.as_os_str().to_os_string());
    args
}

pub fn trim_recording(
    input_path: &Path,
    output_path: &Path,
    start_seconds: f64,
    end_seconds: f64,
) -> EncoderResult<u64> {
    if !start_seconds.is_finite()
        || !end_seconds.is_finite()
        || start_seconds < 0.0
        || end_seconds <= start_seconds
    {
        return Err(EncoderError::InvalidTrimRange {
            start: start_seconds,
            end: end_seconds,
        });
    }

    let ffmpeg_bin = which::which("ffmpeg").map_err(|_| EncoderError::FfmpegMissing)?;
    let duration = end_seconds - start_seconds;
    let output = Command::new(ffmpeg_bin)
        .arg("-y")
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-ss")
        .arg(format!("{start_seconds:.3}"))
        .arg("-i")
        .arg(input_path)
        .arg("-t")
        .arg(format!("{duration:.3}"))
        .arg("-c")
        .arg("copy")
        .arg(output_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .output()
        .map_err(EncoderError::FfmpegSpawn)?;

    if !output.status.success() {
        return Err(EncoderError::FfmpegFailed {
            code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }

    Ok(std::fs::metadata(output_path)?.len())
}

fn log_encoder_info(msg: &str) {
    info!("{msg}");
}

fn run_encoder_worker(ctx: &EncoderContext) -> EncoderResult<EncodingSummary> {
    log_encoder_info(&format!(
        "Encoder worker started for {}",
        ctx.output_path.display()
    ));

    let summary = match ctx.config.output.format {
        VideoFormat::Gif => encode_gif(ctx)?,
        VideoFormat::Mp4 | VideoFormat::Mkv | VideoFormat::Webm => encode_ffmpeg(ctx)?,
    };

    ctx.counters
        .bytes
        .store(summary.bytes_written, Ordering::Relaxed);
    log_encoder_info(&format!(
        "Encoder worker finished for {}",
        ctx.output_path.display()
    ));
    Ok(summary)
}

fn encode_gif(ctx: &EncoderContext) -> EncoderResult<EncodingSummary> {
    let file = File::create(&ctx.output_path)?;
    let mut encoder = GifEncoder::new_with_speed(file, 10);
    let _ = encoder.set_repeat(Repeat::Infinite);
    let clamped_fps = u64::from(ctx.config.video.fps.clamp(1, 20));
    let frame_delay = Delay::from_saturating_duration(Duration::from_millis(1000 / clamped_fps));
    let mut canvas_dims: Option<(u32, u32)> = None;

    loop {
        match ctx.video_rx.recv_timeout(Duration::from_millis(50)) {
            Ok(vframe) => {
                if ctx.is_paused.load(Ordering::Relaxed) {
                    continue;
                }
                let (tw, th) = *canvas_dims.get_or_insert_with(|| {
                    compute_target_dimensions(
                        vframe.width,
                        vframe.height,
                        ctx.config.video.scale_factor,
                    )
                });
                let rgba = normalize_frame_rgba(&vframe, tw, th);
                if let Some(img) = RgbaImage::from_raw(tw, th, rgba) {
                    let frame = Frame::from_parts(img, 0, 0, frame_delay);
                    encoder
                        .encode_frame(frame)
                        .map_err(|err| EncoderError::EncodingFailed(err.to_string()))?;
                    let _ = ctx.counters.frames.fetch_add(1, Ordering::Relaxed);
                    refresh_disk_bytes(&ctx.output_path, &ctx.counters.bytes);
                }
            }
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {
                if !ctx.is_running.load(Ordering::Relaxed) {
                    break;
                }
            }
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
        }
    }

    drop(encoder);
    let final_bytes = std::fs::metadata(&ctx.output_path)?.len();
    Ok(EncodingSummary {
        output_path: ctx.output_path.clone(),
        frames_written: ctx.counters.frames.load(Ordering::Relaxed),
        bytes_written: final_bytes,
        has_audio: false,
    })
}

fn encode_ffmpeg(ctx: &EncoderContext) -> EncoderResult<EncodingSummary> {
    let ffmpeg_bin = ctx
        .caps
        .ffmpeg_path
        .as_deref()
        .map(PathBuf::from)
        .ok_or(EncoderError::FfmpegMissing)?;

    let temp_video = make_sidecar_path(
        &ctx.output_path,
        "video",
        ctx.config.output.format.extension(),
    );
    let temp_audio = make_sidecar_path(&ctx.output_path, "audio", "wav");

    let audio_stop = Arc::new(AtomicBool::new(false));
    let audio_handle = spawn_audio_collector(
        ctx.audio_rx.clone(),
        temp_audio.clone(),
        Arc::clone(&audio_stop),
        Arc::clone(&ctx.is_paused),
    )?;

    let first_frame = wait_for_first_frame(ctx);
    let Some(first_frame) = first_frame else {
        audio_stop.store(true, Ordering::SeqCst);
        let _ = audio_handle.join();
        let _ = std::fs::remove_file(&temp_audio);
        return Err(EncoderError::EncodingFailed(
            "no video frames received before encoder stopped".to_string(),
        ));
    };

    let (target_w, target_h) = compute_target_dimensions(
        first_frame.width,
        first_frame.height,
        ctx.config.video.scale_factor,
    );
    let spec = VideoStreamSpec {
        raw_width: first_frame.width,
        raw_height: first_frame.height,
        target_width: target_w,
        target_height: target_h,
        fps: ctx.config.video.fps,
    };

    let codec = resolve_video_codec(
        ctx.config.output.format,
        ctx.config.video.encoder,
        &ctx.caps,
    );
    let args = build_video_ffmpeg_args(
        spec,
        ctx.config.output.format,
        ctx.config.video.quality,
        codec,
        &temp_video,
    );

    info!("Using encoder codec: {codec}");
    let video_result = run_video_ffmpeg_pipe(&ffmpeg_bin, &args, &first_frame, &temp_video, ctx);

    audio_stop.store(true, Ordering::SeqCst);
    let audio_frames = audio_handle
        .join()
        .map_err(|_| EncoderError::WorkerPanicked)??;

    if let Err(err) = video_result {
        let _ = std::fs::remove_file(&temp_video);
        let _ = std::fs::remove_file(&temp_audio);
        return Err(err);
    }

    let has_audio = finalize_output_media(
        &ffmpeg_bin,
        MuxPaths {
            video: &temp_video,
            audio: &temp_audio,
            output: &ctx.output_path,
        },
        ctx.config.output.format,
        audio_frames > 0,
    )?;

    let final_bytes = std::fs::metadata(&ctx.output_path)?.len();
    Ok(EncodingSummary {
        output_path: ctx.output_path.clone(),
        frames_written: ctx.counters.frames.load(Ordering::Relaxed),
        bytes_written: final_bytes,
        has_audio,
    })
}

fn spawn_audio_collector(
    audio_rx: Receiver<AudioChunk>,
    wav_path: PathBuf,
    stop_flag: Arc<AtomicBool>,
    paused_flag: Arc<AtomicBool>,
) -> EncoderResult<JoinHandle<EncoderResult<u64>>> {
    std::thread::Builder::new()
        .name("lumaq-audio-mixer".into())
        .spawn(move || {
            let mut mixer = StreamingWavMixer::create(&wav_path)?;
            loop {
                match audio_rx.recv_timeout(Duration::from_millis(50)) {
                    Ok(chunk) => {
                        if !paused_flag.load(Ordering::Relaxed) {
                            mixer.push_chunk(&chunk)?;
                        }
                    }
                    Err(crossbeam_channel::RecvTimeoutError::Timeout) => {
                        if stop_flag.load(Ordering::Relaxed) {
                            while let Ok(chunk) = audio_rx.try_recv() {
                                if !paused_flag.load(Ordering::Relaxed) {
                                    mixer.push_chunk(&chunk)?;
                                }
                            }
                            break;
                        }
                    }
                    Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                }
            }
            if mixer.is_empty() {
                drop(mixer);
                let _ = std::fs::remove_file(&wav_path);
                return Ok(0);
            }
            mixer.finalize()
        })
        .map_err(EncoderError::ThreadSpawn)
}

fn wait_for_first_frame(ctx: &EncoderContext) -> Option<RawVideoFrame> {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        match ctx.video_rx.recv_timeout(Duration::from_millis(50)) {
            Ok(frame) => {
                if !ctx.is_paused.load(Ordering::Relaxed) {
                    return Some(frame);
                }
            }
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {
                if !ctx.is_running.load(Ordering::Relaxed) {
                    return None;
                }
            }
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => return None,
        }
    }
    None
}

fn run_video_ffmpeg_pipe(
    ffmpeg_bin: &Path,
    args: &[OsString],
    first_frame: &RawVideoFrame,
    temp_video: &Path,
    ctx: &EncoderContext,
) -> EncoderResult<()> {
    let mut child = Command::new(ffmpeg_bin)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(EncoderError::FfmpegSpawn)?;

    let stderr_handle = child.stderr.take().map(spawn_stderr_reader);

    if let Some(mut stdin) = child.stdin.take() {
        write_ffmpeg_frames(&mut stdin, first_frame, temp_video, ctx);
    }

    let status = child.wait()?;
    let stderr_text = stderr_handle
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();

    if !status.success() {
        return Err(EncoderError::FfmpegFailed {
            code: status.code(),
            stderr: stderr_text.trim().to_string(),
        });
    }

    Ok(())
}

fn spawn_stderr_reader(mut stderr: impl Read + Send + 'static) -> JoinHandle<String> {
    std::thread::spawn(move || {
        let mut buf = String::new();
        let _ = stderr.read_to_string(&mut buf);
        buf
    })
}

fn write_ffmpeg_frames(
    stdin: &mut impl Write,
    first_frame: &RawVideoFrame,
    active_file: &Path,
    ctx: &EncoderContext,
) {
    let stream_w = first_frame.width;
    let stream_h = first_frame.height;
    let first_bytes = normalize_frame_rgba(first_frame, stream_w, stream_h);
    if stdin.write_all(&first_bytes).is_err() {
        return;
    }
    let _ = ctx.counters.frames.fetch_add(1, Ordering::Relaxed);
    let mut last_size_poll = Instant::now();

    loop {
        match ctx.video_rx.recv_timeout(Duration::from_millis(50)) {
            Ok(frame) => {
                if ctx.is_paused.load(Ordering::Relaxed) {
                    continue;
                }
                let normalized = normalize_frame_rgba(&frame, stream_w, stream_h);
                if stdin.write_all(&normalized).is_err() {
                    warn!("FFmpeg stdin pipe closed early while writing frames");
                    break;
                }
                let _ = ctx.counters.frames.fetch_add(1, Ordering::Relaxed);
                if last_size_poll.elapsed() >= Duration::from_millis(250) {
                    refresh_disk_bytes(active_file, &ctx.counters.bytes);
                    last_size_poll = Instant::now();
                }
            }
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {
                if !ctx.is_running.load(Ordering::Relaxed) {
                    break;
                }
            }
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
        }
    }
    let _ = stdin.flush();
}

#[derive(Clone, Copy)]
struct MuxPaths<'a> {
    video: &'a Path,
    audio: &'a Path,
    output: &'a Path,
}

fn finalize_output_media(
    ffmpeg_bin: &Path,
    paths: MuxPaths<'_>,
    format: VideoFormat,
    has_audio_wav: bool,
) -> EncoderResult<bool> {
    if !has_audio_wav {
        let _ = std::fs::remove_file(paths.audio);
        if paths.output.exists() {
            let _ = std::fs::remove_file(paths.output);
        }
        std::fs::rename(paths.video, paths.output)?;
        return Ok(false);
    }

    let mux_args = build_mux_ffmpeg_args(paths.video, paths.audio, paths.output, format);
    let output = Command::new(ffmpeg_bin)
        .args(&mux_args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .output()
        .map_err(EncoderError::FfmpegSpawn)?;

    let _ = std::fs::remove_file(paths.video);
    let _ = std::fs::remove_file(paths.audio);

    if !output.status.success() {
        return Err(EncoderError::FfmpegFailed {
            code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }

    Ok(true)
}

fn make_sidecar_path(output_path: &Path, tag: &str, ext: &str) -> PathBuf {
    let stem = output_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("lumaq");
    output_path.with_file_name(format!(".{stem}.lumaq_{tag}.{ext}"))
}

fn refresh_disk_bytes(path: &Path, counter: &AtomicU64) {
    if let Ok(meta) = std::fs::metadata(path) {
        counter.store(meta.len(), Ordering::Relaxed);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::{
        build_mux_ffmpeg_args, build_video_ffmpeg_args, compute_target_dimensions,
        normalize_frame_rgba, EncoderSession, EncoderStartRequest, VideoStreamSpec,
    };
    use crate::detect::HardwareEncoderCapabilities;
    use crate::error::EncoderError;
    use crossbeam_channel::bounded;
    use lumaq_capture::RawVideoFrame;
    use lumaq_core::config::{AppConfig, HardwareEncoderMode, QualityPreset, VideoFormat};
    use std::path::Path;
    use std::time::Duration;

    #[test]
    fn enforces_even_dimensions_with_scale_factor() {
        assert_eq!(compute_target_dimensions(163, 91, 1.0), (164, 92));
        assert_eq!(compute_target_dimensions(1920, 1080, 0.5), (960, 540));
        assert_eq!(compute_target_dimensions(1, 1, 0.25), (2, 2));
    }

    #[test]
    fn normalizes_resized_frame_dimensions_safely() {
        let resized = RawVideoFrame {
            width: 8,
            height: 6,
            data: vec![128u8; 8 * 6 * 4],
            timestamp_ns: 0,
        };
        let normalized = normalize_frame_rgba(&resized, 16, 12);
        assert_eq!(normalized.len(), 16 * 12 * 4);
    }

    #[test]
    fn builds_container_correct_ffmpeg_arguments() {
        let spec = VideoStreamSpec {
            raw_width: 163,
            raw_height: 91,
            target_width: 164,
            target_height: 92,
            fps: 30,
        };

        let mp4_args: Vec<String> = build_video_ffmpeg_args(
            spec,
            VideoFormat::Mp4,
            QualityPreset::High,
            "libx264",
            Path::new("out.mp4"),
        )
        .into_iter()
        .map(|s| s.to_string_lossy().to_string())
        .collect();
        assert!(mp4_args.contains(&"-movflags".to_string()));
        assert!(mp4_args.contains(&"scale=164:92:flags=lanczos".to_string()));

        let webm_args: Vec<String> = build_video_ffmpeg_args(
            spec,
            VideoFormat::Webm,
            QualityPreset::Medium,
            "libvpx-vp9",
            Path::new("out.webm"),
        )
        .into_iter()
        .map(|s| s.to_string_lossy().to_string())
        .collect();
        assert!(!webm_args.contains(&"-movflags".to_string()));
        assert!(webm_args.contains(&"libvpx-vp9".to_string()));

        assert!(!build_video_ffmpeg_args(
            spec,
            VideoFormat::Mkv,
            QualityPreset::Ultra,
            "libx264",
            Path::new("out.mkv"),
        )
        .into_iter()
        .any(|arg| arg == "-movflags"));

        let mux_webm: Vec<String> = build_mux_ffmpeg_args(
            Path::new("v.webm"),
            Path::new("a.wav"),
            Path::new("out.webm"),
            VideoFormat::Webm,
        )
        .into_iter()
        .map(|s| s.to_string_lossy().to_string())
        .collect();
        assert!(mux_webm.contains(&"libopus".to_string()));
        assert!(!mux_webm.contains(&"-movflags".to_string()));
    }

    #[test]
    fn returns_explicit_error_when_ffmpeg_missing_for_video_formats() {
        let session = EncoderSession::new();
        let (_vtx, vrx) = bounded(4);
        let (_atx, arx) = bounded(4);
        let config = AppConfig::default();
        let missing_caps = HardwareEncoderCapabilities::default();
        let err = session
            .start_encoding_with_caps(EncoderStartRequest {
                config,
                output_path: std::env::temp_dir().join("missing.mp4"),
                video_rx: vrx,
                audio_rx: arx,
                caps: missing_caps,
            })
            .unwrap_err();
        assert!(matches!(err, EncoderError::FfmpegMissing));
    }

    #[test]
    fn encodes_gif_and_reports_actual_disk_file_size() {
        let session = EncoderSession::new();
        let (vtx, vrx) = bounded(4);
        let (_atx, arx) = bounded(4);
        let mut config = AppConfig::default();
        config.output.format = VideoFormat::Gif;
        config.video.fps = 10;
        config.video.encoder = HardwareEncoderMode::SoftwareCpu;
        let out_path = std::env::temp_dir().join("lumaq_repro_gif_size.gif");
        let _ = std::fs::remove_file(&out_path);

        session
            .start_encoding(config, out_path.clone(), vrx, arx)
            .unwrap();
        vtx.send(RawVideoFrame {
            width: 16,
            height: 16,
            data: vec![200u8; 16 * 16 * 4],
            timestamp_ns: 0,
        })
        .unwrap();
        std::thread::sleep(Duration::from_millis(120));
        let summary = session.finish().unwrap();

        let actual_size = std::fs::metadata(&out_path).unwrap().len();
        let _ = std::fs::remove_file(&out_path);
        assert!(actual_size > 0);
        assert_eq!(summary.bytes_written, actual_size);
        assert_eq!(session.bytes_written(), actual_size);
    }
}
