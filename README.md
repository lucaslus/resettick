# ResetTick

A lightweight subscription reset countdown app built with [CPUI](https://cpui.io) (Rust CPU-rendered immediate-mode UI), shipping as a **macOS Universal** `.app` with **WidgetKit** widgets and an **Android** APK with native **home-screen widgets**.

Countdowns are stored as absolute Unix wall-clock timestamps (`reset_at_ms`), so quitting the app, restarting the system, or switching timezones never resets your timers.

## Features

- **Add, edit, restart & delete accounts** — track Claude, ChatGPT, Codex, Cursor, or any quota cycle
- **Quick presets & custom durations** — `1h`, `3h`, `5h`, `12h`, `1d`, `7d`, `30d` or custom `Days / Hours / Minutes`
- **Wall-clock persistence** — atomic writes to `accounts.json`, survives app restarts and device reboots
- **One-click rename without resetting** — edit mode lets you toggle whether to overwrite the running timer
- **Undo delete** — 8-second inline undo banner when removing an account
- **Live urgency indicators** — `Counting` (indigo), `Soon` (≤ 30 min, amber), `Ready` (emerald)
- **Light / Dark / Auto theme** — follows system appearance by default, toggleable in the header
- **Bilingual UI** — automatically switches between Simplified Chinese and English from system locale
- **Native widgets on both platforms**:
  - **macOS WidgetKit**: Small (soonest account) & Medium (top 3 accounts) with live `Text(timerInterval:countsDown:)` and timeline boundary transitions
  - **Android AppWidgets**: Compact (2×2) & List (4×2, top 3 accounts) with native `Chronometer` countdowns, light/dark colors, boot/time-change receivers, and inexact boundary alarms

## Project Layout

```text
src/
  main.rs                 Desktop entry point
  lib.rs                  Android entry point (`android_main`) & shared crate
  app.rs                  CPUI immediate-mode UI
  model.rs                Account model, sorting, wall-clock formatting & unit tests
  store.rs                Atomic JSON persistence & native widget reload bridges
  i18n.rs                 zh-CN / en strings
macos/
  build.sh                Builds macOS Universal `.app` (arm64 + x86_64) + WidgetKit `.appex`
  bridge/WidgetBridge.swift
  widget/ResetTickWidget.swift
  Info.plist
  widget/Info.plist
  widget/ResetTickWidget.entitlements
android/
  app/build.gradle.kts    Compiles Rust via NDK directly (no `cargo-ndk` required)
  app/src/main/java/...   `WidgetBridge`, `WidgetData`, Compact & List `AppWidgetProvider`s
  app/src/main/res/...    Light/dark widget layouts, drawables, strings, launcher icon
scripts/
  generate-icons.swift    Generates macOS (1024×1024) & Android (192×192) PNG icons
```

## Shared Data Format (`accounts.json`)

- **macOS**:
  - App Group container (`~/Library/Group Containers/group.io.github.lucaslus.resettick/accounts.json`) when signed with an Apple Developer Team & App Group entitlement
  - Otherwise `~/Library/Application Support/ResetTick/accounts.json` (read by the sandboxed WidgetKit extension via `com.apple.security.temporary-exception.files.home-relative-path.read-only`)
- **Android**: `<app files dir>/accounts.json`

```json
{
  "version": 1,
  "updated_at_ms": 1766568000000,
  "appearance": "system",
  "accounts": [
    {
      "id": "19b51633700-0",
      "name": "Claude Pro",
      "reset_at_ms": 1766586000000,
      "cycle_secs": 18000,
      "created_at_ms": 1766568000000
    }
  ]
}
```

## Build

### Prerequisites

- Rust 1.89+ (`rustup target add aarch64-apple-darwin x86_64-apple-darwin aarch64-linux-android x86_64-linux-android`)
- For macOS: Xcode / Swift 6 toolchain (no XcodeGen required)
- For Android: Android SDK (API 36), NDK `28.2.13676358`, JDK 17 or 21

### Run locally (macOS / desktop)

```sh
cargo test
cargo run --release
```

### Build macOS Universal `.app` + WidgetKit extension

```sh
./macos/build.sh
# Optional archives:
MAKE_DMG=1 MAKE_ZIP=1 ./macos/build.sh
```

For Developer ID signing with an App Group:

```sh
CODESIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" \
APP_GROUP_ID="group.io.github.lucaslus.resettick" \
./macos/build.sh
```

> **Note**: Ad-hoc signed local builds register the embedded WidgetKit `.appex` cleanly via `pluginkit`, and the extension uses the real user home directory via `getpwuid` to read `~/Library/Application Support/ResetTick/accounts.json`.

### Build Android APK

```sh
# arm64-v8a device APK:
JAVA_HOME=/path/to/jdk21 ./android/gradlew -p android assembleDebug

# Multiple ABIs (e.g. physical devices + x86_64 emulator):
JAVA_HOME=/path/to/jdk21 ./android/gradlew -p android -Presettick.abis=arm64-v8a,x86_64 assembleDebug
```

Release APKs can be signed by placing `android/keystore.properties` (gitignored) with `storeFile`, `storePassword`, `keyAlias`, and `keyPassword`, then running `assembleRelease`.

## License

Apache-2.0
