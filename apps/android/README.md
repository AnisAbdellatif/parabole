# Parabole Android TV

Native Android TV / Fire TV shell over the Rust core (`crates/ffi`, UniFFI). Screens: Home shelves, Live TV, Guide, Search, Player, Sources & Settings.

```
bridge/   Android library: generated UniFFI Kotlin + libparabole_ffi.so, CoreHost, EventBus
shared/   Android library, no androidx.tv: CoreRepository, Sources/Live view models, PlaybackDriver, PlayerController, engine contract + policy (no player library)
player-exo/  ExoPlayer engine, optional FFmpeg audio decoders (Media3)
player-mpv/  libmpv engine
player-vlc/  libVLC engine
tv/       App app.parabole.tv: Compose TV screens, theme (ui/theme), nav drawer (ui/nav), debug-only intent hooks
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
    # more debug-only hooks (package-targeted broadcasts, receiver DebugEngineReceiver):
    #   DEBUG_SET_ENGINE --es engine AUTO|EXOPLAYER|EXOPLAYER_FFMPEG|MPV|VLC
    #   DEBUG_PLAY --el id <stream id>      DEBUG_SWITCH      DEBUG_AUDIO --ei n <0-based>
    #   DEBUG_STATUS (logs engine, state, position, codec, tracks)    DEBUG_FORCE_EXO_FAIL --ez on true|false (exercises Auto's fallback)

Keys in the player: OK shows/hides the info bar, long-press OK or Menu opens quick actions, DPAD up/down or CHANNEL_UP/DOWN change channel, left opens the channel panel, digits zap, Back closes the topmost layer then the player.
Live: digits jump to a channel number, Menu or long-press OK opens channel options (favorite). Back goes Home, then exits.

## Player engines
Settings > Playback > Player engine: Auto, ExoPlayer, ExoPlayer + FFmpeg audio, mpv, VLC. Only engines present in the build are listed.
In the player, Menu > Player cycles the engine for the current stream (reopens at the same position; pinned until the next channel).

- **Auto**: ExoPlayer (with FFmpeg audio when present) first, then mpv, then VLC. One switch per channel, only on a format failure (decoder missing/failed, no playable audio), never on network errors. The engine that worked is remembered per host (hashed, in memory only) so the next channel there starts on it. A picked engine never falls back silently; the failure is shown with a "try another player" action.
- Engines are loaded by name (`ExoEngine`, `MpvProvider`, `VlcProvider`), so `:tv` compiles with any combination of the flags below. Engine-agnostic logic (policy, track id map, tick mapping, URL scrubbing) lives in `:shared` with JVM tests.
- libmpv needs API 26+ (the app's minSdk stays 23; mpv is hidden below 26). mpv and VLC share one `libc++_shared.so` (`pickFirsts`); both run in one process (checked).
- Emulators: mpv `hwdec=no`, VLC hardware decoding off, ExoPlayer prefers software codecs. Release builds on devices use MediaCodec.

| Engine | Artifact (pinned) | Licence |
|---|---|---|
| ExoPlayer | `androidx.media3:media3-exoplayer`, `-exoplayer-hls`, `-ui` 1.11.1 | Apache-2.0 |
| FFmpeg audio | media3 `decoder_ffmpeg` 1.11.1 sources + FFmpeg n6.1.7, built locally by `scripts/build-media3-ffmpeg.sh` (decoders ac3 eac3 dca truehd mlp aac mp3 mp2 flac opus vorbis alac, no `--enable-gpl`/`--enable-version3`) | Apache-2.0 glue + LGPL-2.1+ FFmpeg |
| mpv | `dev.jdtech.mpv:libmpv:1.1.0` | GPL-3.0-or-later (per its POM) |
| VLC | `org.videolan.android:libvlc-all:3.7.8` | LGPL-2.1 |

Distribution: an APK that contains libmpv is GPL-3 as a whole; the Parabole repo has no LICENSE file yet, so decide before shipping a build with mpv. LGPL libraries (libVLC, FFmpeg) must stay replaceable: they are separate `.so` files, not statically linked into the app. A lean build (below) has neither GPL nor LGPL native code.

### Gradle flags
    ./gradlew :tv:assembleDebug                                        # everything
    ./gradlew :tv:assembleDebug -PengineMpv=false                      # drop mpv
    ./gradlew :tv:assembleDebug -PengineVlc=false -PengineFfmpeg=false # ExoPlayer + mpv
    ./gradlew :tv:assembleRelease -PengineMpv=false -PengineVlc=false -PengineFfmpeg=false   # lean
    ./gradlew :tv:assembleDebug -Pminify                               # R8 on, to exercise the keep rules
The FFmpeg AAR is not committed: run `scripts/build-media3-ffmpeg.sh` once (needs NDK r30 under `~/Android/Sdk/ndk`, git, make; output in `.local/media3-ffmpeg/`, ~2.4 MB). Without it the build warns and leaves FFmpeg out.

### Historical APK sizes (unsigned release before R8 was enabled, MiB)
| Build | arm64-v8a | armeabi-v7a | x86_64 |
|---|---|---|---|
| lean (ExoPlayer only) | 18.0 | 15.9 | 18.6 |
| + FFmpeg audio | 19.6 | 17.3 | 20.2 |
| + mpv | 44.2 | 39.6 | 49.5 |
| + VLC | 63.7 | 54.9 | 72.2 |
| all engines | 90.0 | 79.1 | 103.5 |

Native libraries are stored uncompressed and page-aligned (`useLegacyPackaging = false`): `zipalign -c -P 16 -v 4` passes for every `.so` in the arm64-v8a, armeabi-v7a and x86_64 APKs (16 KB page size ready). Ship per-ABI APKs (splits are on); the universal APK is ~3x larger.

## UI notes
Compose for TV (tv-material), dark tonal surfaces, one coral accent, 5% safe margins, focus = scale + 3 dp border. Sizes in `ui/theme/Dimens.kt`, strings in `res/values/strings_*.xml`.
UI-only state lives in `:shared` view models (no androidx.tv imports); the playback clock is a separate flow so the video root never recomposes per tick.
Guide: 3 h window, Earlier/Later buttons shift it (max 24 h); programmes narrower than 72 dp are not drawn.
Debug builds prefer software video decoders (the emulator's goldfish H.264 codec fails on the first buffer); release builds do not.

## Rules
Request URLs carry Xtream credentials: never log, display or report them. Release builds keep Media3 logging off and use optimized R8 by default. Debug builds only use R8 with `-Pminify`. The keep rules (UniFFI, JNA, mpv, libVLC, FFmpeg JNI, engine providers) were previously exercised on an emulator with all four engines. Engines never log or show stream URLs: native log output (mpv, libVLC is silenced) is scrubbed of `https?://\S+` and limited to WARN+.

