# Parabole Android TV

Native Android TV / Fire TV shell over the Rust core (`crates/ffi`, UniFFI). First slice: Sources, Live, Player.

```
bridge/   Android library: generated UniFFI Kotlin + libparabole_ffi.so, CoreHost, EventBus
shared/   Android library, no androidx.tv: CoreRepository, Sources/Live view models, PlaybackDriver, PlayerController (Media3)
tv/       App app.parabole.tv: Compose TV screens (Sources, Live, Player), debug-only intent hooks
```

Neither the generated Kotlin nor the `.so` files are committed; Gradle builds them (`bridge/build/`).

## Build
Needs the Android SDK (platform 37.1), the NDK under `~/Android/Sdk/ndk`, `cargo-ndk` and the three Android Rust targets.

    cd apps/android
    ./gradlew :tv:assembleDebug        # cargo-ndk for 3 ABIs, host build, bindings, APKs
    ./gradlew :tv:assembleDebug -PskipRust   # reuse the existing jniLibs / bindings

APKs: `tv/build/outputs/apk/debug/tv-{arm64-v8a,armeabi-v7a,x86_64,universal}-debug.apk`.
Gradle tasks in `:bridge`: `buildRustHost`, `generateUniffiKotlin`, `buildRustAndroid`, `syncJniLibs`.
`scripts/android-host-lib.sh` is the helper behind them (it also patches a `close()` name clash in the generated Kotlin, see below).

## Test
    ./gradlew :shared:test :tv:lintDebug

`:shared` tests are plain JVM: they load the host `libparabole_ffi.dylib` through JNA
(`jna.library.path` = cargo target dir, from `scripts/android-host-lib.sh dir`) and open a real `ParaboleCore`
on a fixture M3U in a temp dir. No emulator, no Robolectric.

## Run on an emulator (headless, adb only)
    emulator -avd parabole-spike -no-window -no-audio -no-boot-anim -gpu swiftshader_indirect &
    adb install -r tv/build/outputs/apk/debug/tv-arm64-v8a-debug.apk
    adb shell pm grant app.parabole.tv android.permission.ACCESS_LOCAL_NETWORK
    adb shell am start -n app.parabole.tv/.MainActivity
    # debug builds only: add a playlist without typing
    adb shell am broadcast -a app.parabole.tv.DEBUG_ADD_SOURCE -n app.parabole.tv/.debug.DebugAddSourceReceiver \
        --es url http://10.0.2.2:8099/list.m3u --es name Test
    adb logcat -s PARABOLE            # debug builds log player state, never URLs

Keys: OK plays / toggles the overlay, DPAD up/down or CHANNEL_UP/DOWN change channel, digits zap, Menu (or long-press) toggles a favorite, Back closes overlay then player.
Debug builds prefer software video decoders (the emulator's goldfish H.264 codec fails on the first buffer); release builds do not.

## Rules
Request URLs carry Xtream credentials: never log, display or report them. Release builds keep Media3 logging off. R8 is off for now; keep rules for `uniffi.**` and JNA are already in place.
