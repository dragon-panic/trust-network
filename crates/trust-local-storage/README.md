# Host storage

A trusted adapter opens an installation and chooses its persona, network and application scope. Each scope has encrypted private files and temporary references. The picker reads a single reviewed selection. The installation also keeps a separate cache of verified service blocks with independent offline pins.

The host must authorize a service read before consulting the cache. Neither the installation key nor this API belongs in a guest. See [sandbox storage](../../docs/decisions/0034-sandbox-storage.md).

## Pin an application for a profile

Open the shared installation's `release_scope(work.profile_id())` using the profile's own work installation. Its encrypted selections and pins are independent of the current persona. Keep drafts in persona scopes. The profile identifier stays on this device.

1. Hold the release space lock while loading the selection and reconciling pins. Pass the IDs of **all** retained releases, including rollback copies, to `Local::retain_pins`. This removes any abandoned staging pins for this profile.
2. Verify the exact IDS revision, recognition evidence and complete signed bundle. Even a content link needs that evidence. Call `Local::pin` with a fresh ID, the verified bytes and `Saved` containing the exact revision, bundle payload and evidence including reader material.
3. Commit the new selection with one `Space::save` after the pin succeeds. An interruption before this save leaves the old selection and its blocks intact. To offload, save the selection without its pin ID. Reconcile the retained IDs after the save.

`Local::evict_unpinned` clears unpinned blocks across the installation. A second profile's pin keeps shared bytes available. [The storage tests](src/lib.rs) exercise interrupted installation, quota failure, restart and offload.

Run `cargo test --locked --offline -p trust-local-storage` for selection, isolation, recovery and eviction checks.
