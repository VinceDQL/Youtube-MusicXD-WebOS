#!/bin/bash
# Build script for YouTube Music XD webOS IPK

set -e

APP_ID="com.yourdomain.youtubemusicxd"
VERSION="1.0.0"
BUILD_DIR="build/webos"
IPK_DIR="dist"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

echo -e "${GREEN}Building YouTube Music XD for webOS TV...${NC}"

# Check for webOS SDK
if [ -z "$WEBOS_SDK_PATH" ]; then
    echo -e "${YELLOW}Warning: WEBOS_SDK_PATH not set. Using default locations.${NC}"
    WEBOS_SDK_PATH="/opt/webOS_SDK"
fi

if [ ! -d "$WEBOS_SDK_PATH" ]; then
    echo -e "${RED}Error: webOS SDK not found at $WEBOS_SDK_PATH${NC}"
    echo "Please install webOS SDK and set WEBOS_SDK_PATH environment variable"
    exit 1
fi

# Source the SDK environment
source "$WEBOS_SDK_PATH/environment-setup.sh"

# Set target
export TARGET=aarch64-webos-linux-gnu
export CC="${TARGET}-gcc"
export CXX="${TARGET}-g++"
export AR="${TARGET}-ar"
export RANLIB="${TARGET}-ranlib"

# Use pre-built binary from CI if present; otherwise build
BINARY="target/aarch64-unknown-linux-gnu/release/youtube-music-xd"
if [ ! -f "$BINARY" ]; then
    rustup target add aarch64-unknown-linux-gnu
    echo -e "${GREEN}Building Rust application...${NC}"
    cargo build --release --target aarch64-unknown-linux-gnu
fi

# Create build directory structure
mkdir -p "$BUILD_DIR/usr/palm/applications/$APP_ID"

# Copy binary (must be executable - webOS launches it directly)
install -m 0755 "$BINARY" "$BUILD_DIR/usr/palm/applications/$APP_ID/youtube-music-xd"

install -m 0644 "webos/appinfo.json" "$BUILD_DIR/usr/palm/applications/$APP_ID/appinfo.json"

# Copy icons (required - webOS won't display the app without them)
if [ ! -f "webos/icon.png" ] || [ ! -f "webos/largeIcon.png" ]; then
    echo -e "${RED}Error: webos/icon.png and webos/largeIcon.png are required${NC}"
    exit 1
fi
install -m 0644 "webos/icon.png" "$BUILD_DIR/usr/palm/applications/$APP_ID/icon.png"
install -m 0644 "webos/largeIcon.png" "$BUILD_DIR/usr/palm/applications/$APP_ID/largeIcon.png"

# Stage the app directory exactly as it should appear on the TV
STAGE="$BUILD_DIR/stage"
rm -rf "$STAGE"
mkdir -p "$STAGE"

install -m 0755 "$BINARY" "$STAGE/youtube-music-xd"
install -m 0644 "webos/appinfo.json" "$STAGE/appinfo.json"
install -m 0644 "webos/icon.png" "$STAGE/icon.png"
install -m 0644 "webos/largeIcon.png" "$STAGE/largeIcon.png"

# Bundle the SDL-webOS library (RPATH $ORIGIN/lib in the binary finds it here)
SDL_LIB_DIR="${SDL_WEBOS_LIB_DIR:-sdl-lib}"
if [ -d "$SDL_LIB_DIR" ]; then
    mkdir -p "$STAGE/lib"
    # Install only the real file (follow symlinks to their target once)
    SDL_REAL=$(readlink -f "$SDL_LIB_DIR/libSDL2-2.0.so.0")
    install -m 0644 "$SDL_REAL" "$STAGE/lib/libSDL2-2.0.so.0"
    echo "Bundled SDL libraries:"
    ls -la "$STAGE/lib/"
else
    echo -e "${RED}Error: SDL_WEBOS_LIB_DIR ($SDL_LIB_DIR) not found - cannot bundle SDL-webOS${NC}"
    exit 1
fi

APP_VERSION=$(python3 -c "import json; print(json.load(open('webos/appinfo.json'))['version'])")
APP_ID=$(python3 -c "import json; print(json.load(open('webos/appinfo.json'))['id'])")

# Check the packager is available (CI installs python3)
if ! command -v python3 >/dev/null 2>&1; then
    echo -e "${RED}Error: python3 is required for packaging${NC}"
    exit 1
fi

# Build the IPK with the bare-name packager (GNU ar trailing-slash names are
# rejected by appinstalld with error -5 "Failed to extract package")
mkdir -p "$IPK_DIR"
python3 "$(dirname "$0")/mkipk.py" \
    --app-dir "$STAGE" \
    --out-dir "$IPK_DIR" \
    --maintainer "VinceDQL <noreply@users.noreply.github.com>" \
    --arch arm

IPK_FILE="$IPK_DIR/${APP_ID}_${APP_VERSION}_arm.ipk"
if [ -f "$IPK_FILE" ]; then
    echo -e "${GREEN}Build complete!${NC}"
    echo -e "${GREEN}IPK created at: $IPK_FILE${NC}"
    echo -e "${GREEN}IPK size: $(du -h "$IPK_FILE" | cut -f1)${NC}"
    echo -e "${GREEN}To install on TV: ares-install $IPK_FILE${NC}"
else
    echo -e "${RED}Error: IPK was not created${NC}"
    ls -la "$IPK_DIR" || true
    exit 1
fi
