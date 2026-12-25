#!/bin/sh
# Offline checks for the optional graphics workspace. Run from the repository root.
set -eu
g=experiments/graphics
t=target/graphics
view=guest-kit/compat/a2ui/graphics/map.json
trial=$t/release/trial
mkdir -p "$t"
cargo test --release --locked --offline --manifest-path "$g/Cargo.toml" --target-dir "$t"
cargo build --release --locked --offline --manifest-path "$g/Cargo.toml" --target-dir "$t"
sh "$g/kit/build.sh" "$g/valley.rs" -o "$t/valley.wasm"
sh "$g/kit/build.sh" "$g/chart/chart.rs" -o "$t/chart.wasm"
"$trial" sign "$g/valley.json" "$view" "$t/valley.wasm" "$g/mill.rgba" "$t/valley.pkg"
"$trial" sign "$g/chart/options.json" "$g/chart/view.json" "$t/chart.wasm" "$g/chart/asset.rgba" "$t/chart.pkg"
"$trial" sign "$g/static.json" "$view" "$t/valley.wasm" "$g/mill.rgba" "$t/static.pkg"
echo '[[0,0,42],[3,470,285],[4,2,0],[2,32,0]]' > "$t/static.trace"
"$trial" run "$t/static.pkg" "$t/static.trace" "$t/static"
"$trial" text "$t/static.pkg"
"$g/compat/compare" "$t/static.pkg" "$t/static.trace" "$t/static.log"
for name in valley chart; do
    trace=$g/trace.json
    if [ "$name" = chart ]; then trace=$g/chart/trace.json; fi
    cmp "$t/$name.pkg" "$g/fixtures/$name.pkg"
    "$trial" run "$t/$name.pkg" "$trace" "$t/$name"
    for ext in json sha256; do cmp "$t/$name.$ext" "$g/fixtures/$name.$ext"; done
    "$g/compat/compare" "$t/$name.pkg" "$trace" "$t/$name.log"
done
"$g/compat/compare" "$t/valley.pkg" "$g/trace.json" "$t/valley.log" --recovery
cmp "$t/valley.gfx" "$g/fixtures/valley.gfx"
"$trial" text "$t/chart.pkg"
if "$trial" text "$t/valley.pkg"; then exit 1; fi
echo '[[0,0,0],[3,120,120],[4,1,0],[3,150,150]]' > "$t/port.trace"
sh "$g/kit/build.sh" "$g/kit/port.rs" -o "$t/direct.wasm"
sh "$g/kit/build.sh" "$g/kit/port.rs" --cfg sdl -o "$t/sdl.wasm"
for mode in direct sdl; do
    "$trial" sign "$g/valley.json" "$view" "$t/$mode.wasm" "$g/mill.rgba" "$t/$mode.pkg"
    "$trial" run "$t/$mode.pkg" "$t/port.trace" "$t/$mode"
done
cmp "$t/direct.log" "$t/sdl.log"
wc -c "$t/direct.wasm" "$t/sdl.wasm"
python3 -B "$g/displays/check.py" --output "$t/displays"
python3 -B "$g/assets/packages.py"
for name in river alternate club; do
    cmp "$g/fixtures/$name.pkg" "$t/$name.pkg"
done
for name in river club; do
    "$t/release/programme" "$t/$name.pkg" --view > "$t/$name.view.json"
    cmp "$g/fixtures/views/$name.json" "$t/$name.view.json"
done
