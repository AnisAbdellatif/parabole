#!/usr/bin/env bash
# Generates the engine test streams and playlist: scripts/make-engine-fixtures.sh <out dir>
# Serve <out dir> over HTTP with Range support, add <out dir>/engines.m3u (emulator host is 10.0.2.2).
set -euo pipefail
out="${1:?usage: make-engine-fixtures.sh <out dir>}"; mkdir -p "$out/engines"; cd "$out/engines"
src=(-f lavfi -i testsrc2=size=640x360:rate=25)
tone() { echo -f lavfi -i "sine=frequency=$1:sample_rate=48000"; }
enc=(-t 60 -c:v libx264 -preset veryfast -pix_fmt yuv420p -g 50)
ffmpeg -hide_banner -loglevel error -y "${src[@]}" $(tone 440) "${enc[@]}" -c:a aac -ac 2 -shortest h264_aac.ts
ffmpeg -hide_banner -loglevel error -y "${src[@]}" $(tone 660) "${enc[@]}" -c:a ac3 -ac 6 -b:a 384k -shortest h264_ac3.ts
ffmpeg -hide_banner -loglevel error -y "${src[@]}" $(tone 880) "${enc[@]}" -c:a eac3 -ac 6 -b:a 384k -shortest h264_eac3.ts
ffmpeg -hide_banner -loglevel error -y "${src[@]}" $(tone 330) "${enc[@]}" -c:a dca -strict -2 -ac 6 -b:a 768k -shortest h264_dts.mkv
ffmpeg -hide_banner -loglevel error -y "${src[@]}" $(tone 550) $(tone 770) -map 0 -map 1 -map 2 "${enc[@]}" -c:a aac \
  -metadata:s:a:0 language=eng -metadata:s:a:1 language=fra -shortest multi_audio.mkv
ffmpeg -hide_banner -loglevel error -y "${src[@]}" $(tone 440) "${enc[@]}" -c:a aac -f hls -hls_time 4 -hls_list_size 0 -hls_playlist_type vod hls.m3u8
ffmpeg -hide_banner -loglevel error -y "${src[@]}" $(tone 440) -t 60 -c:v mpeg2video -b:v 2M -pix_fmt yuv420p -g 12 -c:a mp2 -shortest mpeg2_mp2.ts
# .mkv entries are classified as movies by the core; the rest are live. Stream ids follow this order in a fresh install.
{ echo "#EXTM3U"; i=1
  for f in h264_aac.ts h264_ac3.ts h264_eac3.ts h264_dts.mkv multi_audio.mkv hls.m3u8 mpeg2_mp2.ts; do
    echo "#EXTINF:-1 tvg-id=\"e$i\" group-title=\"Engines\",EN ${f%.*}"; echo "http://10.0.2.2:8099/engines/$f"; i=$((i+1))
  done; } > ../engines.m3u
