#!/bin/sh
# WebM fixture parameters are size, fps, seconds per cut, count, video and audio rates.
set -eu
exec python3 "$(dirname "$0")/kerux_webm.py" --fixture "${1:?usage: kerux-programme.sh NEW_DIRECTORY}" 128x96 5 10 60 75k 32k
