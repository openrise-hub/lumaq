use lumaq_core::config::{HardwareEncoderMode, VideoFormat};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::{Command, Stdio};
use tracing::info;

#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareEncoderCapabilities {
    pub has_nvenc: bool,
    pub has_quicksync: bool,
    pub has_amf: bool,
    pub has_vaapi: bool,
    pub has_videotoolbox: bool,
    pub has_libx264: bool,
    pub has_vp9: bool,
    pub ffmpeg_installed: bool,
    pub ffmpeg_path: Option<String>,
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ListedEncoders {
    pub nvenc: bool,
    pub quicksync: bool,
    pub amf: bool,
    pub vaapi: bool,
    pub videotoolbox: bool,
    pub libx264: bool,
    pub vp9: bool,
}

#[must_use]
pub fn parse_ffmpeg_encoders(output: &str) -> ListedEncoders {
    let mut listed = ListedEncoders::default();
    for line in output.lines() {
        let mut tokens = line.split_whitespace();
        let Some(flags) = tokens.next() else {
            continue;
        };
        if !flags.starts_with('V') || flags.len() < 6 {
            continue;
        }
        let Some(name) = tokens.next() else {
            continue;
        };
        match name {
            "h264_nvenc" => listed.nvenc = true,
            "h264_qsv" => listed.quicksync = true,
            "h264_amf" => listed.amf = true,
            "h264_vaapi" => listed.vaapi = true,
            "h264_videotoolbox" => listed.videotoolbox = true,
            "libx264" => listed.libx264 = true,
            "libvpx-vp9" => listed.vp9 = true,
            _ => {}
        }
    }
    listed
}

fn probe_encoder(ffmpeg_bin: &Path, encoder_name: &str) -> bool {
    let status = Command::new(ffmpeg_bin)
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-f")
        .arg("lavfi")
        .arg("-i")
        .arg("color=c=black:s=64x64:d=0.05")
        .arg("-frames:v")
        .arg("1")
        .arg("-pix_fmt")
        .arg("yuv420p")
        .arg("-c:v")
        .arg(encoder_name)
        .arg("-f")
        .arg("null")
        .arg("-")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    status.is_ok_and(|exit| exit.success())
}

#[must_use]
pub fn detect_capabilities() -> HardwareEncoderCapabilities {
    let Ok(ffmpeg_bin) = which::which("ffmpeg") else {
        return HardwareEncoderCapabilities::default();
    };

    let listed = Command::new(&ffmpeg_bin)
        .arg("-hide_banner")
        .arg("-encoders")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| parse_ffmpeg_encoders(&String::from_utf8_lossy(&out.stdout)))
        .unwrap_or_default();

    let caps = HardwareEncoderCapabilities {
        has_nvenc: listed.nvenc && probe_encoder(&ffmpeg_bin, "h264_nvenc"),
        has_quicksync: listed.quicksync && probe_encoder(&ffmpeg_bin, "h264_qsv"),
        has_amf: listed.amf && probe_encoder(&ffmpeg_bin, "h264_amf"),
        has_vaapi: listed.vaapi && probe_encoder(&ffmpeg_bin, "h264_vaapi"),
        has_videotoolbox: listed.videotoolbox && probe_encoder(&ffmpeg_bin, "h264_videotoolbox"),
        has_libx264: listed.libx264,
        has_vp9: listed.vp9,
        ffmpeg_installed: true,
        ffmpeg_path: Some(ffmpeg_bin.to_string_lossy().to_string()),
    };

    info!("Hardware encoder capabilities detected: {caps:?}");
    caps
}

#[must_use]
pub const fn resolve_codec_flag(
    mode: HardwareEncoderMode,
    caps: &HardwareEncoderCapabilities,
) -> &'static str {
    match mode {
        HardwareEncoderMode::Nvenc if caps.has_nvenc => "h264_nvenc",
        HardwareEncoderMode::QuickSync if caps.has_quicksync => "h264_qsv",
        HardwareEncoderMode::Amf if caps.has_amf => "h264_amf",
        HardwareEncoderMode::Vaapi if caps.has_vaapi => "h264_vaapi",
        HardwareEncoderMode::VideoToolbox if caps.has_videotoolbox => "h264_videotoolbox",
        HardwareEncoderMode::Auto => {
            if caps.has_videotoolbox {
                "h264_videotoolbox"
            } else if caps.has_nvenc {
                "h264_nvenc"
            } else if caps.has_quicksync {
                "h264_qsv"
            } else if caps.has_amf {
                "h264_amf"
            } else if caps.has_vaapi {
                "h264_vaapi"
            } else {
                "libx264"
            }
        }
        HardwareEncoderMode::SoftwareCpu
        | HardwareEncoderMode::Nvenc
        | HardwareEncoderMode::QuickSync
        | HardwareEncoderMode::Amf
        | HardwareEncoderMode::Vaapi
        | HardwareEncoderMode::VideoToolbox => "libx264",
    }
}

#[must_use]
pub const fn resolve_video_codec(
    format: VideoFormat,
    mode: HardwareEncoderMode,
    caps: &HardwareEncoderCapabilities,
) -> &'static str {
    match format {
        VideoFormat::Mp4 | VideoFormat::Mkv => resolve_codec_flag(mode, caps),
        VideoFormat::Webm => "libvpx-vp9",
        VideoFormat::Gif => "gif",
    }
}

#[cfg(test)]
mod tests {
    use super::{
        parse_ffmpeg_encoders, resolve_codec_flag, resolve_video_codec, HardwareEncoderCapabilities,
    };
    use lumaq_core::config::{HardwareEncoderMode, VideoFormat};

    #[test]
    fn parses_ffmpeg_encoder_listing() {
        let sample = "\
Encoders:
 V..... = Video
 ------
 V....D libx264              libx264 H.264 / AVC
 V....D h264_nvenc           NVIDIA NVENC H.264 encoder
 V....D h264_videotoolbox    VideoToolbox H.264 Encoder
 V....D libvpx-vp9           libvpx VP9
 A....D aac                  AAC
";
        let listed = parse_ffmpeg_encoders(sample);
        assert!(listed.libx264);
        assert!(listed.nvenc);
        assert!(listed.videotoolbox);
        assert!(listed.vp9);
        assert!(!listed.amf);
        assert!(!listed.quicksync);
        assert!(!listed.vaapi);
    }

    #[test]
    fn resolves_codecs_per_format_and_hardware_capabilities() {
        let software_only = HardwareEncoderCapabilities {
            has_libx264: true,
            has_vp9: true,
            ffmpeg_installed: true,
            ..HardwareEncoderCapabilities::default()
        };
        assert_eq!(
            resolve_codec_flag(HardwareEncoderMode::Auto, &software_only),
            "libx264"
        );
        assert_eq!(
            resolve_codec_flag(HardwareEncoderMode::Nvenc, &software_only),
            "libx264"
        );
        assert_eq!(
            resolve_video_codec(VideoFormat::Webm, HardwareEncoderMode::Auto, &software_only),
            "libvpx-vp9"
        );

        let mac_caps = HardwareEncoderCapabilities {
            has_videotoolbox: true,
            has_libx264: true,
            ffmpeg_installed: true,
            ..HardwareEncoderCapabilities::default()
        };
        assert_eq!(
            resolve_video_codec(VideoFormat::Mp4, HardwareEncoderMode::Auto, &mac_caps),
            "h264_videotoolbox"
        );
        assert_eq!(
            resolve_video_codec(VideoFormat::Webm, HardwareEncoderMode::Auto, &mac_caps),
            "libvpx-vp9"
        );
    }
}
