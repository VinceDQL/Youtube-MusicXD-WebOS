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
mkdir -p "$BUILD_DIR/usr/palm/services/$APP_ID.service"

# Copy binary
cp "$BINARY" "$BUILD_DIR/usr/palm/applications/$APP_ID/"

# Copy appinfo.json
cp "webos/appinfo.json" "$BUILD_DIR/usr/palm/applications/$APP_ID/"

# Copy icons (required - webOS won't display the app without them)
if [ ! -f "webos/icon.png" ] || [ ! -f "webos/largeIcon.png" ]; then
    echo -e "${RED}Error: webos/icon.png and webos/largeIcon.png are required${NC}"
    exit 1
fi
cp "webos/icon.png" "$BUILD_DIR/usr/palm/applications/$APP_ID/"
cp "webos/largeIcon.png" "$BUILD_DIR/usr/palm/applications/$APP_ID/"

# Copy service files (if any)
# cp -r "webos/service/"* "$BUILD_DIR/usr/palm/services/$APP_ID.service/" 2>/dev/null || true

# Create control directory for IPK
mkdir -p "$BUILD_DIR/CONTROL"

# Generate control file (fields mirror ares-package output)
cat > "$BUILD_DIR/CONTROL/control" << EOF
Package: $APP_ID
Version: $VERSION
Architecture: arm64
Section: misc
Priority: optional
Installed-Size: 1
Maintainer: N/A <nobody@example.com>
Description: YouTube Music XD - Native webOS TV app with ByTune-style UI.
webOS-Package-Format-Version: 2
webOS-Packager-Version: x.y.x
EOF

# Create preinst script
cat > "$BUILD_DIR/CONTROL/preinst" << 'EOF'
#!/bin/sh
# Pre-installation script
echo "Installing YouTube Music XD..."
exit 0
EOF
chmod +x "$BUILD_DIR/CONTROL/preinst"

# Create postinst script
cat > "$BUILD_DIR/CONTROL/postinst" << 'EOF'
#!/bin/sh
# Post-installation script
echo "YouTube Music XD installed successfully!"
# Register service if needed
# luna-send -n 1 palm://com.webos.service.dbus/addmatch '{"match": "type=signal,interface=com.palm.systemservice"}'
exit 0
EOF
chmod +x "$BUILD_DIR/CONTROL/postinst"

# Create prerm script
cat > "$BUILD_DIR/CONTROL/prerm" << 'EOF'
#!/bin/sh
# Pre-removal script
echo "Removing YouTube Music XD..."
exit 0
EOF
chmod +x "$BUILD_DIR/CONTROL/prerm"

# Create postrm script
cat > "$BUILD_DIR/CONTROL/postrm" << 'EOF'
#!/bin/sh
# Post-removal script
echo "YouTube Music XD removed."
exit 0
EOF
chmod +x "$BUILD_DIR/CONTROL/postrm"

# Create debian-binary
echo "2.0" > "$BUILD_DIR/debian-binary"

# Normalize ownership to root:root and use a plausible timestamp.
# Member names MUST be lowercase control.tar.gz/data.tar.gz - the webOS
# installer extracts them by exact name (error -5 otherwise).
NORMALIZE_DATE="2026-01-01 00:00:00 UTC"

(cd "$BUILD_DIR/CONTROL" && tar --owner=0 --group=0 --numeric-owner --mtime="$NORMALIZE_DATE" --format=ustar -czf "../control.tar.gz" *)

(cd "$BUILD_DIR" && tar --owner=0 --group=0 --numeric-owner --mtime="$NORMALIZE_DATE" --format=ustar -czf "data.tar.gz" usr)

mkdir -p "$IPK_DIR"
(cd "$BUILD_DIR" && ar -r "../../$IPK_DIR/${APP_ID}_${VERSION}_arm64.ipk" \
    debian-binary \
    control.tar.gz \
    data.tar.gz)

echo -e "${GREEN}Build complete!${NC}"
echo -e "${GREEN}IPK created at: $IPK_DIR/${APP_ID}_${VERSION}_arm64.ipk${NC}"

# Verify IPK
if [ -f "$IPK_DIR/${APP_ID}_${VERSION}_arm64.ipk" ]; then
    echo -e "${GREEN}IPK size: $(du -h "$IPK_DIR/${APP_ID}_${VERSION}_arm64.ipk" | cut -f1)${NC}"
    echo -e "${GREEN}To install on TV: ares-install $IPK_DIR/${APP_ID}_${VERSION}_arm64.ipk${NC}"
fi