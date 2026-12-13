# YouTube Music XD - Native webOS TV App

A complete rewrite of the YouTube Music TV app in Rust, featuring:

- **ByTune-style UI** - Beautiful, TV-optimized interface with spatial navigation
- **Native GPU rendering** - SDL2 + OpenGL ES 2, 60fps on TV hardware
- **Hardware decoding** - StarfishMediaAPIs for zero-copy audio/video playback
- **YouTube Music streaming** - InnerTube API via innertube-rs/rustypipe
- **Local music support** - USB drive scanning, MP3/FLAC/AAC/OGG/Opus/WAV
- **Device code OAuth** - QR code sign-in like official YouTube TV app
- **Synced lyrics** - Word-level highlighting with auto-scroll
- **No ads, no subscription** - Completely free and open source

## Architecture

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

## Features

### Core Features
- ✅ **Home Dashboard** - Time-based greeting, quick access tiles, content shelves
- ✅ **Explore** - Moods, genres, new releases, charts
- ✅ **Search** - Songs, albums, artists, playlists with live suggestions
- ✅ **Library** - Playlists, liked songs, albums, artists (requires sign-in)
- ✅ **Now Playing** - Fullscreen view with artwork, lyrics, queue, up next
- ✅ **Mini Player** - Persistent bottom bar on all screens
- ✅ **Local Music** - USB drive / folder scanning with metadata

### Playback
- ✅ **Hardware decoding** via StarfishMediaAPIs (webOS native)
- ✅ **Software fallback** for unsupported formats
- ✅ **Gapless playback** with crossfade support
- ✅ **Shuffle/Repeat** modes (Off/All/One)
- ✅ **Stream repair** - Auto-reconnect on stream failure

### YouTube Music Integration
- ✅ **InnerTube API** via innertube-rs
- ✅ **PO Token support** for GVS 403 mitigation
- ✅ **Multiple client fallbacks** (VISIONOS, IOS, ANDROID_VR, YTMUSIC)
- ✅ **Lyrics** with word-level timing
- ✅ **Up Next** recommendations

### Authentication
- ✅ **Device Code OAuth** (youtube.com/activate style)
- ✅ **QR Code** display for easy phone sign-in
- ✅ **Token refresh** with secure storage
- ✅ **Cookie fallback** for legacy support

### TV Optimizations
- ✅ **Spatial navigation** - D-pad/remote friendly
- ✅ **Focus management** - Visual feedback, focus rings
- ✅ **Lazy loading** - Virtualized lists for performance
- ✅ **Image caching** - Efficient texture management
- ✅ **60fps rendering** - GPU-accelerated UI

## Building

### Prerequisites

1. **Rust** (latest stable)
2. **webOS SDK** (for TV deployment)
3. **SDL2 development libraries**
4. **Cross-compilation toolchain** for ARM64

```bash
# Install Rust target for webOS
rustup target add aarch64-unknown-linux-gnu

# Install cross-compilation tools (Ubuntu/Debian)
sudo apt-get install gcc-aarch64-linux-gnu g++-aarch64-linux-gnu

# Install SDL2 for target
# (Usually included in webOS SDK)
```

### Development Build (Desktop)

```bash
cd rust-app
cargo build --release
cargo run --release
```

### webOS TV Build

```bash
# Set up webOS SDK environment
export WEBOS_SDK_PATH=/opt/webOS_SDK
source $WEBOS_SDK_PATH/environment-setup.sh

# Build for ARM64
cargo build --target aarch64-unknown-linux-gnu --release

# Create IPK package
./webos/build.sh
```

### Installing on TV

```bash
# Install via ares (webOS CLI)
ares-install dist/com.yourdomain.youtubemusicxd_1.0.0_aarch64.ipk

# Or via developer mode on TV
# 1. Enable Developer Mode on TV
# 2. ares-setup-device --add <TV_IP>
# 3. ares-install --device <device_name> dist/...ipk
```

## Configuration

### Environment Variables

```bash
# Backend proxy URL (optional - for local proxy mode)
export YTM_PROXY_URL="http://192.168.1.100:3000"

# Audio quality preference
export YTM_AUDIO_QUALITY="lossless"  # or "normal"

# Log level
export RUST_LOG="debug"
```

### Settings (Stored on TV)

