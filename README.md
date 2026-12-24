# Lumaq

Lightweight, pure-Rust desktop screen recorder built with `eframe`/`egui` (`glow` renderer), `xcap`, `cpal`, and FFmpeg. Zero WebView2, zero Chromium, zero Node.js runtime.

## Features

- **Flexible capture targets:** Full display, individual application window (tracked by stable window ID), or interactive on-screen area selection overlay with frozen desktop snapshot, drag-to-draw, drag-to-move, 4 corner resize handles, rule-of-thirds guides, live pixel dimensions, aspect presets (`Free`, `16:9`, `9:16`, `1:1`), and immediate `Record Area` flow.
- **Constant-memory streaming audio and live metering:** Multi-format PCM microphone input (`F32`, `I16`, `U16`, `I32`) plus platform system-audio loopback (WASAPI loopback on Windows, PipeWire/PulseAudio monitor source selection on Linux, CoreAudio loopback/virtual input on macOS) streamed directly to disk with bounded memory and idle pre-record level bars.
- **Hardware-accelerated FFmpeg encoding and quick profiles:** One-click presets (`Demo (MP4 60p)`, `Share (MP4 30p)`, `Web (WebM 30p)`, `GIF (15p)`), live FFmpeg encoder probing (`h264_nvenc`, `h264_qsv`, `h264_amf`, `h264_vaapi`, `h264_videotoolbox`) with automatic software fallback (`libx264`, `libvpx-vp9`), and native GIF export.
- **Instant screenshots, library, and system tray:** Screenshot capture copied directly to the clipboard, 2-pane clip Library with open-in-player, reveal-in-folder, lossless FFmpeg stream-copy trimming, and delete confirmation, tabbed Settings dialog, always-on-top Mini Mode, native system tray menu, global hotkeys, and dark/light themes.

## Architecture

| Crate | Responsibility |
| --- | --- |
| `crates/lumaq-core` | Validated `AppConfig`, atomic `ConfigStore` persistence, filename sanitization, disk-space checks, atomic `CoreController` state machine, bounded `CoreEvent` channel, telemetry stats |
| `crates/lumaq-capture` | Monitor and window enumeration (`xcap`), stable window ID matching, edge-safe cropping, raw monitor snapshots, PNG screenshots, drift-clamped capture loop |
| `crates/lumaq-audio` | Disambiguated device enumeration (`cpal`), multi-format PCM conversion, live RMS dB metering, platform system-audio loopback |
| `crates/lumaq-encoder` | Live FFmpeg encoder probing, constant-memory streaming disk WAV mixing, container-correct MP4/MKV/WebM/GIF encoding, `trim_recording`, unified `RecordingSession` orchestrator |
| `crates/lumaq-overlay` | Overflow-safe `Rect` geometry clamping and `GlobalHotkeyBindings` validation |
| `crates/lumaq-app` | Pure-Rust native desktop UI (`eframe`/`egui` with `glow`), on-screen area selector viewport, Library and Settings dialogs, platform file/clipboard helpers, tray icon, and global hotkeys |

## Prerequisites

- **Rust** (stable toolchain with `rustfmt` and `clippy`)
- **FFmpeg** (required for MP4, MKV, WebM encoding, audio muxing, and clip trimming; GIF works without FFmpeg):
  - **Windows:** `winget install Gyan.FFmpeg` or `choco install ffmpeg`
  - **macOS:** `brew install ffmpeg`
  - **Ubuntu / Debian:**
    ```bash
    sudo apt-get update
    sudo apt-get install -y \
      pkg-config libclang-dev libxcb1-dev libxrandr-dev libdbus-1-dev \
      libpipewire-0.3-dev libwayland-dev libegl-dev libgbm-dev libdrm-dev \
      libasound2-dev libxkbcommon-dev libxdo-dev ffmpeg
    ```

## Commands

Run the native desktop app:

```bash
cargo run -p lumaq-app
```

Build the stripped, size-optimized release binary (`target/release/lumaq` or `lumaq.exe`):

```bash
cargo build --release -p lumaq-app
```

Clean build artifacts to reclaim disk space:

```bash
cargo clean
```

Run formatting, strict Clippy, and tests:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Default Global Shortcuts

| Action | Default Binding |
| --- | --- |
| Toggle Recording | `Ctrl+Shift+R` |
| Pause / Resume | `Ctrl+Shift+P` |
| Toggle Webcam | `Ctrl+Shift+C` |
| Take Screenshot | `Ctrl+Shift+S` |

Shortcuts can be edited under **Settings -> Shortcuts** and are persisted automatically across restarts.

## License

MIT. See [LICENSE](LICENSE).
