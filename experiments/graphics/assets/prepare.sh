#!/bin/sh
# From the checkout root. The signed fixture hashes cover these exact encodings.
set -eu
a=target/graphics/encoded
mkdir -p "$a"
t=$(mktemp -d)
trap 'rm -rf "$t"' EXIT
encode() {
    ffmpeg -v error -nostdin -y "$@" -map_metadata -1 -bitexact -c:a libopus -ar 48000 -ac 1 -b:a 64k "$a/$track.opus"
}
track=music
encode -i site/assets/bridge.mp3 -t 8
track=interview
espeak-ng -w "$t/question.wav" -s 160 'Where did you first play together? In the mill, on a Friday night.'
encode -i "$t/question.wav"
track=cue
encode -f lavfi -i 'anoisesrc=d=0.09:c=brown:r=48000:s=42,lowpass=f=800,afade=t=out:d=0.09'
sh tests/media/short.sh "$t/film"
cp "$t/film/film.webm" "$a/film.webm"
