# Migration inventory

The starting point was one `trust-internet` package with 55 Rust source files under `src/`, two executables and a cost example. Its library exposed client calls and provider implementations under the same module tree. The workspace contains 43 packages including the root SDK and the test package. The [outside client](../../tests/architecture/consumer) has its own lockfile and workspace.

## Rust imports and ownership

Use `trust_network` for the public client API. For a provider implementation, select its package explicitly in Cargo. The short names in the source come from [workspace dependency aliases](../../Cargo.toml). All paths in the first column refer to the earlier `src/` tree.

| Previous source | Current owner and entry points |
| --- | --- |
| `crypto.rs` | [Core](../../crates/trust-core) owns IDs and public credentials. [Crypto](../../crates/trust-crypto) owns wallets, statements and signature verification. |
| `cost.rs`, `store.rs`, `store/projection.rs` | [Metrics](../../crates/trust-metrics) and [store](../../crates/trust-store) own counters, streams and snapshots. |
| `identity.rs`, `operators/directory.rs` | [Identity](../../services/identity) associates keys. [Directory](../../services/directory) selects locators. [Client](../../crates/trust-client) verifies responses. [Host](../../services/service-host/src/directory_host.rs) processes operator decisions. |
| `circuit.rs`, `transport.rs`, `operators/pipe.rs` | [Protocol](../../crates/trust-protocol) owns the signed introduction. [Transport](../../crates/trust-transport) carries it. [Circuit](../../services/circuit) checks permissions. [Service Host](../../services/service-host) selects the hosted endpoint. |
| `lab.rs` | [Lab](../../tools/trust-lab) creates local installations. [Service Host](../../services/service-host) opens existing ones. [Calculator](../../services/calculator) owns addition. |
| `orders.rs`, `standing.rs`, `collection.rs` | [Order contracts](../../crates/trust-orders), [runner](../../services/file-inspection), [standing instructions](../../services/standing) and [collection](../../services/collection). |
| `payment.rs`, `payment/budget.rs`, `clearing.rs` | [Funding contracts](../../crates/trust-payment-contracts), [payment](../../services/payment), [arbitration](../../services/arbitration) and [clearing](../../services/clearing). |
| `optional.rs` | [Discovery](../../services/discovery), [relay](../../services/relay), [insurance](../../services/insurance) and [reputation](../../services/reputation). |
| `archive.rs`, `audit.rs`, `archive_client.rs` | [Inventory contracts](../../crates/trust-archive-contracts), [bounded objects](../../capabilities/encrypted-objects), [archive](../../services/archive), [audit](../../services/audit) and [transfer client](../../capabilities/transfer/src/archive_client.rs). |
| `cas/`, `swarm/` | [Indexed objects](../../capabilities/content-addressing), [custody terms](../../crates/trust-custody), [record Directory](../../services/record-directory) and [swarm](../../capabilities/swarm). The Directory owns peer routing. The swarm coordinates household purchases. |
| `screening/`, `media/meter.rs` | [Metered contracts](../../capabilities/metered-delivery), [metering service](../../services/metering), [key desk](../../services/keydesk) and [transfer handlers](../../capabilities/transfer/src/meter.rs). The [WebM capability](../../capabilities/webm) owns output recovery. The [household comparison](../../tests/src/household.rs) runs in tests. |
| `sharing.rs`, `reader.rs`, `replica.rs` | [File application](../../tools/trust-share) owns the ticket, outbox, receipt and replica choices. [Transfer](../../capabilities/transfer) owns shared requests and reader channels. |
| `media/`, `operators/`, `bin/kerux.rs` | [WebM](../../capabilities/webm) verifies editions. [Delivery](../../capabilities/media-delivery) handles supplier changes and accounting. The original catalog is a [service fixture](../../tests/fixtures). [Swarm membership](../../capabilities/swarm/src/membership.rs) validates continuing access and [decision dispatch](../../capabilities/swarm/src/decisions.rs) routes funding, delivery and access requests. |
| `main.rs`, `cas_cli.rs`, `swarm_cli.rs` | [CLI](../../tools/trust-cli) retains the `trust-share` executable and delegates to the application, capabilities and provisioning tool. |

## Commands, scenarios and fixtures

`cargo build --release --locked` builds `target/release/trust-share`, plus `trust-calculator` for a single streamed query. Select the executable explicitly when using Cargo, for example `cargo run --bin trust-share -- --help`. The original `cargo run --example screening_cost` now resolves to [trust-bench](../../tools/trust-bench).

The [15 feature files](../../features) moved under network, services and applications. The acceptance runner starts in the repository root and discovers them recursively. Use the new relative path when selecting a single feature. The [two archive regressions](../../tests/integration) still consume the same formats and the [original signed vectors](../../interop/vectors.json). The [Python implementation](../../interop) remains separate from Cargo.

The [experiment index](../../experiments) links to the relocated drivers. Previous measurement files remain baseline observations. A new run must use its own private work directory. Only public summaries belong in this tree.

## Data compatibility

With both releases on hand, run `tests/architecture/compatibility.sh OLD_BIN_DIR NEW_BIN_DIR` from the repository root. Each directory must contain `trust-share`. The script compares command help and exchanges a 45 KiB publication, receipt and journal across versions in each direction. It retries pickup and checks that the ledger and job status stay unchanged.