- **Proxy URL** - Custom backend proxy address
- **Audio Quality** - Normal (128kbps AAC) or Lossless (Opus 160kbps)
- **Account** - Device code OAuth tokens (encrypted)
- **Local Music** - USB mount paths

## Project Structure

```
rust-app/
├── Cargo.toml              # Project configuration
├── build.rs                # Build script (Starfish bindings)
├── .cargo/config.toml      # Cross-compilation config
├── src/
│   ├── main.rs             # Entry point
│   ├── lib.rs              # Library root
│   ├── api.rs              # YouTube Music API client
│   ├── auth.rs             # Device code OAuth
│   ├── player.rs           # Audio/video player
│   ├── render/             # GPU rendering system
│   │   ├── mod.rs          # Renderer
│   │   ├── shaders.rs      # OpenGL ES 2 shaders
│   │   ├── textures.rs     # Texture management
│   │   ├── geometry.rs     # Vertex buffers
│   │   └── ui_renderer.rs  # High-level UI drawing
│   ├── ui.rs               # Spatial navigation & components
│   ├── screens/            # App screens
│   │   ├── mod.rs          # Screen manager
│   │   ├── home.rs         # Home dashboard
│   │   ├── explore.rs      # Explore page
│   │   ├── search.rs       # Search screen
│   │   ├── library.rs      # Library screen
│   │   ├── now_playing.rs  # Now playing (mini/fullscreen)
│   │   ├── settings.rs     # Settings
│   │   ├── pair.rs         # Sign-in QR screen
│   │   ├── local.rs        # Local music browser
│   │   └── detail.rs       # Album/Artist/Playlist detail
│   ├── local.rs            # Local music scanner
│   └── utils.rs            # Utilities
├── webos/
│   ├── appinfo.json        # webOS app manifest
│   ├── service.json        # Service manifest
│   ├── build.sh            # IPK build script
│   ├── icon.png            # App icon (320x320)
│   └── largeIcon.png       # Large icon (1080x1080)
└── README.md
```

## UI Design (ByTune-inspired)

### Color Palette
- **Background**: `#0b0b0f` (near black)
- **Surface**: `#1a1a26` (dark cards)
- **Accent**: `#ff0033` (YouTube Red)
- **Accent2**: `#ff5c33` (Orange-red)
- **Text**: `#ffffff` (white)
- **Text Secondary**: `#a9abbd` (muted)
- **Focus Ring**: `#ffffff` (white, 6px)

### Typography
- **Font**: Manrope (500, 700, 800 weights)
- **Sizes**: 20px - 64px (TV-readable)
- **Fallback**: Roboto, LG Smart UI, Arial

### Components
- **Sidebar** - 340px wide, collapsible rail mode
- **Cards** - 300x300px with rounded corners (24px)
- **Buttons** - 84px height, 42px border radius
- **Progress Bars** - 12px height, 6px radius
- **Now Playing Art** - 500x500px hero, 36px radius

### Navigation
- **D-pad** - Up/Down/Left/Right for spatial nav
- **OK/Enter** - Activate focused element
- **Back** - Navigate back, exit app from root
- **Play/Pause** - Media keys toggle playback
- **Fast Forward/Rewind** - ±10 seconds
- **Shortcuts**: Space (play/pause), L (lyrics), Q (queue), N (fullscreen)

## Performance Targets

| Metric | Target |
|--------|--------|
| Frame Rate | 60 fps sustained |
| Cold Start | < 2 seconds |
| Memory Usage | < 150 MB |
| Binary Size | < 10 MB (stripped) |
| Stream Start | < 500ms |
| UI Response | < 16ms (1 frame) |

## Troubleshooting

### Stream Playback Issues
1. Check network connectivity
2. Verify StarfishMediaAPIs is available on TV
3. Check logs for PO token errors
4. Try different client fallback (VISIONOS → IOS → ANDROID_VR)

### Sign-in Problems
1. Ensure TV has internet access
2. Check QR code renders correctly (black on white)
3. Verify device code hasn't expired (5 min default)
4. Check OAuth callback URL is accessible

### Build Failures
1. Ensure webOS SDK is sourced
2. Check cross-compilation toolchain installed
3. Verify SDL2 libraries for target architecture
4. Run `cargo clean` and rebuild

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
- **SDL2** - Cross-platform windowing/input#   Y o u t u b e - M u s i c X D - W e b O S  
 #   Y o u t u b e - M u s i c X D - W e b O S  
 