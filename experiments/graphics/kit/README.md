# Offline drawing kit

Use this kit only with reviewed synthetic inputs. It defines a disposable core Wasm profile. Production Trust Network packages use the separate [component kit](../../../guest-kit/). The trial signature uses a **public test seed** (32 bytes of 42), never a publisher key.

From the repository root, use an import-free Rust 2024 cdylib with `#![no_std]`. Include [draw.rs](draw.rs) as a module via `#[path="../kit/draw.rs"] mod draw;` from your own sibling directory. Build the host with [the experiment instructions](../README.md#build-and-check) and run these commands with your file names. Set RUSTC_WASM to a compiler with wasm32-unknown-unknown installed if your pinned toolchain lives elsewhere.

```sh
g=experiments/graphics
t=target/graphics
mkdir -p "$t"
sh "$g/kit/build.sh" "$g/valley.rs" -o "$t/valley.wasm"
"$t/release/trial" sign "$g/valley.json" guest-kit/compat/a2ui/graphics/map.json "$t/valley.wasm" "$g/mill.rgba" "$t/valley.pkg"
"$t/release/trial" run "$t/valley.pkg" "$g/trace.json" "$t/valley"
```

Supply the exact [map form shape](../../../guest-kit/compat/a2ui/graphics/map.json) with your own IDs, labels, dimensions, accessible description and ordered pairs of button and text nodes. Supply one raw row-major straight RGBA8 asset up to 256 × 256. Provide options like `{"required":[],"optional":["drawing/1"],"width":1,"height":1}` with the asset dimensions. Require drawing/1 if the list cannot stand alone. Require ticks/1 for animation. sound/1 and gamepad/1 denote the host's synthetic mixer and mapped controls. No acceleration, external resources, fonts, scripts, filesystem, device or window APIs. Use the form for readable text.

Export two functions with `#[unsafe(no_mangle)] pub extern "C"`.

* `step(kind:u32,a:i32,b:i32,handle:u32)->*mut u8` updates your world, calls `draw::Canvas::begin(&state,0xRRGGBBAA)`, draws and returns `canvas.finish()`. Use only the supplied asset handle. Save at most 16 KiB of versioned state, excluding handles. First call is init. Input trace JSON is a list of [kind,a,b]. Use 0 for init (population, seed), 1 for ticks (count,0), 2 for pan (delta,0), 3 for pointer (logical x,y), 4 for activation (one-based list index,0), 5 for pause, 6 for redraw. Hit testing belongs to the guest. Ignore unused inputs.
* `restore(len:u32)` reads a previously emitted state with `draw::restored::<N>(len)`, verifies it and replaces the world. The kit exports `buffer()->*mut u8`. The host writes state there before restore. Memory is single-threaded, no reentry.

## Replay contract

Little-endian u32 state length, u32 batch length, state, batch at step's result pointer. Batch begins with ASCII GFX1 and u32 remaining byte count. Max 65,536 bytes including header, 4,096 commands, eight clip levels, eight million units of work. Charge clear and filled rectangles by area before clipping, lines by longest axis plus one, stack changes one. Each command starts with one byte. Coordinates use integral finite f32 between −4096 and 4096. Origin upper left, positive y down. Half-open rectangles x,y,width,height have positive extents. Trial logical size up to 1280 × 720. Paint in order.

| Opcode | Fields |
| --- | --- |
| 0 | RGBA bytes, opaque clear required once at start |
| 1 | rectangle, RGBA |
| 2 | destination rectangle, u32 image handle, u8 horizontal flip (0 or 1) |
| 3 | rectangle, push intersection clip |
| 4 | pop clip, balance before end |
| 5 | x,y,u,v, RGBA for one inclusive Bresenham segment |

Normalized JSON recording keys are width, height, view, images and commands. Each image has id, width, height, rgba byte array. Each command is an array starting with "clear", "rect", "sprite", "clip", "pop" or "line", with fields as above except sprite has id **before** rectangle and flip is Boolean. Colors are arrays of four bytes. Sample nearest texel at destination pixel center (floor, then mirror index for flip). Blend each source RGB channel as floor((src × alpha + dst × (255 − alpha) + 127) / 255). Output remains opaque. Compare raw RGBA in row order with the .sha256 beside a recording. The recording is a local display diagnostic. Only the description under view can be exported as a form.
