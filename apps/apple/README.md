# Parabole Apple TV (`ParaboleTV` + `ParaboleKit`)

Native tvOS shell built on top of the Rust `parabole-ffi` UniFFI bridge.

## Prerequisites

- Xcode 27+ (Swift 6) with the tvOS simulator runtime installed
- `xcodegen` (`brew install xcodegen`)
- Rust stable (`aarch64-apple-darwin`, `aarch64-apple-ios`, `aarch64-apple-ios-sim`) + nightly (`rust-src` component for `aarch64-apple-tvos` / `aarch64-apple-tvos-sim`)

## Build & Test

Build the Rust static libraries (macOS host + iOS + tvOS), generate Swift bindings into `ParaboleKit/Sources/ParaboleFFIBindings/`, assemble `ParaboleFFI.xcframework`, generate `ParaboleTV.xcodeproj`, and build for the tvOS Simulator in one command:

```bash
scripts/build-apple.sh && scripts/gen-bindings.sh && scripts/make-xcframework.sh && (cd apps/apple && xcodegen && xcodebuild -project ParaboleTV.xcodeproj -scheme ParaboleTV -destination 'generic/platform=tvOS Simulator' -derivedDataPath /tmp/apple-shell/dd build)
```

Run `ParaboleKit` unit tests on the macOS host slice (no simulator required):

```bash
cd apps/apple/ParaboleKit && swift test
```

## Notes

- Generated bindings (`ParaboleKit/Sources/ParaboleFFIBindings/`), `ParaboleFFI.xcframework/`, `.build/`, and `ParaboleTV.xcodeproj` are gitignored build outputs.
- `AVPlayerEngine` plays HLS streams; raw MPEG-TS and MKV streams fail with `-11850`/`-12939` and surface `"This stream format needs the MPV engine (not available yet)"` until MPVKit is integrated.
- `Info.plist` enables `NSAllowsArbitraryLoads` because IPTV panels are predominantly plain HTTP (to be revisited for App Store review).
