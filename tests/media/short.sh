#!/bin/sh
# WebM fixture parameters are size, fps, seconds per cut, count, video and audio rates.
set -eu
exec python3 "$(dirname "$0")/webm.py" --fixture "${1:?usage: short.sh NEW_DIRECTORY}" 320x180 25 1 4 1100k 96k
