#!/bin/sh
# WebM fixture parameters are size, fps, seconds per cut, count, video and audio rates.
set -eu
exec python3 "$(dirname "$0")/webm.py" --fixture "${1:?usage: programme.sh NEW_DIRECTORY}" 128x96 5 10 60 75k 32k
