# Parabole Android FFI & Media3 Spike

Throwaway app proving UniFFI Rust calls and Media3 HLS / raw MPEG-TS playback on Android.

- Build (runs `scripts/build-android-ffi.sh` + `scripts/gen-bindings.sh` automatically):
  `cd apps/android && ./gradlew :app:assembleDebug`
- Install & run default HLS stream:
  `adb install -r app/build/outputs/apk/debug/app-debug.apk`
  `adb shell am start -S -n app.parabole.spike/.MainActivity`
- Run raw MPEG-TS over host HTTP (`10.0.2.2`, grant local network permission on API 37+):
  `adb shell pm grant app.parabole.spike android.permission.ACCESS_LOCAL_NETWORK`
  `adb shell am start -S -n app.parabole.spike/.MainActivity --es media_url http://10.0.2.2:8099/test.ts --es media_label raw-ts`
- Inspect results: `adb logcat -s SPIKE`