There is no database conversion. The old and new versions use the same credential encoding, signed field order, schema constants, ledger events, stream paths and projection identities. [Two-way compatibility](../../tests/architecture/compatibility.sh) exercises publication, cross-version pickup, offline receipt verification, reopening and retry. The isolated exit trial separately checks the money against the retained signed observations and rebuilds projections from owner-local events.

## Participant agent and context storage

The client keeps groups, schema defaults and bookmarks in one atomically replaced `preferences` file alongside service pins and favorites in each pinned context. Older separate files are ignored. Review saved addresses and recreate the desired entries with `tn group`, `tn default` and `tn bookmark`. Export selected categories using [the participant guide](../applications/tn.md#export-selected-context-preferences).

Stop the agent and back up the private home, original passphrase and policy. The [signing agent](../applications/signing-agent.md) reads an encrypted version 1 wallet map as an inventory with no application bindings. It reads version 2 as keys and bindings with no private collections. Unlocking alone leaves the file untouched. The next successful update, including a passphrase change, writes version 5 with the wallet map, application bindings, versioned collection keys, transfer ledger and independently protected password keyrings together. Version 4 opens without password keyrings. Version 3 snapshots open with an empty transfer ledger. An older agent cannot open that snapshot. Preserve external signer configuration separately. Never initialize over an unreadable vault.

Give each explicit policy entry a unique local `name`. Set `manager: true` only for the trusted management executable. A `list` rule alone no longer grants inventory access. Ordinary clients should replace named key selection and direct pinned signing with `Agent::persona`. Either bind the program through `tn program --network NAME bind PROGRAM PERSONA` for each pinned authority or set `interactive: true` for participant selection. The default policy still enables the sibling `tn` manager. Check the [complete policy](../applications/signing-agent.md#specify-applications-and-targets) and review restored bindings before launching clients.

An earlier context string and directories named only by aliases carry no subject or issuer evidence. Select explicitly with `tn persona use NAME --network NETWORK` after checking the agent and attachment. Run `tn collections` again. Recreate bookmarks, groups and defaults after checking each address. The client ignores the unverified directories. Keep existing rotation intents for safe retries. No network record or signature needs conversion.

A private collection alias without `retired_to` remains active. Verified rollover sets this local field to the replacement GUID. Existing signed records and IDS journals keep their original addresses. A password export uses a separate [versioned format](../protocols/private-collections.md#password-vault-files) independent of the local agent snapshot.

A received private collection alias can have a null writer until first sync. An existing writer credential continues to identify the last verified reader or owner. A new sync checks current recognition and placement.

## Application releases

[ADR 0086](../decisions/0086-application-releases.md) changes the WIT package to `tn:host@1.0.0`, the signing domain to `tn-application-v1` followed by a zero byte and the contents of signed declarations. Rebuild the guest, sign it again and review the complete package digest. Keep an old installation and its original profile available to recover drafts. Start the new [participant installation](../applications/application-releases.md) with a fresh profile. A matching title gives the new package no permission to open the old profile.

Move native preferences and signing bindings in scripts from `tn app` to `tn program`. The stored native program names and the `apps` category in preference exports retain their meanings. The new `tn app` commands manage participant installations. Replace trial catalog entries with [publication references](../protocols/application-releases.md#public-addresses-and-records). A reference to a kit cannot stand in for a signed bundle.

## System Manager

[System Manager](../applications/managers.md) runs in the host. A fresh installation needs no management packages. To upgrade an existing `tn:host@1.0.0` desktop, close its sessions, back up the profile and set `bin` to the installation directory. Use the [operator release controls](../../runtime/tn-app/linux/README.md#release-admission) as the installation owner.

Check `"$bin/admissions.json"` for the following names and **complete package** digests. For each installed file, compare the top-level `sha256` from `"$bin/tn-app" releases inspect "$bin/packages/FILE"` with the inventory and this table. The nested declaration digest covers only the component.

| Operator name | File | Signed package SHA-256 |
| --- | --- | --- |
| Applications | `applications.tnapp` | `7e81081dffe4af36419053ce16a2bc4b1e13ae03b3c2fd54eb3f9206c726aaa7` |
| NetworkManager | `networkmanager.tnapp` | `7d79b506ab0089dabd3e2e34ad02136ac989745a30beed22ab25662a569f226d` |

Run **only the matching line** for each retired release. Removal acts by name and deletes the operator approval and the installed file. Leave an unrelated same-name package alone. If an approval matches and its file is already missing, the same command drops that approval.

```sh
"$bin/tn-app" releases remove Applications
"$bin/tn-app" releases remove NetworkManager
```

Remove explicit launcher arguments for these two packages and `--shortcut Observer`. The built-in **Applications** shortcut still opens the catalogue. Keep the separate [Observe snapshot fixture](../architecture/host-interface.md#offline-snapshot-fixture) if you use it.

Start the updated desktop with the same profile. In each network and persona the [sidebar migration](../decisions/0108-system-manager.md) replaces the first retired release or Observer with System Manager, drops duplicates and keeps the other pins in order. If you removed all three, the saved sidebar stays that way. Use **F10 → System Manager** or add it in **Organize sidebar**. Check the order after restarting. No approval from a guest transfers to the host.
