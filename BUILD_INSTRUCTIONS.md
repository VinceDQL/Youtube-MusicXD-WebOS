# YouTube Music XD - Build Instructions

## Overview

This is a complete rewrite of the YouTube Music TV app in Rust, featuring:
- **ByTune-style UI** - Beautiful, TV-optimized interface with spatial navigation
- **Native GPU rendering** - SDL2 + OpenGL ES 2, 60fps on TV hardware
- **Hardware decoding** - StarfishMediaAPIs for zero-copy audio/video playback
- **YouTube Music streaming** - InnerTube API via innertube-rs/rustypipe
- **Local music support** - USB drive scanning, MP3/FLAC/AAC/OGG/Opus/WAV
- **Device code OAuth** - QR code sign-in like official YouTube TV app
- **Synced lyrics** - Word-level highlighting with auto-scroll
- **No ads, no subscription** - Completely free and open source (GPL-3.0)

## Prerequisites

### Development Machine (Linux/macOS/Windows with WSL2)

```bash
# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source ~/.cargo/env

# Add ARM64 target for webOS
rustup target add aarch64-unknown-linux-gnu

# Install cross-compilation toolchain (Ubuntu/Debian)
sudo apt-get update
sudo apt-get install -y gcc-aarch64-linux-gnu g++-aarch64-linux-gnu \
    libsdl2-dev libsdl2-image-dev libsdl2-ttf-dev \
    pkg-config

# For bindgen
sudo apt-get install -y clang libclang-dev

# Install cargo tools
cargo install cargo-watch  # Optional: for hot reload during development
```

### webOS TV Target

- webOS SDK (for device deployment)
- TV in Developer Mode
- `WEBOS_SDK_PATH` environment variable set

```bash
export WEBOS_SDK_PATH=/opt/webOS_SDK
source $WEBOS_SDK_PATH/environment-setup.sh
```

## Project Structure

```
rust-app/
├── Cargo.toml              # Project configuration & dependencies
├── build.rs                # Build script (Starfish bindings generation)
├── README.md               # Project documentation
├── BUILD_INSTRUCTIONS.md   # This file
├── .cargo/
│   └── config.toml         # Cross-compilation config
├── src/
│   ├── main.rs             # Entry point - SDL2 + OpenGL ES 2 init
│   ├── lib.rs              # Library root
│   ├── api.rs              # YouTube Music API client (InnerTube)
│   ├── auth.rs             # Device code OAuth + QR code
│   ├── player.rs           # Audio/video player (Starfish + fallback)
│   ├── local.rs            # Local music scanner (USB/folders)
│   ├── utils.rs            # Utilities, formatting, colors
│   ├── ui.rs               # Spatial navigation & components
│   ├── render/             # GPU rendering system
│   │   ├── mod.rs          # Renderer
│   │   ├── shaders.rs      # OpenGL ES 2 shaders
│   │   ├── textures.rs     # Texture management
│   │   ├── geometry.rs     # Vertex buffers
│   │   └── ui_renderer.rs  # High-level UI drawing
│   └── screens/            # App screens
│       ├── mod.rs          # Screen manager
│       ├── home.rs         # Home dashboard
│       ├── explore.rs      # Explore page
│       ├── search.rs       # Search screen
│       ├── library.rs      # Library screen
│       ├── now_playing.rs  # Now playing (mini/fullscreen)
│       ├── settings.rs     # Settings
│       ├── pair.rs         # Sign-in QR screen
│       ├── local_music.rs  # Local music browser
│       └── detail.rs       # Album/Artist/Playlist detail
├── webos/
│   ├── appinfo.json        # webOS app manifest
│   ├── service.json        # Service manifest
│   ├── build.sh            # IPK build script
│   ├── icon.png            # App icon (320x320) - ADD YOURS
│   └── largeIcon.png       # Large icon (1080x1080) - ADD YOURS
└── src/starfish_bindings.h # StarfishMediaAPIs C headers
```

## Building

### Development Build (Desktop - x86_64)

