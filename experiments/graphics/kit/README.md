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

Supply the exact [map form shape](../../../guest-kit/compat/a2ui/graphics/map.json) with your own IDs, labels, dimensions, accessible description and ordered pairs of button and text nodes. Supply one raw row-major straight RGBA8 asset up to 256 × 256. Provide options like `{"required":[],"optional":["drawing/1"],"width":1,"height":1}` with the asset dimensions. Require drawing/1 if the list cannot stand alone. Require ticks/1 for animation. sound/1 and gamepad/1 denote the host's synthetic mixer and mapped controls. Use [resource turns](#resource-turns) for additional assets. No acceleration, fonts, scripts, filesystem, device or window APIs. Use the form for readable text.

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

## Resource turns

The [river example](../river/) requires `resources/1`. Include [resource.rs](resource.rs) alongside draw.rs. Export `resource(len:u32)->*mut u8` and call `resource::turn(len, turn)` with your event handler. No imports or outstanding guest calls. The host writes one event at `buffer()`, calls the export and reads one request from the returned pointer. Service work takes place between calls. Use little-endian u32 integers, UTF-8 without a terminator and the following bytes. The limit includes the event tag.

| Event tag | Remaining bytes in the event, at most 1,025 bytes in all |
| --- | --- |
| 0 | Start. Empty for installed assets, otherwise a host-approved exact qualified IDS address |
| 1 or 2 | Next data chunk, 1 to 1,024 bytes. Tag 2 marks the final chunk |
| 3 | One nonzero u32 texture handle |
| 4 or 5 | Refused or cancelled, no body |

A request starts with a u32 body length from 5 to 517. The body contains a one-byte tag, u32 offset and up to 512 bytes of name or exact address. Tag 1 requests data at that byte offset. Tag 2 requests a texture at offset zero. Tags 3 and 4 report Ready and Failed with zero offset and no name. A guest receiving the first 1,024 bytes of the valley requests offset 1,024 on its next turn. The host accepts one pending request, up to 32 turns in this example and one 8 × 8 RGBA8 sprite. The game interprets its own map. The [broker](../src/resources.rs) checks the requested operation, grant and exact edition before returning a chunk or texture. Both routes use the approved assets listed by this trial. A resource name is never an operating system path.

## Media turns

See the [signed examples](../assets/packages.py) and [guest handler](media.rs). A signed options record can add up to four media descriptions in slot order. Each gives the feature, reviewed file name, SHA-256, accessible alternative and up to 32 ordered caption cues with millisecond start times. Declare each feature as required or optional. Check required features before starting the guest. A refusal leaves the alternative available. The [export](../src/media.rs) carries the drawing form and only feature, alternative and captions per slot. A replay has no slot binding.

| Feature | Trial format |
| --- | --- |
| `image-png/1` | One PNG image, 192 × 192 in these packages |
| `audio-opus/1` | Ogg Opus, one mono 48 kHz track up to eight seconds |
| `video-webm/1` | Four-second WebM, AV1 320 × 180 at 25 fps with Opus |
| `cue-opus/1` | Same audio-only profile, at most 100 ms |
| `reserve-review/1` | Allow the separate reservation button to request a local review |

Export `media(event:u32,slot:u32,handle:u32)->u32`. Number slots from 1. On activation (0) request a handle (return 1). On grant (1) receive a fresh nonzero handle and request presentation (return 2). Refusal (2), started (3), paused (4), ended (5), lost (6) and stopped (7) return 0. Events 3 through 7 carry the current handle. End, loss and stop invalidate it. Event 8 on slot zero can request reservation review (return 3). Use zero for an absent handle. Return 255 for stale or unexpected input. No event orders delivery or commits a purchase. The [comparison trace](../browser/linux.json) records slot, event and response. Keep handles out of exports and saves.
