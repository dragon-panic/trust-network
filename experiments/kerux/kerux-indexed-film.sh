#!/bin/sh
# Constant-rate MPEG-2 makes the fixture reliably larger than the 16 MiB archive profile limit.
set -eu
dir=${1:?usage: kerux-indexed-film.sh NEW_DIRECTORY}
mkdir "$dir"
ffmpeg -hide_banner -loglevel error -nostdin \
  -f lavfi -i testsrc2=size=320x180:rate=25 \
  -f lavfi -i sine=frequency=440:sample_rate=48000 -t 40 -threads 1 \
  -c:v mpeg2video -b:v 4M -minrate 4M -maxrate 4M -bufsize 2M \
  -flags +cgop -sc_threshold 1000000000 -g 50 -bf 0 \
  -c:a mp2 -b:a 96k -f hls -hls_time 2 -hls_list_size 0 -hls_flags independent_segments \
  -hls_segment_filename "$dir/cut-%02d.ts" "$dir/film.m3u8"
