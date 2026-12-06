-keep class com.sun.jna.** { *; }
-keep class uniffi.** { *; }
# Engines are loaded by name and reach native code through JNI: keep them when R8 is switched on.
-keep class is.xyz.mpv.** { *; }
-keep class dev.jdtech.mpv.** { *; }
-keep class org.videolan.libvlc.** { *; }
-keep class androidx.media3.decoder.ffmpeg.** { *; }
-keep class app.parabole.player.mpv.MpvProvider { *; }
-keep class app.parabole.player.vlc.VlcProvider { *; }
# JNA references desktop AWT classes that Android does not have.
-dontwarn java.awt.**
