#[allow(clippy::unwrap_used, clippy::expect_used)]
mod muxing_tests {
    use crossbeam_channel::bounded;
    use lumaq_audio::{AudioChunk, AudioSourceKind};
    use lumaq_capture::RawVideoFrame;
    use lumaq_core::config::{AppConfig, HardwareEncoderMode, QualityPreset, VideoFormat};
    use lumaq_encoder::{
        detect_capabilities, trim_recording, EncoderSession, EncoderStartRequest,
        TARGET_AUDIO_SAMPLE_RATE,
    };
    use std::path::Path;
    use std::process::Command;

    fn make_synthetic_frame(width: u32, height: u32, index: u32) -> RawVideoFrame {
        let pixel_count = usize::try_from(width * height).unwrap();
        let mut data = Vec::with_capacity(pixel_count * 4);
        let r = u8::try_from((index * 17) % 256).unwrap();
        let g = u8::try_from((index * 31) % 256).unwrap();
        let b = 180u8;
        for _ in 0..pixel_count {
            data.extend_from_slice(&[r, g, b, 255]);
        }
        RawVideoFrame {
            width,
            height,
            data,
            timestamp_ns: u64::from(index) * 33_333_333,
        }
    }

    fn make_sine_chunk(source: AudioSourceKind, freq_hz: f32, index: u32) -> AudioChunk {
        let frames_per_chunk = 1_600usize;
        let mut samples = Vec::with_capacity(frames_per_chunk * 2);
        let base_sample = usize::try_from(index).unwrap() * frames_per_chunk;
        for i in 0..frames_per_chunk {
            let sample_idx = u32::try_from(base_sample + i).unwrap();
            let t = f64::from(sample_idx) / f64::from(TARGET_AUDIO_SAMPLE_RATE);
            let angle = 2.0 * std::f64::consts::PI * f64::from(freq_hz) * t;
            let amp = angle.sin() * 0.25;
            #[allow(clippy::cast_possible_truncation)]
            let val = amp as f32;
            samples.push(val);
            samples.push(val);
        }
        AudioChunk {
            source,
            channels: 2,
            sample_rate: TARGET_AUDIO_SAMPLE_RATE,
            samples,
            timestamp_ns: u64::from(index) * 33_333_333,
        }
    }

    fn ffprobe_streams(path: &Path) -> String {
        let output = Command::new("ffprobe")
            .arg("-v")
            .arg("error")
            .arg("-show_entries")
            .arg("stream=codec_type,codec_name,width,height")
            .arg("-of")
            .arg("default=noprint_wrappers=1")
            .arg(path)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "ffprobe failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).to_string()
    }

    fn assert_probed_streams(path: &Path, video_codec: &str, audio_codec: &str) {
        let probe = ffprobe_streams(path);
        assert!(probe.contains("codec_type=video"), "probe:\n{probe}");
        assert!(
            probe.contains(&format!("codec_name={video_codec}")),
            "probe:\n{probe}"
        );
        assert!(probe.contains("width=164"), "probe:\n{probe}");
        assert!(probe.contains("height=92"), "probe:\n{probe}");
        assert!(probe.contains("codec_type=audio"), "probe:\n{probe}");
        assert!(
            probe.contains(&format!("codec_name={audio_codec}")),
            "probe:\n{probe}"
        );
    }

    fn run_format_mux_test(format: VideoFormat, video_codec: &str, audio_codec: &str) {
        let caps = detect_capabilities();
        assert!(
            caps.ffmpeg_installed,
            "ffmpeg must be installed in test env"
        );

        let mut config = AppConfig::default();
        config.output.format = format;
        config.video.fps = 30;
        config.video.quality = QualityPreset::Medium;
        config.video.encoder = HardwareEncoderMode::SoftwareCpu;
        config.video.scale_factor = 1.0;

        let out_path = std::env::temp_dir().join(format!(
            "lumaq_integration_{}.{}",
            format.extension(),
            format.extension()
        ));
        let _ = std::fs::remove_file(&out_path);

        let (vtx, vrx) = bounded(64);
        let (atx, arx) = bounded(128);
        let session = EncoderSession::new();
        session
            .start_encoding_with_caps(EncoderStartRequest {
                config,
                output_path: out_path.clone(),
                video_rx: vrx,
                audio_rx: arx,
                caps,
            })
            .unwrap();

        for idx in 0u32..30 {
            let (w, h) = if idx < 15 { (163, 91) } else { (120, 80) };
            vtx.send(make_synthetic_frame(w, h, idx)).unwrap();
            atx.send(make_sine_chunk(AudioSourceKind::Microphone, 440.0, idx))
                .unwrap();
            atx.send(make_sine_chunk(AudioSourceKind::SystemLoopback, 880.0, idx))
                .unwrap();
        }
        drop(vtx);
        drop(atx);

        let summary = session.finish().unwrap();
        let disk_len = std::fs::metadata(&out_path).unwrap().len();
        assert!(summary.has_audio);
        assert_eq!(summary.frames_written, 30);
        assert_eq!(summary.bytes_written, disk_len);
        assert!(disk_len > 0);

        assert_probed_streams(&out_path, video_codec, audio_codec);

        if format == VideoFormat::Mp4 {
            let trimmed = std::env::temp_dir().join("lumaq_integration_trimmed.mp4");
            let _ = std::fs::remove_file(&trimmed);
            let trimmed_bytes = trim_recording(&out_path, &trimmed, 0.0, 0.5).unwrap();
            assert!(trimmed_bytes > 0);
            let _ = std::fs::remove_file(&trimmed);
        }

        let _ = std::fs::remove_file(&out_path);
    }

    #[test]
    fn encodes_and_muxes_playable_mp4_with_audio_and_resize_safety() {
        run_format_mux_test(VideoFormat::Mp4, "h264", "aac");
    }

    #[test]
    fn encodes_and_muxes_playable_mkv_with_audio() {
        run_format_mux_test(VideoFormat::Mkv, "h264", "aac");
    }

    #[test]
    fn encodes_and_muxes_playable_webm_with_opus_audio() {
        run_format_mux_test(VideoFormat::Webm, "vp9", "opus");
    }

    #[test]
    fn encodes_valid_gif_with_odd_dimensions() {
        let mut config = AppConfig::default();
        config.output.format = VideoFormat::Gif;
        config.video.fps = 10;
        let out_path = std::env::temp_dir().join("lumaq_integration_out.gif");
        let _ = std::fs::remove_file(&out_path);

        let (vtx, vrx) = bounded(16);
        let (_atx, arx) = bounded(16);
        let session = EncoderSession::new();
        session
            .start_encoding(config, out_path.clone(), vrx, arx)
            .unwrap();

        for idx in 0u32..5 {
            vtx.send(make_synthetic_frame(63, 47, idx)).unwrap();
        }
        drop(vtx);

        let summary = session.finish().unwrap();
        let bytes = std::fs::read(&out_path).unwrap();
        let _ = std::fs::remove_file(&out_path);
        assert_eq!(summary.bytes_written, u64::try_from(bytes.len()).unwrap());
        assert_eq!(bytes.get(0..6), Some(b"GIF89a".as_slice()));
    }
}
