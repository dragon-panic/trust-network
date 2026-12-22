#!/bin/sh
# WebM fixture parameters are size, fps, seconds per cut, count, video and audio rates.
set -eu
exec python3 "$(dirname "$0")/kerux_webm.py" --fixture "${1:?usage: kerux-indexed-film.sh NEW_DIRECTORY [CUTS]}" 320x180 25 2 "${2:-20}" 3800k 96k