## Engine test matrix (emulator `parabole-tv`, arm64, software decoders)
Fixtures: `scripts/make-engine-fixtures.sh <dir>` (60 s clips: H.264+AAC/AC3/E-AC3/DTS, two-audio MKV, HLS, MPEG-2+MP2). Each cell: picture + audio device started (`dumpsys audio` shows our AudioTrack `started`).

| Fixture | ExoPlayer | Exo + FFmpeg | mpv | VLC |
|---|---|---|---|---|
| H.264 + AAC (TS) | ok | ok | ok | ok |
| H.264 + AC3 (TS) | video only | ok | ok | ok |
| H.264 + E-AC3 (TS) | video only | ok | ok | ok |
| H.264 + DTS (MKV) | video only | ok | ok | ok |
| H.264 + 2x AAC (MKV, eng/fra) | ok | ok | ok | ok |
| HLS (TS + AAC) | ok | ok | ok | ok |
| MPEG-2 + MP2 (TS) | video only | ok | ok | ok |

Per engine on the two-audio MKV: seek +20 s, pause/resume (position holds), audio-track switch both ways, Back then reopen: all pass. Auto: with `DEBUG_FORCE_EXO_FAIL` the first open fails, "Switched to mpv" toast shows, and the next channel on the same host starts on mpv. 20 zaps (3 min) on Auto, mpv and VLC, and 20 engine switches in a row: no crash/ANR, no URL in logcat, PSS flat (Auto 142 to 148 MB, mpv 170 to 173 MB, VLC 164 to 171 MB; the switch run peaks at 213 MB then settles at 181 MB).
Known limit: the emulator has no AC3/E-AC3/DTS/MP2 platform decoders, so plain ExoPlayer plays those without sound; on real devices this depends on the codec list.
