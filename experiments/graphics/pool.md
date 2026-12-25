# Keep the watermill selected while the editor borrows memory

The [shared pool trial](../../plans/runtime-resources.md#replay-two-shortages) starts with 768 MiB available after host reserves. The valley has 192 MiB protected for the world and 256 MiB on loan for a picture cache. That leaves 320 MiB. The editor wants 512 MiB. The host must recover 192 MiB before it can say yes.

Run the [memory replay](src/bin/pool.rs) from the checkout root with the [offline graphics dependencies](README.md#build-and-check). It uses the checked-in signed fixture. The two tests also run under [check.sh](check.sh).

```sh
g=experiments/graphics
t=target/graphics
cargo test --locked --offline --release --manifest-path "$g/Cargo.toml" --target-dir "$t" --bin pool
cargo build --locked --offline --release --manifest-path "$g/Cargo.toml" --target-dir "$t" --bin pool
"$t/release/pool" > "$t/pool.json"
cmp "$t/pool.json" "$g/results/pool.json"
```

One host serializes the requests in a fixed byte array. Each **synthetic MiB** occupies 5,625 bytes, so the 256 MiB cache holds the 800 × 450 RGBA image exactly. The protected region holds the 28 actual world bytes and padding. The host discards only the permitted suffix of the cache and recomputes the available space before granting a whole editor mode. A synthetic editor overwrites every byte it receives.

| Cache available to reclaim (MiB) | Editor accepts smaller mode | Returned (MiB) | Editor grant (MiB) | Cache retained (MiB) | Bytes to refill |
| ---: | --- | ---: | ---: | ---: | ---: |
| 256 | Yes | 192 | 512 | 64 | 1,080,000 |
| 128 | Yes | 128 | 448 | 128 | 720,000 |
| 128 | No | 128 | 0 | 128 | 720,000 |
| 0 | Yes | 0 | 0 | 256 | 0 |

In all four [recorded cases](results/pool.json), a fresh instance of the [valley](valley.rs) redrew the paused map from the protected bytes while the editor held its grant. The trial checked the state, selection 2, full picture hash and every retained cache byte. After release or refusal the host filled only the missing suffix from the redraw. The picture matched the original. All four remaining [events](trace.json) then produced the same state bytes and image hashes as uninterrupted play.

This tests when capacity changes hands inside one host. The renderer still paints a full picture. Its working buffer, Wasmtime and the reference run sit outside the array. The trial measures neither operating system memory recovery nor coordination between desktop processes.
