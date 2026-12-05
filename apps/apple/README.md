# Parabole tvOS spike (throwaway)

Proves Swift -> UniFFI Rust stub on the tvOS simulator and what AVPlayer can play.

1. `scripts/build-apple.sh && scripts/gen-bindings.sh && scripts/make-xcframework.sh` (needs rustup nightly + rust-src).
2. `cd apps/apple && xcodegen generate` (xcframework, `Generated/` and `.xcodeproj` are gitignored).
3. `xcodebuild -project ParaboleSpike.xcodeproj -scheme ParaboleSpike -destination 'generic/platform=tvOS Simulator' -derivedDataPath /tmp/spike/dd build`
4. Headless sim: `simctl create/boot/install`, then `simctl launch <udid> app.parabole.spike -url <stream>`.
5. Results: `os.Logger` subsystem `app.parabole.spike` and `Documents/spike-results.txt` in the app data container.
6. Raw TS/MKV test: ffmpeg a clip into /tmp/spike, `python3 -m http.server 8099 --bind 127.0.0.1` there, pass `-url http://127.0.0.1:8099/test.ts` (ATS exception for 127.0.0.1 is in project.yml).
7. Findings: AVPlayer plays HLS but fails raw TS and MKV (AVFoundationErrorDomain -11850 / OSStatus -12939).
