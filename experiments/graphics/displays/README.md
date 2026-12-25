# Replay a verified picture on two displays

The [Rust host](../src/bin/trial.rs) checks the guest's binary drawing batch and exports one normalized recording. These two programs are comparison displays. Feed them only local synthetic recordings from the host. Neither display verifies a package, executes game code, approves an effect or owns live input. Keep the JSON, image bytes and controls private if they describe a private view.

From the checkout root, use Python 3, a C compiler, pkg-config and the SDL3 and json-c development libraries. The browser exercise uses the [offline launcher](../../../tests/sandbox/README.md#install-a-trusted-copy), Firefox at `/usr/bin/firefox` and FFmpeg.

```sh
python3 -B experiments/graphics/displays/check.py --output target/graphics/displays
"$HOME/.local/bin/tn-ipc-test" experiment experiments/graphics/displays/firefox.py
```

Both commands check every [recording](../fixtures/) with a `.json` suffix. Both compare the SHA-256 of the top-down RGBA bytes against the adjacent `.rgba` file if present, otherwise against the `.sha256` file. Both check that the renderer and recording stay unchanged during replay. The SDL command leaves the executable and standalone HTML previews under `target/graphics/displays`. Pass one or more host recording paths after its arguments to select specific frames. For a new browser case place a fresh synthetic JSON recording and its reference digest under `experiments/graphics/fixtures/` before running the second command. The launcher's temporary workspace hides the checkout's `target/`.

## What the checks see

[SDL](sdl.c) creates a resizable companion window on the dummy video driver with a software renderer, uploads each image once and reads pixels back before presenting. It rotates the window dimensions, checks the midpoint in logical coordinates, opens a second host window and checks that keyboard focus moves to it. After that window closes the test reports whether raising the companion restored focus.

[Canvas](canvas.js) paints the same commands in a standalone page. It puts the drawing area's accessible label and description on the canvas and builds ordinary buttons in companion action order. The [browser check](firefox.py) opens a fresh private profile with IP sockets denied. The page checks focused arrow input, Escape to the first button, rejection of unfocused input, each button's caption and action, and pointer conversion at half width. The last row of the screenshot turns green only after these checks. The driver verifies and strips that row before hashing the picture. In a preview, clicks display the logical coordinates or the button ID locally.

The reference pictures use a zero-byte tolerance for opaque fills and integer-scale pixel art. Text and focus outlines are outside the compared picture. The probes check labels and control state in the DOM. Font rasterization, speech, physical input latency, accessibility with assistive devices and a real window manager each require separate evidence. Alpha rounding, diagonal line ties and fractional sprite scaling can vary across native renderers. An exact comparison will flag any such difference.

## Valley result

On 25 December 2026, SDL 3.4.18 and Firefox 158.0.1 both matched the [software digest](../fixtures/valley.sha256) at 800 × 450. SDL fit the rotated view into 450 × 253 in a 450 × 800 window and mapped the center back to (400, 225). Its dummy window lost focus to the host. Closing the host and raising the companion left focus absent. Require a fresh focus event before resuming game input.

The Firefox probe passed all of its input and DOM checks. The browser reported an unavailable nested user namespace and missing Fontconfig defaults in the launcher. No isolation flags were changed for this test. A successful screenshot establishes pixel agreement on this picture. It says little about the text a participant sees.
