# Lumaq

Cross-platform desktop screen recorder built with Rust, Tauri v2, `xcap`, `cpal`, FFmpeg, and React (`@ui-sdk/react`).

## Features

- **Flexible capture targets:** Full display, individual application window (tracked by stable window ID), or interactive click-and-drag custom screen area overlay with live pixel dimensions and one-click `16:9`, `9:16`, and `1:1` aspect presets.
- **Constant-memory streaming audio & live pre-record metering:** Multi-format PCM microphone input (`F32`, `I16`, `U16`, `I32`) plus platform system-audio loopback (WASAPI loopback on Windows, PipeWire/PulseAudio monitor source selection on Linux, and CoreAudio loopback/virtual input support on macOS) mixed on a bounded 48 kHz stereo sliding window streamed directly to disk, with live dB level meters active while idle before recording.
- **Hardware-accelerated FFmpeg encoding & quick profiles:** One-click capture profiles (`Crisp Demo`, `Quick Share`, `Web Clip`, `Snippet GIF`), live FFmpeg encoder probing (`h264_nvenc`, `h264_qsv`, `h264_amf`, `h264_vaapi`, `h264_videotoolbox`) with automatic software fallback (`libx264` for MP4/MKV, `libvpx-vp9` + `libopus` for WebM), and native animated GIF export.
- **Instant screenshots & file workflow:** One-click and `Ctrl+Shift+S` PNG screenshot capture copied straight to the system clipboard, persisted settings and shortcuts across restarts, native output folder picker, one-click Reveal in Folder, and post-stop toast actions (`Open Folder`, `View in Library`).
- **System tray & compact mini mode:** Native system tray quick menu, always-on-top compact floating recorder strip, collapsible Advanced settings drawer, recordings library with preview and lossless FFmpeg stream-copy trimming, and dark/light themes.

## Architecture

| Crate / Directory | Responsibility |
| --- | --- |
| `crates/lumaq-core` | Validated `AppConfig`, atomic `ConfigStore` persistence, filename sanitization, disk-space checks, atomic `CoreController` state machine, bounded `CoreEvent` channel, telemetry stats |
| `crates/lumaq-capture` | Monitor and window enumeration (`xcap`), stable window ID matching, edge-safe region cropping, single-frame PNG screenshots, drift-clamped capture loop |
| `crates/lumaq-audio` | Disambiguated device enumeration (`cpal`), multi-format PCM conversion and clamping, live idle and recording RMS dB metering, platform system-audio loopback |
| `crates/lumaq-encoder` | Live FFmpeg encoder probing, constant-memory streaming disk WAV mixing, container-correct MP4/MKV/WebM/GIF encoding, `trim_recording`, unified `RecordingSession` orchestrator |
| `crates/lumaq-overlay` | Overflow-safe `Rect` geometry clamping and `GlobalHotkeyBindings` validation |
| `src-tauri` | Tauri v2 desktop runtime, native system tray, transparent fullscreen area-selector window, compact mini mode, folder picker/reveal, screenshot-to-clipboard, global shortcuts, typed IPC commands |
| `src` | React 19 + TypeScript + `@ui-sdk/react` desktop studio interface |

## Prerequisites

- **Rust** (stable toolchain with `rustfmt` and `clippy`)
- **Node.js** 22+ and **pnpm** 12+
- **FFmpeg** (required for MP4, MKV, WebM encoding, audio muxing, and clip trimming; GIF export works without FFmpeg):
  - **Windows:** `winget install Gyan.FFmpeg` or `choco install ffmpeg`
  - **macOS:** `brew install ffmpeg`
  - **Ubuntu / Debian:**
    ```bash
    sudo apt-get update
    sudo apt-get install -y \
      pkg-config libclang-dev libxcb1-dev libxrandr-dev libdbus-1-dev \
      libpipewire-0.3-dev libwayland-dev libegl-dev libgbm-dev libdrm-dev \
      libasound2-dev libwebkit2gtk-4.1-dev libappindicator3-dev \
      librsvg2-dev patchelf libgtk-3-dev libxdo-dev ffmpeg
    ```

## Development & Verification Commands

Install frontend dependencies:

```bash
pnpm install
```

Run the desktop application in development mode:

```bash
pnpm tauri dev
```

Build native desktop installers for the current OS (copies installers to `release-builds/` and automatically runs `cargo clean` to avoid keeping multi-GB build artifacts on disk):

```bash
pnpm build:installer
```

To keep Cargo build caches between builds instead, run `pnpm tauri build` (and clean later with `pnpm clean`).

Run full Rust and frontend verification checks:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm lint
pnpm check
pnpm test
pnpm build
```

## Default Global Shortcuts

| Action | Default Binding |
| --- | --- |
| Toggle Recording | `Ctrl+Shift+R` |
| Pause / Resume | `Ctrl+Shift+P` |
| Toggle Webcam | `Ctrl+Shift+C` |
| Take Screenshot | `Ctrl+Shift+S` |

Shortcuts can be customized inside **Shortcuts & Encoders** in the app header and are persisted automatically across restarts.

## License

MIT. See [LICENSE](LICENSE).
