# Two encodings of the same valley

Build [the guest](river.rs) twice with the [drawing kit](../kit/) and its resource helper. From the checkout root, with the [Wasm compiler](../README.md#build-and-check) available, run

```sh
sh experiments/graphics/river/build.sh
```

Use the [map form](../../../guest-kit/compat/a2ui/graphics/map.json) and the [8 × 8 mill](../mill.rgba) in both packages. Publish the image as `images/mill.rgba` for presentation. Choose the matching data file for `maps/valley.bin`.

| Guest in `target/graphics/` | Data | Format | Bytes |
| --- | --- | --- | ---: |
| `river.wasm` | [valley.bin](valley.bin) | MAP1 | 1,512 |
| `alternate.wasm` | [alternate.bin](alternate.bin) | RLE1 | 756 |

[The map authoring script](map.py) writes both files with `python3 -B experiments/graphics/river/map.py`. The first four bytes identify the format. The next eight are two pairs of little-endian unsigned 16-bit coordinates for the upper left corners of the ridge windmill and the watermill at the ford. MAP1 follows with a 50 × 30 grid of one-byte terrain indices in row order. RLE1 describes the same grid as pairs of run length and index, one byte each. Only the guest interprets those bytes. Try giving either build the other's map. It should fail before asking for the sprite.

Start the resource turns with an empty address to request the installed map or pass an exact IDS address. The guest requests consecutive chunks, then the texture. With 1,024-byte chunks the plain map needs two reads and the packed map needs one. A refusal or cancellation ends loading. Restart with a fresh Start event.

After Ready, send `[0,0,42]` to initialize the view. The layout comes from the map file and uses no random numbers. A click at `[3,470,285]` and the companion action `[4,2,0]` both select the watermill. Compare the state and painted pixels across installations. Sprite handles in the command bytes can differ.

The five save bytes hold version 1, selected mill (0 for neither), tick modulo 240, pause flag and camera offset plus 80. Selecting the watermill immediately after launch gives `[1,2,0,0,80]`. Keep the save scoped to the release and approved map revision. On a fresh instance, load the resources again, then restore those bytes and redraw with `[6,0,0]`. The guest draws with the newly issued texture handle.
