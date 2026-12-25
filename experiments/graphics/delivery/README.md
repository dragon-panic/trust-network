# Deliver a game through IDS and Archive

Jo receives an exact link. Lee follows the curator's signed recommendation. Opening either link still requires a grant for each item. The author signs the release, the catalog and each pack. The curator signs only the recommendation.

## Run the comparison

Use the [graphics prerequisites](../README.md#build-and-check) and the [workspace libraries](../../../GETTING_STARTED.md#build-on-linux). From the checkout root run

```sh
g=experiments/graphics
d=$g/delivery/Cargo.toml
t=target/graphics-delivery
cargo test --locked --offline --manifest-path "$d" --target-dir "$t"
cargo test --locked --offline --release --manifest-path "$g/Cargo.toml" --target-dir target/graphics --lib offline
python3 -B "$g/distribution.py"
sh "$g/delivery/full.sh"
```

Use `python3 -B experiments/graphics/distribution.py --choose` to answer **Download for offline play** for each reader. Decline for Jo and accept for Lee. Both recover their opening save. Only Lee receives the later files. The unattended check accepts for both.

The [driver](../distribution.py) creates a disposable publisher directory with the signed [River game](../river/), opening valley, mill sprite and four media assets. A second chapter turns grass into wheat fields. The host separately checks the package signature and its 2 MiB limit before starting the guest.

The JSON report under `delivery` gives both readers' exact release, package and catalog addresses. Compare `package_sha256` and `catalog_sha256` within one run. Each run creates fresh wallets, encrypted objects and IDS revisions, so addresses and catalog digests change. The fixture above delivered 23,279 opening payload bytes per reader in 33,080 bytes of Archive objects. The later packs contained 797,152 bytes. Archive counts include encrypted blocks and Merkle nodes. They exclude IDS records, the direct map read, circuit overhead and publication uploads. Each reader reused one cached chapter root and accepted zero credits in delivery charges.

## What the trial checks

The [lab](src/lab.rs) uses the repository's directory, signed circuits, IDS and Archive services in one process with temporary journals. The lab controls all keys. The roles model separate participants, devices and suppliers. There are no network sockets, physical device transfers or live balances.

- The `trial/game/1` document gives the complete package digest and size. Its `package` and `assets` relations bind the exact package and `trial/assets/1` document. This experimental release wraps a [graphics package](../src/package.rs). The installed host's [release protocol](../../../docs/protocols/application-releases.md) stays unchanged.
- The catalog maps logical paths to exact qualified IDS addresses, digests, byte sizes, formats and offline promises. Each relation points to a signed `trial/pack/1` Merkle edition. Each pack has its own hour-long retention order at each supplier. The author deposits the same encrypted objects with both. Jo separately seeds a copy of the opening map on a third Archive representing her other device. Lee reads the map from that device.
- The [reader](src/main.rs) checks the exact IDS revision before obtaining reader material or using the block cache. A separate supplier choice permits disclosure of block hashes. The Archive client checks the signed quote and accepts only zero-price dispatches. The trial interrupts the chapter after its root arrives, changes supplier, then reuses that root. Only a complete verified payload reaches the output directory. Tests also substitute a block and withdraw an IDS grant after warming the cache.

## Hand off to the host

To run only the delivery command, supply a fresh directory like the driver's with `game.pkg`, `valley.bin`, `mill.rgba` and `chapter.bin`. The command accepts `film.webm`, `music.opus`, `photo.png` and `cue.opus` independently. Each input must contain 1 byte to 16 MiB. Run `target/graphics-delivery/debug/graphics-delivery DIR` to write verified copies under `DIR/jo` and `DIR/lee` and print the delivery report without running the game.

With `--interactive DIR`, stdout emits one JSON line containing `reader` and `details` once the opening files are ready. The host returns the exact valley address on stdin. A fresh direct IDS read writes `network.bin` and emits a `ready` line. Sending `download` permits transfer of the remaining packs. Sending `skip` keeps only the opening files. Repeat for Lee, then read the combined report. Each reply ends in a newline. Neither the control pipe nor the reader's credentials enter Wasm.

The [offline host](../src/offline.rs) takes the trusted reader's details and rechecks the staged package and catalog. Before activation it checks the format and offline promise for every pack and matches each offered media digest to the signed game. Omitted optional media leave the opening valley playable. Its encrypted cache pins the complete opening set before committing the selection. Saves are scoped by local installation, network credential, persona and exact release. A separate download commits the additional packs together. The regression restores the prior opening set, simulates full storage with a zero-byte quota, retries and offloads the game. A second application's own map pin survives eviction. The rollback covers a change of offline packs within one release.

The [Linux playback comparison](../media/) keeps Jo’s installation until the end of the run. It discards the staging files and presents media through new reads of Jo’s encrypted pins. The `river_pins` digests in the [playback report](../media/results.json) match the game assets in the [delivery report](../results/distribution.json).

[The separate full-disk check](full.sh) uses the [storage test runner pattern](../../../tests/sandbox/retention-full.sh). It needs Linux user namespaces and Bubblewrap. The test passed on a private 256 KiB tmpfs. The chapter download failed with `ENOSPC`. The host reopened the prior selection and save while the volume was still full. The chapter remained unavailable until the test released space and retried. Ordinary Rust tests skip this case.

For a [decoder delivery](../media/), use `--extension FILE OUTPUT` in place of the trial directory. This publishes a separate `trial/decoder/1` edition, reads it through Archive and writes a new private file without execute permission. The output must be absent. The helper reports the verified address, byte count and SHA-256. Installation approval and decoder execution stay with the caller.
