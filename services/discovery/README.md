# trust-discovery

A directory of signed service descriptions selected for discovery.

Publish the caller’s signed descriptor with `Discovery::publish(caller, expected, descriptor)`. Start at revision zero for that issuer at the selected discovery provider. Send the expected revision and the exact signed descriptor together over the issuer's authenticated circuit. Each accepted decision advances the listing revision, even when confirming the same descriptor. Keep the returned revision for the next deliberate publication.

To recover a lost reply, resend the original request. The provider verifies the current caller and signature again. The journal retains all listing decisions, so a retry returns the original revision and leaves a later listing in place. Changing the descriptor under the same revision or skipping a revision fails. Query `find` by profile for current listings. A listing grants no circuit permissions.

Run `cargo check -p trust-discovery --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/cooperation.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