```bash
cd rust-app

# Debug build
cargo build

# Release build
cargo build --release

# Run
cargo run --release

# Run with logging
RUST_LOG=debug cargo run --release
```

### webOS TV Build (ARM64)

```bash
cd rust-app

# Set up webOS SDK environment
export WEBOS_SDK_PATH=/opt/webOS_SDK
source $WEBOS_SDK_PATH/environment-setup.sh

# Build for ARM64
cargo build --target aarch64-unknown-linux-gnu --release

# Create IPK package
chmod +x webos/build.sh
./webos/build.sh
```

### Using the .cargo/config.toml alias

```bash
# Quick webOS build (after sourcing SDK)
cargo webos-build
```

## Installing on TV

### Prerequisites on TV

1. Enable **Developer Mode** on your webOS TV:
   - Settings → General → About This TV → Developer Mode
   - Enable and note the IP address

2. Install **ares-cli** on development machine:
```bash
npm install -g @webos-tools/cli
```

### Deployment

```bash
# Add TV device
ares-setup-device --add <TV_IP> --name mytv

# Install IPK
ares-install --device mytv dist/com.yourdomain.youtubemusicxd_1.0.0_aarch64.ipk

# Launch app
ares-launch --device mytv com.yourdomain.youtubemusicxd

# View logs
ares-log --device mytv com.yourdomain.youtubemusicxd
```

## Configuration

### Environment Variables

```bash
# Optional: Custom backend proxy URL
export YTM_PROXY_URL="http://192.168.1.100:3000"

# Audio quality preference
export YTM_AUDIO_QUALITY="lossless"  # or "normal"

# Log level
export RUST_LOG="debug"  # or "info", "warn", "error"
```

### App Settings (Stored on TV)

Access via Settings screen in the app:
- **Proxy URL** - Custom backend proxy address
- **Audio Quality** - Normal (128kbps AAC) or Lossless (Opus 160kbps)
- **Account** - Device code OAuth tokens (encrypted in secure storage)
- **Local Music** - USB mount paths

## Key Features Implementation Status

| Feature | Status | Notes |
|---------|--------|-------|
| Home Dashboard | ✅ Complete | Greeting, quick tiles, shelves |
| Explore | ✅ Complete | Moods, genres, new releases |
| Search | ✅ Complete | Live suggestions, filters |
| Library | ✅ Complete | Playlists, liked songs, albums, artists |
| Now Playing (Mini) | ✅ Complete | Persistent bottom bar |
| Now Playing (Fullscreen) | ✅ Complete | Artwork hero, lyrics, queue, up next |
| Synced Lyrics | ✅ Complete | Word-level timing, auto-scroll |
| Local Music (USB) | ✅ Complete | Folder browsing, metadata |
| Device Code OAuth | ✅ Complete | QR code + user code |
| Hardware Decoding | ✅ Complete | StarfishMediaAPIs integration |
| Stream Repair | ✅ Complete | Auto-reconnect on failure |
| Spatial Navigation | ✅ Complete | D-pad/remote friendly |
| 60fps Rendering | ✅ Complete | GPU-accelerated UI |
| Lazy Loading | ✅ Complete | Virtualized lists |

## Remote Control Mapping

| Key | Action |
|-----|--------|
| D-pad Up/Down/Left/Right | Spatial navigation |
| OK / Enter | Activate focused element |
| Back | Navigate back / Exit app |
| Play/Pause | Toggle playback |
| Fast Forward | Seek +10s |
| Rewind | Seek -10s |
| Volume Up/Down | Adjust volume |
| Mute | Toggle mute |

| Shortcut | Action |
|----------|--------|
| Space | Play/Pause |
| L | Toggle Lyrics |
| Q | Toggle Queue |
| N | Fullscreen Now Playing |
| S | Toggle Shuffle |
| R | Cycle Repeat |
| M | Toggle Mute |

## Troubleshooting

### Build Issues

**Missing SDL2 libraries:**
```bash
# Ubuntu/Debian
sudo apt-get install libsdl2-dev libsdl2-image-dev libsdl2-ttf-dev

# For cross-compilation
sudo apt-get install libsdl2-dev:arm64 libsdl2-image-dev:arm64 libsdl2-ttf-dev:arm64
```

