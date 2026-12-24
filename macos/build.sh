#!/bin/sh
# Builds ResetTick as a macOS Universal 2 (.app) bundle with an embedded Universal WidgetKit extension.
#
# Environment variables (optional):
#   CODESIGN_IDENTITY   Signing identity name (defaults to "-" for local ad-hoc signing)
#   APP_GROUP_ID        If set alongside a real signing identity, enables App Group sharing
#   MAKE_DMG=1          Also produces dist/ResetTick-macos-universal.dmg
#   MAKE_ZIP=1          Also produces dist/ResetTick-macos-universal.zip
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="ResetTick"
BUNDLE_ID="io.github.lucaslus.resettick"
WIDGET_ID="${BUNDLE_ID}.widget"
VERSION="${VERSION:-0.1.0}"
BUILD_DIR="$ROOT/macos/build"
DIST_DIR="$ROOT/dist"
APP_DIR="$DIST_DIR/${APP_NAME}.app"
EXT_NAME="${APP_NAME}Widget"
EXT_DIR="$APP_DIR/Contents/PlugIns/${EXT_NAME}.appex"
BRIDGE_DIR="$BUILD_DIR/bridge"
IDENTITY="${CODESIGN_IDENTITY:--}"
MIN_MACOS="13.0"

mkdir -p "$BUILD_DIR" "$DIST_DIR" "$BRIDGE_DIR"
rm -rf "$APP_DIR"

echo "==> 1/6 Checking icons"
if [ ! -f "$ROOT/assets/icon.png" ]; then
    echo "error: assets/icon.png not found. Run scripts/generate-icons.sh first." >&2
    exit 1
fi
ICONSET="$BUILD_DIR/icon.iconset"
rm -rf "$ICONSET"
mkdir -p "$ICONSET"
sips -z 16 16     "$ROOT/assets/icon.png" --out "$ICONSET/icon_16x16.png" >/dev/null
sips -z 32 32     "$ROOT/assets/icon.png" --out "$ICONSET/icon_16x16@2x.png" >/dev/null
sips -z 32 32     "$ROOT/assets/icon.png" --out "$ICONSET/icon_32x32.png" >/dev/null
sips -z 64 64     "$ROOT/assets/icon.png" --out "$ICONSET/icon_32x32@2x.png" >/dev/null
sips -z 128 128   "$ROOT/assets/icon.png" --out "$ICONSET/icon_128x128.png" >/dev/null
sips -z 256 256   "$ROOT/assets/icon.png" --out "$ICONSET/icon_128x128@2x.png" >/dev/null
sips -z 256 256   "$ROOT/assets/icon.png" --out "$ICONSET/icon_256x256.png" >/dev/null
sips -z 512 512   "$ROOT/assets/icon.png" --out "$ICONSET/icon_256x256@2x.png" >/dev/null
sips -z 512 512   "$ROOT/assets/icon.png" --out "$ICONSET/icon_512x512.png" >/dev/null
cp "$ROOT/assets/icon.png" "$ICONSET/icon_512x512@2x.png"
iconutil -c icns "$ICONSET" -o "$BUILD_DIR/icon.icns"

echo "==> 2/6 Building universal WidgetKit reload bridge dylib"
for arch in arm64 x86_64; do
    xcrun --sdk macosx swiftc \
        -target "${arch}-apple-macos${MIN_MACOS}" \
        -O -emit-library -parse-as-library \
        -module-name ResetTickWidgetBridge \
        -Xlinker -install_name -Xlinker "@rpath/libresettick_widget_bridge.dylib" \
        -framework WidgetKit -framework Foundation \
        "$ROOT/macos/bridge/WidgetBridge.swift" \
        -o "$BRIDGE_DIR/libresettick_widget_bridge_${arch}.dylib"
done
lipo -create \
    "$BRIDGE_DIR/libresettick_widget_bridge_arm64.dylib" \
    "$BRIDGE_DIR/libresettick_widget_bridge_x86_64.dylib" \
    -output "$BRIDGE_DIR/libresettick_widget_bridge.dylib"

echo "==> 3/6 Building universal Rust app binary (arm64 + x86_64)"
export MACOSX_DEPLOYMENT_TARGET="$MIN_MACOS"
COMMON_RUSTFLAGS="-L native=${BRIDGE_DIR} -l dylib=resettick_widget_bridge -C link-arg=-Wl,-rpath,@executable_path/../Frameworks"
(
    cd "$ROOT"
    RUSTFLAGS="$COMMON_RUSTFLAGS" cargo build --release --bin resettick --features macos-widget-bridge --target aarch64-apple-darwin
    RUSTFLAGS="$COMMON_RUSTFLAGS" cargo build --release --bin resettick --features macos-widget-bridge --target x86_64-apple-darwin
)
lipo -create \
    "$ROOT/target/aarch64-apple-darwin/release/resettick" \
    "$ROOT/target/x86_64-apple-darwin/release/resettick" \
    -output "$BUILD_DIR/${APP_NAME}"

