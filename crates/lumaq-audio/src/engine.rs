#[cfg(target_os = "linux")]
use crate::devices::is_monitor_source_name;
use crate::devices::{device_name, parse_device_id_selector};
use crate::error::{AudioError, AudioResult};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use crossbeam_channel::{bounded, Receiver, Sender};
use lumaq_core::config::AudioSettings;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tracing::{error, info};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AudioSourceKind {
    Microphone,
    SystemLoopback,
}

#[derive(Debug, Clone)]
pub struct AudioChunk {
    pub source: AudioSourceKind,
    pub channels: u16,
    pub sample_rate: u32,
    pub samples: Vec<f32>,
    pub timestamp_ns: u64,
}

#[derive(Debug)]
enum AudioWorkerCommand {
    Stop,
}

#[derive(Debug)]
pub struct AudioEngine {
    is_running: Arc<AtomicBool>,
    is_paused: Arc<AtomicBool>,
    cmd_tx: Arc<Mutex<Option<Sender<AudioWorkerCommand>>>>,
    worker: Mutex<Option<JoinHandle<()>>>,
    mic_db: Arc<Mutex<f32>>,
    system_db: Arc<Mutex<f32>>,
}

impl AudioEngine {
    #[must_use]
    pub fn new() -> Self {
        Self {
            is_running: Arc::new(AtomicBool::new(false)),
            is_paused: Arc::new(AtomicBool::new(false)),
            cmd_tx: Arc::new(Mutex::new(None)),
            worker: Mutex::new(None),
            mic_db: Arc::new(Mutex::new(-60.0)),
            system_db: Arc::new(Mutex::new(-60.0)),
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
    pub fn get_meter_levels(&self) -> (f32, f32) {
        (*self.mic_db.lock(), *self.system_db.lock())
    }

    pub fn pause(&self) {
        self.is_paused.store(true, Ordering::SeqCst);
        *self.mic_db.lock() = -60.0;
        *self.system_db.lock() = -60.0;
    }

    pub fn resume(&self) {
        self.is_paused.store(false, Ordering::SeqCst);
    }

    pub fn stop(&self) {
        self.is_running.store(false, Ordering::SeqCst);
        self.is_paused.store(false, Ordering::SeqCst);
        let sender = self.cmd_tx.lock().take();
        if let Some(tx) = sender {
            let _ = tx.send(AudioWorkerCommand::Stop);
        }
        let handle = self.worker.lock().take();
        if let Some(worker) = handle {
            let _ = worker.join();
        }
        *self.mic_db.lock() = -60.0;
        *self.system_db.lock() = -60.0;
    }

    pub fn start_monitoring(&self, config: AudioSettings) -> AudioResult<()> {
        self.stop();
        self.start_internal(config, None, true)
    }

    pub fn start_audio_capture(
        &self,
        config: AudioSettings,
        chunk_tx: Sender<AudioChunk>,
    ) -> AudioResult<()> {
        self.start_internal(config, Some(chunk_tx), false)
    }

    fn start_internal(
        &self,
        config: AudioSettings,
        chunk_tx: Option<Sender<AudioChunk>>,
        best_effort: bool,
    ) -> AudioResult<()> {
        if self
            .is_running
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(AudioError::AlreadyRunning);
        }

        self.is_paused.store(false, Ordering::SeqCst);
        let (cmd_tx, cmd_rx) = bounded::<AudioWorkerCommand>(4);
        let (startup_tx, startup_rx) = bounded::<AudioResult<()>>(1);
        *self.cmd_tx.lock() = Some(cmd_tx);

        let worker_ctx = AudioWorkerContext {
            config,
            chunk_tx,
            best_effort,
            is_running: Arc::clone(&self.is_running),
            is_paused: Arc::clone(&self.is_paused),
            cmd_rx,
            mic_db: Arc::clone(&self.mic_db),
            system_db: Arc::clone(&self.system_db),
        };

        let spawn_result = std::thread::Builder::new()
            .name("lumaq-audio-worker".into())
            .spawn(move || {
                run_audio_worker(&worker_ctx, &startup_tx);
            });

        let handle = match spawn_result {
            Ok(handle) => handle,
            Err(err) => {
                self.is_running.store(false, Ordering::SeqCst);
                let _ = self.cmd_tx.lock().take();
                return Err(AudioError::ThreadSpawn(err));
            }
        };

        *self.worker.lock() = Some(handle);

        match startup_rx.recv() {
            Ok(Ok(())) => Ok(()),
            Ok(Err(err)) => {
                self.stop();
                Err(err)
            }
            Err(_) => {
                self.stop();
                Err(AudioError::WorkerDisconnected)
            }
        }
    }
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

struct AudioWorkerContext {
    config: AudioSettings,
    chunk_tx: Option<Sender<AudioChunk>>,
    best_effort: bool,
    is_running: Arc<AtomicBool>,
    is_paused: Arc<AtomicBool>,
    cmd_rx: Receiver<AudioWorkerCommand>,
    mic_db: Arc<Mutex<f32>>,
    system_db: Arc<Mutex<f32>>,
}

struct StreamSink {
    source: AudioSourceKind,
    tx: Option<Sender<AudioChunk>>,
    db_store: Arc<Mutex<f32>>,
    is_paused: Arc<AtomicBool>,
    start_time: Instant,
}

fn log_audio_info(msg: &str) {
    info!("{msg}");
}

fn log_audio_error(msg: &str) {
    error!("{msg}");
}

fn attach_mic_stream(
    host: &cpal::Host,
    ctx: &AudioWorkerContext,
    start_time: Instant,
    streams: &mut Vec<Stream>,
) -> AudioResult<()> {
    match open_mic_stream(host, ctx, start_time) {
        Ok(stream) => {
            streams.push(stream);
            log_audio_info("Microphone stream active");
            Ok(())
        }
        Err(err) if !ctx.best_effort => Err(err),
        Err(err) => {
            log_audio_error(&format!("Idle microphone monitor skipped: {err}"));
            Ok(())
        }
    }
}

fn attach_system_stream(
    host: &cpal::Host,
    ctx: &AudioWorkerContext,
    start_time: Instant,
    streams: &mut Vec<Stream>,
) -> AudioResult<()> {
    match open_system_loopback_stream(host, ctx, start_time) {
        Ok(stream) => {
            streams.push(stream);
            log_audio_info("System audio loopback stream active");
            Ok(())
        }
        Err(err) if !ctx.best_effort => Err(err),
        Err(err) => {
            log_audio_error(&format!("Idle system audio monitor skipped: {err}"));
            Ok(())
        }
    }
}

fn run_audio_worker(ctx: &AudioWorkerContext, startup_tx: &Sender<AudioResult<()>>) {
    let host = cpal::default_host();
    let start_time = Instant::now();
    let mut active_streams = Vec::new();

    if ctx.config.mic_enabled {
        if let Err(err) = attach_mic_stream(&host, ctx, start_time, &mut active_streams) {
            let _ = startup_tx.send(Err(err));
            return;
        }
    }

    if ctx.config.system_audio_enabled {
        if let Err(err) = attach_system_stream(&host, ctx, start_time, &mut active_streams) {
            drop(active_streams);
            let _ = startup_tx.send(Err(err));
            return;
        }
    }

    let _ = startup_tx.send(Ok(()));

    while ctx.is_running.load(Ordering::Relaxed) {
        if matches!(
            ctx.cmd_rx.recv_timeout(Duration::from_millis(100)),
            Ok(AudioWorkerCommand::Stop)
        ) {
            break;
        }
    }

    drop(active_streams);
    log_audio_info("Audio worker thread terminated cleanly");
}

fn open_mic_stream(
    host: &cpal::Host,
    ctx: &AudioWorkerContext,
    start_time: Instant,
) -> AudioResult<Stream> {
    let device = resolve_input_device(host, ctx.config.mic_device_id.as_deref())?;
    let default_cfg = device
        .default_input_config()
        .map_err(|err| AudioError::Stream(err.to_string()))?;
    let sample_format = default_cfg.sample_format();
    let stream_config: StreamConfig = default_cfg.into();
    let volume = sanitize_volume(ctx.config.mic_volume);

    let stream = build_typed_input_stream(
        &device,
        sample_format,
        stream_config,
        volume,
        StreamSink {
            source: AudioSourceKind::Microphone,
            tx: ctx.chunk_tx.clone(),
            db_store: Arc::clone(&ctx.mic_db),
            is_paused: Arc::clone(&ctx.is_paused),
            start_time,
        },
    )?;

    stream
        .play()
        .map_err(|err| AudioError::Stream(err.to_string()))?;
    Ok(stream)
}

fn open_system_loopback_stream(
    host: &cpal::Host,
    ctx: &AudioWorkerContext,
    start_time: Instant,
) -> AudioResult<Stream> {
    let volume = sanitize_volume(ctx.config.system_volume);
    let sink = StreamSink {
        source: AudioSourceKind::SystemLoopback,
        tx: ctx.chunk_tx.clone(),
        db_store: Arc::clone(&ctx.system_db),
        is_paused: Arc::clone(&ctx.is_paused),
        start_time,
    };

    #[cfg(target_os = "windows")]
    {
        let device = resolve_output_device(host, ctx.config.system_device_id.as_deref())?;
        let output_cfg = device
            .default_output_config()
            .map_err(|err| AudioError::Stream(err.to_string()))?;
        let sample_format = output_cfg.sample_format();
        let stream_config: StreamConfig = output_cfg.into();
        let stream = build_typed_input_stream(&device, sample_format, stream_config, volume, sink)?;
        stream
            .play()
            .map_err(|err| AudioError::Stream(err.to_string()))?;
        Ok(stream)
    }

    #[cfg(target_os = "linux")]
    {
        let device = resolve_linux_monitor_device(host, ctx.config.system_device_id.as_deref())?;
        let input_cfg = device
            .default_input_config()
            .map_err(|err| AudioError::Stream(err.to_string()))?;
        let sample_format = input_cfg.sample_format();
        let stream_config: StreamConfig = input_cfg.into();
        let stream = build_typed_input_stream(&device, sample_format, stream_config, volume, sink)?;
        stream
            .play()
            .map_err(|err| AudioError::Stream(err.to_string()))?;
        Ok(stream)
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(dev_id) = ctx.config.system_device_id.as_deref() {
            if let Ok(device) = resolve_input_device(host, Some(dev_id)) {
                let input_cfg = device
                    .default_input_config()
                    .map_err(|err| AudioError::Stream(err.to_string()))?;
                let sample_format = input_cfg.sample_format();
                let stream_config: StreamConfig = input_cfg.into();
                let stream =
                    build_typed_input_stream(&device, sample_format, stream_config, volume, sink)?;
                stream
                    .play()
                    .map_err(|err| AudioError::Stream(err.to_string()))?;
                return Ok(stream);
            }
        }

        let device = resolve_output_device(host, ctx.config.system_device_id.as_deref())
            .map_err(|err| AudioError::SystemAudioUnavailable(err.to_string()))?;
        let output_cfg = device
            .default_output_config()
            .map_err(|err| AudioError::SystemAudioUnavailable(err.to_string()))?;
        let sample_format = output_cfg.sample_format();
        let stream_config: StreamConfig = output_cfg.into();
        let stream = build_typed_input_stream(&device, sample_format, stream_config, volume, sink)
            .map_err(|err| AudioError::SystemAudioUnavailable(err.to_string()))?;
        stream
            .play()
            .map_err(|err| AudioError::SystemAudioUnavailable(err.to_string()))?;
        Ok(stream)
    }
}

fn resolve_input_device(host: &cpal::Host, device_id: Option<&str>) -> AudioResult<cpal::Device> {
    let Some(requested_id) = device_id else {
        return host
            .default_input_device()
            .ok_or_else(|| AudioError::DeviceNotFound("default input device".to_string()));
    };

    let (target_name, target_occurrence) = parse_device_id_selector(requested_id);
    let devices = host
        .input_devices()
        .map_err(|err| AudioError::Stream(err.to_string()))?;

    find_matching_device(devices, target_name, target_occurrence)
        .ok_or_else(|| AudioError::DeviceNotFound(requested_id.to_string()))
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn resolve_output_device(host: &cpal::Host, device_id: Option<&str>) -> AudioResult<cpal::Device> {
    let Some(requested_id) = device_id else {
        return host
            .default_output_device()
            .ok_or_else(|| AudioError::DeviceNotFound("default output device".to_string()));
    };

    let (target_name, target_occurrence) = parse_device_id_selector(requested_id);
    let devices = host
        .output_devices()
        .map_err(|err| AudioError::Stream(err.to_string()))?;

    find_matching_device(devices, target_name, target_occurrence)
        .ok_or_else(|| AudioError::DeviceNotFound(requested_id.to_string()))
}

#[cfg(target_os = "linux")]
fn resolve_linux_monitor_device(
    host: &cpal::Host,
    device_id: Option<&str>,
) -> AudioResult<cpal::Device> {
    if let Some(requested_id) = device_id {
        return resolve_input_device(host, Some(requested_id));
    }

    let devices = host
        .input_devices()
        .map_err(|err| AudioError::Stream(err.to_string()))?;

    for device in devices {
        if device_name(&device).is_some_and(|name| is_monitor_source_name(&name)) {
            return Ok(device);
        }
    }

    Err(AudioError::SystemAudioUnavailable(
        "no PulseAudio or PipeWire monitor input source found".to_string(),
    ))
}

fn find_matching_device(
    devices: impl Iterator<Item = cpal::Device>,
    target_name: &str,
    target_occurrence: usize,
) -> Option<cpal::Device> {
    let mut seen = 0usize;
    for device in devices {
        if device_name(&device).as_deref() == Some(target_name) {
            seen += 1;
            if seen == target_occurrence {
                return Some(device);
            }
        }
    }
    None
}

fn build_typed_input_stream(
    device: &cpal::Device,
    sample_format: SampleFormat,
    stream_config: StreamConfig,
    volume: f32,
    sink: StreamSink,
) -> AudioResult<Stream> {
    let channels = stream_config.channels;
    let sample_rate = stream_config.sample_rate;
    let err_fn = |err| error!("An error occurred on audio stream: {err}");

    let stream_res = match sample_format {
        SampleFormat::F32 => device.build_input_stream(
            stream_config,
            move |data: &[f32], _| {
                emit_scaled_samples(data.iter().copied(), volume, channels, sample_rate, &sink);
            },
            err_fn,
            None,
        ),
        SampleFormat::I16 => device.build_input_stream(
            stream_config,
            move |data: &[i16], _| {
                emit_scaled_samples(
                    data.iter().copied().map(i16_to_f32),
                    volume,
                    channels,
                    sample_rate,
                    &sink,
                );
            },
            err_fn,
            None,
        ),
        SampleFormat::U16 => device.build_input_stream(
            stream_config,
            move |data: &[u16], _| {
                emit_scaled_samples(
                    data.iter().copied().map(u16_to_f32),
                    volume,
                    channels,
                    sample_rate,
                    &sink,
                );
            },
            err_fn,
            None,
        ),
        SampleFormat::I32 => device.build_input_stream(
            stream_config,
            move |data: &[i32], _| {
                emit_scaled_samples(
                    data.iter().copied().map(i32_to_f32),
                    volume,
                    channels,
                    sample_rate,
                    &sink,
                );
            },
            err_fn,
            None,
        ),
        other => {
            return Err(AudioError::UnsupportedSampleFormat(format!("{other:?}")));
        }
    };

    stream_res.map_err(|err| AudioError::Stream(err.to_string()))
}

#[must_use]
pub fn sanitize_volume(volume: f32) -> f32 {
    if !volume.is_finite() || volume < 0.0 {
        return 0.0;
    }
    volume.clamp(0.0, 2.0)
}

#[must_use]
pub fn i16_to_f32(sample: i16) -> f32 {
    (f32::from(sample) / 32_768.0).clamp(-1.0, 1.0)
}

#[must_use]
pub fn u16_to_f32(sample: u16) -> f32 {
    ((f32::from(sample) - 32_768.0) / 32_768.0).clamp(-1.0, 1.0)
}

#[must_use]
pub fn i32_to_f32(sample: i32) -> f32 {
    let normalized = f64::from(sample) / 2_147_483_648.0;
    f64_to_f32_clamped(normalized.clamp(-1.0, 1.0))
}

#[must_use]
pub fn scale_and_clamp_pcm(
    raw_samples: impl ExactSizeIterator<Item = f32>,
    volume: f32,
) -> (Vec<f32>, f32) {
    let gain = sanitize_volume(volume);
    let len = raw_samples.len();
    let mut samples = Vec::with_capacity(len);
    let mut sum_sq = 0.0f64;

    for raw in raw_samples {
        let safe = if raw.is_finite() { raw } else { 0.0 };
        let scaled = (safe * gain).clamp(-1.0, 1.0);
        let scaled_f64 = f64::from(scaled);
        sum_sq = scaled_f64.mul_add(scaled_f64, sum_sq);
        samples.push(scaled);
    }

    let sample_count = u32::try_from(len.max(1)).unwrap_or(u32::MAX);
    let rms = (sum_sq / f64::from(sample_count)).sqrt();
    let db = if rms > 1e-4 {
        (20.0 * rms.log10()).clamp(-60.0, 0.0)
    } else {
        -60.0
    };

    (samples, f64_to_f32_clamped(db))
}

fn emit_scaled_samples(
    raw_samples: impl ExactSizeIterator<Item = f32>,
    volume: f32,
    channels: u16,
    sample_rate: u32,
    sink: &StreamSink,
) {
    if sink.is_paused.load(Ordering::Relaxed) {
        *sink.db_store.lock() = -60.0;
        return;
    }

    let (samples, db) = scale_and_clamp_pcm(raw_samples, volume);
    *sink.db_store.lock() = db;

    let Some(ref tx) = sink.tx else {
        return;
    };

    let timestamp_ns = u64::try_from(sink.start_time.elapsed().as_nanos()).unwrap_or(u64::MAX);
    let chunk = AudioChunk {
        source: sink.source,
        channels,
        sample_rate,
        samples,
        timestamp_ns,
    };
    let _ = tx.try_send(chunk);
}

fn f64_to_f32_clamped(value: f64) -> f32 {
    let clamped = value.clamp(f64::from(f32::MIN), f64::from(f32::MAX));
    #[allow(clippy::cast_possible_truncation)]
    let narrowed = clamped as f32;
    narrowed
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::{
        i16_to_f32, i32_to_f32, sanitize_volume, scale_and_clamp_pcm, u16_to_f32, AudioEngine,
    };
    use crossbeam_channel::bounded;
    use lumaq_core::config::AudioSettings;

    #[test]
    fn converts_pcm_sample_formats_accurately() {
        assert!((i16_to_f32(i16::MIN) - (-1.0)).abs() < 1e-4);
        assert!((i16_to_f32(0)).abs() < 1e-6);
        assert!((u16_to_f32(0) - (-1.0)).abs() < 1e-4);
        assert!((u16_to_f32(32_768)).abs() < 1e-4);
        assert!((i32_to_f32(i32::MIN) - (-1.0)).abs() < 1e-6);
        assert!((i32_to_f32(0)).abs() < 1e-6);
    }

    #[test]
    fn clamps_scaled_samples_and_sanitizes_invalid_volumes() {
        let (samples, db) = scale_and_clamp_pcm([0.9, -0.9, f32::NAN].into_iter(), 2.0);
        assert_eq!(samples, vec![1.0, -1.0, 0.0]);
        assert!((-60.0..=0.0).contains(&db));

        assert!((sanitize_volume(f32::NAN)).abs() < 1e-6);
        assert!((sanitize_volume(-1.5)).abs() < 1e-6);
        assert!((sanitize_volume(5.0) - 2.0).abs() < 1e-6);
    }

    #[test]
    fn propagates_error_when_requested_mic_device_is_missing() {
        let engine = AudioEngine::new();
        let (tx, _rx) = bounded(4);
        let config = AudioSettings {
            mic_enabled: true,
            mic_device_id: Some("__nonexistent_lumaq_device_9999__".to_string()),
            mic_volume: 1.0,
            system_audio_enabled: false,
            system_device_id: None,
            system_volume: 1.0,
        };
        let result = engine.start_audio_capture(config, tx);
        assert!(result.is_err());
        assert!(!engine.is_active());
    }

    #[test]
    fn idle_audio_engine_supports_lifecycle_and_rejects_double_start() {
        let engine = AudioEngine::new();
        let (tx, _rx) = bounded(4);
        let config = AudioSettings {
            mic_enabled: false,
            mic_device_id: None,
            mic_volume: 1.0,
            system_audio_enabled: false,
            system_device_id: None,
            system_volume: 1.0,
        };
        engine
            .start_audio_capture(config.clone(), tx.clone())
            .unwrap();
        assert!(engine.is_active());

        let second = engine.start_audio_capture(config, tx);
        assert!(second.is_err());

        engine.pause();
        assert!(engine.is_paused());
        engine.resume();
        assert!(!engine.is_paused());

        engine.stop();
        assert!(!engine.is_active());
    }
}