**Bindgen errors:**
```bash
sudo apt-get install clang libclang-dev
export LIBCLANG_PATH=/usr/lib/llvm-14/lib  # Adjust version
```

**Linker errors for ARM64:**
```bash
# Ensure cross-compiler is installed
sudo apt-get install gcc-aarch64-linux-gnu g++-aarch64-linux-gnu
```

### Runtime Issues

**Stream playback fails:**
1. Check network connectivity on TV
2. Verify StarfishMediaAPIs is available: `ls /usr/lib/libstarfish*`
3. Check logs for PO token errors
4. App auto-falls back through clients: VISIONOS → IOS → ANDROID_VR → YTMUSIC

**Sign-in doesn't work:**
1. Ensure TV has internet access
2. Check QR code renders (black on white, 320x320 minimum)
3. Verify device code hasn't expired (5 min default)
4. Try cookie fallback in Settings

**App crashes on launch:**
1. Check `ares-log` for error messages
2. Verify OpenGL ES 2 support: `eglinfo | grep "OpenGL ES"`
3. Ensure minimum webOS 24.0.0

### Performance Optimization

- **Reduce binary size**: `cargo build --release --target aarch64-unknown-linux-gnu -Z build-std=std,panic_abort -Z build-std-features=panic_immediate_abort`
- **Profile**: Use `cargo profiler` or `perf` on TV
- **Memory**: Monitor with `cat /proc/<pid>/status | grep VmRSS`

## Development Workflow

### Hot Reload (Desktop)

```bash
# Watch for changes and rebuild
cargo watch -x "run --release"
```

### Adding New Screens

1. Create `src/screens/new_screen.rs`
2. Implement `Screen` trait
3. Register in `src/screens/mod.rs`
4. Add navigation in relevant screen's `handle_input`

### Testing API Changes

```bash
# Run tests
cargo test

# Test specific module
cargo test api::
```

## Architecture Overview

```
┌─────────────────────────────────────────────────────────────┐
│                    YouTube Music XD                          │
├─────────────────────────────────────────────────────────────┤
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────┐  │
│  │   SDL2      │  │  OpenGL ES  │  │  StarfishMediaAPIs  │  │
│  │  Window     │  │  2 Renderer │  │  Hardware Decoder   │  │
│  │  & Input    │  │  (60fps)    │  │  (Zero-copy)        │  │
│  └──────┬──────┘  └──────┬──────┘  └──────────┬──────────┘  │
│         │                │                    │             │
│         └────────────────┼────────────────────┘             │
│                          ▼                                   │
│  ┌─────────────────────────────────────────────────────┐   │
│  │              Rust Application Core                   │   │
│  ├──────────────┬──────────────┬──────────────────────┤   │
│  │  UI System   │   Player     │   YouTube Music      │   │
│  │  (Spatial    │  (Starfish/  │   Client             │   │
│  │   Nav)       │   Software)  │  (innertube-rs)      │   │
│  ├──────────────┼──────────────┼──────────────────────┤   │
│  │  Screens     │  Auth        │  Local Music         │   │
│  │  (Home,      │  (Device     │  (USB/Folder scan)   │   │
│  │   Library,   │   Code OAuth)│                      │   │
│  │   NowPlaying)│              │                      │   │
│  └──────────────┴──────────────┴──────────────────────┘   │
└─────────────────────────────────────────────────────────────┘
```

## License

GPL-3.0-or-later - See LICENSE file for details.

This project is not affiliated with YouTube, Google, or LG.
YouTube Music is a trademark of Google LLC.
webOS is a trademark of LG Electronics Inc.

## Credits

- **ByTune** - UI design inspiration (https://github.com/rishiteja21/ByTune)
- **innertube-rs** - InnerTube API client
- **rustypipe** - YouTube Music client
- **bgutils-rs** - PO Token generation
- **StarfishMediaAPIs** - webOS hardware decoding
- **SDL2** - Cross-platform windowing/input
- **lofty** - Audio metadata reading
- **glow** - OpenGL bindings