echo "==> 4/6 Building universal WidgetKit extension (.appex)"
for arch in arm64 x86_64; do
    xcrun --sdk macosx swiftc \
        -target "${arch}-apple-macos${MIN_MACOS}" \
        -O -application-extension -emit-executable -parse-as-library \
        -Xlinker -e -Xlinker _NSExtensionMain \
        -framework WidgetKit -framework SwiftUI -framework Foundation \
        "$ROOT/macos/widget/ResetTickWidget.swift" \
        -o "$BUILD_DIR/${EXT_NAME}_${arch}"
done
lipo -create \
    "$BUILD_DIR/${EXT_NAME}_arm64" \
    "$BUILD_DIR/${EXT_NAME}_x86_64" \
    -output "$BUILD_DIR/${EXT_NAME}"

echo "==> 5/6 Assembling ${APP_NAME}.app bundle"
mkdir -p \
    "$APP_DIR/Contents/MacOS" \
    "$APP_DIR/Contents/Frameworks" \
    "$APP_DIR/Contents/Resources" \
    "$EXT_DIR/Contents/MacOS"

cp "$BUILD_DIR/${APP_NAME}" "$APP_DIR/Contents/MacOS/${APP_NAME}"
cp "$BRIDGE_DIR/libresettick_widget_bridge.dylib" "$APP_DIR/Contents/Frameworks/"
cp "$BUILD_DIR/icon.icns" "$APP_DIR/Contents/Resources/icon.icns"
cp "$ROOT/macos/Info.plist" "$APP_DIR/Contents/Info.plist"
cp "$BUILD_DIR/${EXT_NAME}" "$EXT_DIR/Contents/MacOS/${EXT_NAME}"
cp "$ROOT/macos/widget/Info.plist" "$EXT_DIR/Contents/Info.plist"

/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $VERSION" "$APP_DIR/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $VERSION" "$EXT_DIR/Contents/Info.plist"

EXT_ENTITLEMENTS="$ROOT/macos/widget/ResetTickWidget.entitlements"
if [ -n "${APP_GROUP_ID:-}" ] && [ "$IDENTITY" != "-" ]; then
    EXT_ENTITLEMENTS="$BUILD_DIR/widget.entitlements"
    cat > "$EXT_ENTITLEMENTS" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>com.apple.security.app-sandbox</key>
    <true/>
    <key>com.apple.security.application-groups</key>
    <array>
        <string>${APP_GROUP_ID}</string>
    </array>
</dict>
</plist>
EOF
fi

echo "==> 6/6 Code signing with identity: $IDENTITY"
SIGN_OPTS="--force --sign $IDENTITY"
if [ "$IDENTITY" != "-" ]; then
    SIGN_OPTS="$SIGN_OPTS --options runtime --timestamp"
fi

# Sign innermost -> outermost.
# shellcheck disable=SC2086
codesign $SIGN_OPTS "$APP_DIR/Contents/Frameworks/libresettick_widget_bridge.dylib"
# shellcheck disable=SC2086
codesign $SIGN_OPTS --entitlements "$EXT_ENTITLEMENTS" "$EXT_DIR"
# shellcheck disable=SC2086
codesign $SIGN_OPTS "$APP_DIR"
codesign --verify --deep --strict "$APP_DIR"

echo "Built universal bundle: $APP_DIR"
file "$APP_DIR/Contents/MacOS/${APP_NAME}"
file "$APP_DIR/Contents/Frameworks/libresettick_widget_bridge.dylib"
file "$EXT_DIR/Contents/MacOS/${EXT_NAME}"

if [ "${MAKE_ZIP:-0}" = "1" ]; then
    ZIP_PATH="$DIST_DIR/${APP_NAME}-macos-universal.zip"
    rm -f "$ZIP_PATH"
    ditto -c -k --keepParent "$APP_DIR" "$ZIP_PATH"
    echo "Created: $ZIP_PATH"
fi

if [ "${MAKE_DMG:-0}" = "1" ]; then
    DMG_STAGE="$BUILD_DIR/dmg-stage"
    DMG_PATH="$DIST_DIR/${APP_NAME}-macos-universal.dmg"
    rm -rf "$DMG_STAGE" "$DMG_PATH"
    mkdir -p "$DMG_STAGE"
    cp -R "$APP_DIR" "$DMG_STAGE/"
    ln -s /Applications "$DMG_STAGE/Applications"
    hdiutil create -volname "$APP_NAME" -srcfolder "$DMG_STAGE" -ov -format UDZO "$DMG_PATH" >/dev/null
    echo "Created: $DMG_PATH"
fi
