use crate::error::AudioResult;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use crossbeam_channel::{bounded, Receiver, Sender};
use lumaq_core::config::AudioSettings;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tracing::{error, info, warn};

#[derive(Debug, Clone)]
pub struct AudioChunk {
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
    cmd_tx: Arc<Mutex<Option<Sender<AudioWorkerCommand>>>>,
    mic_db: Arc<Mutex<f32>>,
    system_db: Arc<Mutex<f32>>,
}

impl AudioEngine {
    #[must_use]
    pub fn new() -> Self {
        Self {
            is_running: Arc::new(AtomicBool::new(false)),
            cmd_tx: Arc::new(Mutex::new(None)),
            mic_db: Arc::new(Mutex::new(-60.0)),
            system_db: Arc::new(Mutex::new(-60.0)),
        }
    }

    #[must_use]
    pub fn get_meter_levels(&self) -> (f32, f32) {
        (*self.mic_db.lock(), *self.system_db.lock())
    }

    pub fn stop(&self) {
        self.is_running.store(false, Ordering::SeqCst);
        let sender = self.cmd_tx.lock().take();
        if let Some(tx) = sender {
            let _ = tx.send(AudioWorkerCommand::Stop);
        }
        *self.mic_db.lock() = -60.0;
        *self.system_db.lock() = -60.0;
    }

    pub fn start_audio_capture(
        &self,
        config: AudioSettings,
        chunk_tx: Sender<AudioChunk>,
    ) -> AudioResult<()> {
        self.stop();
        self.is_running.store(true, Ordering::SeqCst);

        let (cmd_tx, cmd_rx) = bounded::<AudioWorkerCommand>(4);
        *self.cmd_tx.lock() = Some(cmd_tx);

        let is_running_flag = Arc::clone(&self.is_running);
        let mic_db_store = Arc::clone(&self.mic_db);

        let _handle = std::thread::Builder::new()
            .name("lumaq-audio-worker".into())
            .spawn(move || {
                run_audio_worker(&config, &chunk_tx, &is_running_flag, &cmd_rx, &mic_db_store);
            })?;

        Ok(())
    }
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

fn run_audio_worker(
    config: &AudioSettings,
    chunk_tx: &Sender<AudioChunk>,
    is_running_flag: &AtomicBool,
    cmd_rx: &Receiver<AudioWorkerCommand>,
    mic_db_store: &Arc<Mutex<f32>>,
) {
    let host = cpal::default_host();
    let start_time = Instant::now();
    let mut active_streams: Vec<Stream> = Vec::new();

    if config.mic_enabled {
        if let Some(stream) = build_mic_stream(&host, config, chunk_tx, mic_db_store, start_time) {
            if stream.play().is_ok() {
                active_streams.push(stream);
                info!("Microphone stream active");
            }
        }
    }

    while is_running_flag.load(Ordering::Relaxed) {
        if matches!(
            cmd_rx.recv_timeout(Duration::from_millis(100)),
            Ok(AudioWorkerCommand::Stop)
        ) {
            break;
        }
    }

    drop(active_streams);
    info!("Audio worker thread terminated cleanly");
}

fn build_mic_stream(
    host: &cpal::Host,
    config: &AudioSettings,
    chunk_tx: &Sender<AudioChunk>,
    db_store: &Arc<Mutex<f32>>,
    start_time: Instant,
) -> Option<Stream> {
    let input_device = resolve_input_device(host, config.mic_device_id.as_deref())?;
    let default_cfg = input_device.default_input_config().ok()?;
    let sample_format = default_cfg.sample_format();
    let stream_config: StreamConfig = default_cfg.into();
    let volume = config.mic_volume;

    build_typed_input_stream(
        &input_device,
        sample_format,
        stream_config,
        volume,
        StreamSink {
            tx: chunk_tx.clone(),
            db_store: Arc::clone(db_store),
            start_time,
        },
    )
}

fn resolve_input_device(host: &cpal::Host, device_id: Option<&str>) -> Option<cpal::Device> {
    device_id.map_or_else(
        || host.default_input_device(),
        |dev_name| {
            host.input_devices().ok().and_then(|mut devs| {
                devs.find(|device| {
                    device
                        .description()
                        .is_ok_and(|desc| desc.name() == dev_name)
                })
            })
        },
    )
}

struct StreamSink {
    tx: Sender<AudioChunk>,
    db_store: Arc<Mutex<f32>>,
    start_time: Instant,
}

fn build_typed_input_stream(
    device: &cpal::Device,
    sample_format: SampleFormat,
    stream_config: StreamConfig,
    volume: f32,
    sink: StreamSink,
) -> Option<Stream> {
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
                    data.iter().map(|&sample| f32::from(sample) / 32_768.0),
                    volume,
                    channels,
                    sample_rate,
                    &sink,
                );
            },
            err_fn,
            None,
        ),
        _ => {
            warn!("Unsupported sample format: {sample_format:?}");
            return None;
        }
    };

    stream_res.ok()
}

fn emit_scaled_samples(
    raw_samples: impl ExactSizeIterator<Item = f32>,
    volume: f32,
    channels: u16,
    sample_rate: u32,
    sink: &StreamSink,
) {
    let len = raw_samples.len();
    let mut samples = Vec::with_capacity(len);
    let mut sum_sq = 0.0f32;

    for sample in raw_samples {
        let scaled = sample * volume;
        sum_sq = scaled.mul_add(scaled, sum_sq);
        samples.push(scaled);
    }

    let sample_count = u32::try_from(len.max(1)).unwrap_or(u32::MAX);
    let rms = (f64::from(sum_sq) / f64::from(sample_count)).sqrt();
    let db = if rms > 1e-4 {
        (20.0 * rms.log10()).clamp(-60.0, 0.0)
    } else {
        -60.0
    };
    *sink.db_store.lock() = f64_to_f32_clamped(db);

    let timestamp_ns = u64::try_from(sink.start_time.elapsed().as_nanos()).unwrap_or(u64::MAX);
    let chunk = AudioChunk {
        channels,
        sample_rate,
        samples,
        timestamp_ns,
    };
    let _ = sink.tx.try_send(chunk);
}

fn f64_to_f32_clamped(value: f64) -> f32 {
    let clamped = value.clamp(f64::from(f32::MIN), f64::from(f32::MAX));
    #[allow(clippy::cast_possible_truncation)]
    let narrowed = clamped as f32;
    narrowed
}
