#!/bin/sh
# Produce four independently decodable one-second segments for the media service.
set -eu
dir=${1:?usage: kerux-fixture.sh NEW_DIRECTORY}
mkdir "$dir"
ffmpeg -hide_banner -loglevel error -nostdin -f lavfi -i testsrc2=size=320x180:rate=25 \
  -f lavfi -i sine=frequency=440:sample_rate=48000 -t 4 -threads 1 \
  -c:v mpeg2video -b:v 900k -flags +cgop -sc_threshold 1000000000 -g 25 -bf 0 \
  -c:a mp2 -b:a 96k -f hls -hls_time 1 -hls_list_size 0 -hls_flags independent_segments \
  -hls_segment_filename "$dir/cut-%02d.ts" "$dir/film.m3u8"
