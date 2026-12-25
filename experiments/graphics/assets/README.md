# Reviewed media for Millford

The [package builder](packages.py) hashes the checked-in files. The [core check](../check.sh) reproduces the signed packages from them. Keep the original files when comparing hosts.

- [Wheat inventory](photo.png) is a synthetic photograph made with the built-in image generator and scaled to a 192 × 192 PNG with FFmpeg. The prompt follows below.
- [Music](music.opus) uses eight seconds of the project's [original River Trio instrumental](../../../site/README.md). [The interview](interview.opus) uses eSpeak NG to read two lines of fictional dialogue. [The mill cue](cue.opus) is 90 ms of filtered brown noise with seed 42.
- [The short film](film.webm) is the [existing projection test](../../../tests/media/short.sh). The moving pattern and tone make it easy to compare decoded pictures and samples.

To regenerate the sound and film in `target/graphics/encoded/`, run `sh experiments/graphics/assets/prepare.sh` from the checkout root with eSpeak NG and the [FFmpeg prerequisites](../../../CONTRIBUTING.md#prepare-the-workspace). Compare the output against these files before rebuilding any fixture. Different encoder versions can produce different bytes.

## Image prompt

A square inventory photograph for a settlement game. An open burlap sack of golden wheat kernels on a worn oak table in a sunlit watermill. A small wooden scoop rests in the wheat. Quiet morning light, tactile details, convincing natural materials. One clear subject legible as a tiny thumbnail. No people, lettering, labels, symbols or watermarks.
