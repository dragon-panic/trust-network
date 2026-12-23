# Seeds

Seeds keeps packet counts for four crops in the host's private guest state.
It requests no features, offers no handlers and sends no service proposals.
The host controls whether it retains that state between sessions.

## Try one edit

1. Start with empty state. Expect **Total packets 14** and buttons for Basil (10),
   Calendula (11), Kale (12) and Tomato (13).
2. Enter `kale` in **Search** (100). Only **Kale (5)** remains. The total still
   includes all four crops. **Clear search** (3) restores the list.
3. Activate Kale (12). Change **Packets** (101) to `8`. **Cancel** (2) discards
   the edit. **Save locally** (1) accepts whole numbers from 0 to 9999.
4. After saving, expect **Saved Kale**, **Kale (8)** and **Total packets 17**.
   Reopen with the same private state. The search and any unsaved edit clear.
   The saved counts remain.

## Reproduce the package

Use Linux x86-64 Rust 1.89.0 with the wasm32-unknown-unknown target, cached
[guest kit](../../../applications/guest-kit/) dependencies, Python 3 and
OpenSSL 3. From the repository root run

```sh
python3 -B tests/application-runtime/seeds/build.py
```

The script copies the kit to a temporary directory, replaces the Panels
target's source with [Seeds](lib.rs) and runs the kit's locked offline build.
It signs the component with the public test seed and compares every package
byte with [seeds.tnapp](seeds.tnapp). Anyone can sign with this seed.
Use `--update` to regenerate the fixture after a source change.
