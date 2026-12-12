#!/bin/sh
# A ten-minute audiovisual programme within the reference edition's size limit.
set -eu
dir=${1:?usage: kerux-programme.sh NEW_DIRECTORY}
mkdir "$dir"
ffmpeg -hide_banner -loglevel error -nostdin -f lavfi -i testsrc2=size=128x96:rate=5 \
  -f lavfi -i sine=frequency=440:sample_rate=32000 -t 600 -threads 1 \
  -c:v mpeg2video -b:v 75k -flags +cgop -sc_threshold 1000000000 -g 10 -bf 0 \
  -c:a mp2 -b:a 32k -f hls -hls_time 10 -hls_list_size 0 -hls_flags independent_segments \
  -hls_segment_filename "$dir/cut-%02d.ts" "$dir/film.m3u8"
