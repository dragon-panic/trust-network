# Implement the Trust Network client (`tn`)

Mira starts on a fresh machine with her wallet and a trusted network attachment. She finds her two calendars, opens a photograph, follows Jo’s rating back to it and discovers what she can do with the signed records. She can repeat the same work from a script. The client has no access to a provider's files.

**Deferred for discussion** — identity home pages, start pages, designation of a root resource and implicit navigation from a bare identity. Browsing starts at a prompt with an explicit context. Opening a resource takes an address.

This completed plan records the implementation scope. The [participant guide](../docs/applications/tn.md) and [runnable scenarios](../features/applications/tn.feature) cover each stage. See [ADRs](../docs/decisions/) for the architecture decisions.

## Boundaries and sequence

Build a participant application in `applications/tn` against the [public SDK](../src/lib.rs). Extend the SDK for capabilities another independent client would need. Keep command parsing, local preferences, display and navigation in the application. Enforce the dependency boundary in the [architecture checks](../tests/architecture/check.py), including transitive dependencies on providers, provisioning and other applications.

Follow the decisions on [workspace boundaries](../docs/decisions/0001-workspace.md), [service decisions and replay](../docs/decisions/0002-ddd-cqrs-event-sourcing.md), [authorization](../docs/decisions/0003-authorization-intent.md), [records](../docs/decisions/0004-profile-resources.md), [placement](../docs/decisions/0005-collection-resolution.md), [compatibility](../docs/decisions/0006-pre-release-compatibility.md) and [withdrawal](../docs/decisions/0007-service-revocation.md). Before changing a lasting boundary or signed contract, record the proposal, alternatives and consequences. Link any superseded decisions. Update both ends of each contract and its independent vectors together.

Use the [independent operator fixture](../tests/acceptance/resource_operators.rs) to run a network and two IDS processes. Keep the client in a separate directory. Exercise stages 1–3 together before extending the signed record format. Stage 4 supplies definitions for typed links and actions. Stage 5 supplies the addresses and navigation used in stage 6.

## 1. Identity, keys and network contexts

- [x] Add `tn identity create|import|list|show`, `tn key list|rotate`, public credential export and a private, selectable client directory. Reference wallets separately from public configuration. Protect wallet files, avoid overwriting keys and keep private material out of output and history.
- [x] Implement `network attach|list|register`, `context use|list`, `whoami` and per-command context selection. Check the trusted network pin and endpoint. Registration produces the signed application with a designated recovery signer for [operator enrollment](../docs/services/directory.md#enroll-one-subject). Report whether the network recognizes the selected credential. Attachment alone grants no membership or circuit access.
- [x] Persist the replacement wallet before submitting a rotation. Resolve the network's current credential after a lost reply. Track which key each network recognizes for the same identity.

**Prove it** — create an identity, attach to two networks, enroll through the operator, restart the CLI and rotate on just one network. Simulate a lost reply and verify both contexts still work. Reject a mismatched pin. Check output, file permissions and attempts to overwrite a wallet.

## 2. Rediscover collections from a fresh installation

- [x] Add a bounded, authenticated, owner-only IRS assignment listing. Bind signed pages to the caller's request and network. Return stable collection IDs, recognized locators and assignment revisions. Specify ordering, continuation and what happens if assignments change between pages. Keep disputed placements identifiable without selecting a winner.
- [x] Add an authorized IDS collection description with owner-defined name, description, accepted schemas and supported indexes. Cover empty collections and distinguish public descriptors, assigned but undefined collections and unavailable providers. Carry metadata through replay and handoff. An item reader gains no collection-wide access.
- [x] Implement `tn collections` and `tn describe collection NAME`. Join assignment and description results by address. Rebuild the [local catalog](../crates/trust-client/src/routing.rs) and keep preferences, aliases and bookmarks separate. Show ambiguous names and incomplete sources explicitly.

**Prove it** — start with only a wallet and attachment. Find both calendars without cached names. Take one IDS offline and retain the other result. Move a collection, repeat discovery and see the new assignment. Deny another identity access to the inventory even when it can locate and read one shared item.

## 3. Scriptable queries and subscriptions

- [x] Give `ls`, `get`, `describe`, `query --schema` and `watch` a shared command layer. Support explicit collections, groups and item addresses. Show owner, source, schema, revision, digest, signer and verified acceptance evidence where relevant. Display unknown values safely and support byte-preserving export.
- [x] Support paged results, local defaults, explicit source selection and `-o json`. Document stdout, diagnostics, exit codes and partial results. Preserve source addresses across hosts. Use fresh routing and verify responses with the SDK.
- [x] Resume each subscription with its own scoped cursor. Handle notice-only grants, retries, removals, expired cursors, moves and withdrawals. Explain when a new snapshot is needed.

**Prove it** — query the same schema across two hosts with more than one page. Distinguish empty, partial and denied results in scripts. Read one shared item without listing its siblings. Restart a watch, withdraw its grant and verify the next poll fails while independent read access survives.

## 4. Portable schema definitions

- [x] Define signed, portable schema resources with a versioned name, issuer, encoding, constraints, reference rules and optional display hints. Bind the accepted name to a digest of the exact definition. Specify how to verify the signer and bootstrap the schema format itself. Define how conflicting definitions under one name are surfaced.
- [x] Start with a documented JSON Schema dialect and supported vocabulary. Bound validation work, keep references local to verified definitions and handle opaque encodings. Specify structural checks at IDS admission. Leave business decisions with the service responsible for them.
- [x] Retain and serve verified definitions at the IDS under explicit access rules. Let an authorized reader interpret an item without enumerating other schemas. Include definitions in backup, export, import and verification. Add `tn describe schema NAME` and use verified field descriptions to inspect unfamiliar values.

**Prove it** — describe and read an unfamiliar event on a clean client after moving the collection with the original schema publisher offline. Reject a substituted definition, malformed value and conflicting digest. Preserve original signed bytes and verify accepted history across key rotation.

## 5. Resource addresses and relationships

- [x] Specify one unambiguous `ids:` address grammar with network-qualified and current-network forms, subject, collection, key, expected schema and optional exact revision and digest. Round-trip canonical IDs. Resolve friendly names such as `@jo/ratings/sunset` locally. Keep provider locations out of addresses. Require an explicitly trusted context for another network.
- [x] Extend [address and revision links](../crates/trust-protocol/src/resources.rs) to cover several named relationships in one signed resource and independently signed relationship records. Define relation names, source attribution, limits, duplicate handling, revision changes and removal. Preserve the fixed-target semantics of existing extensions. Provide CLI operations to create and revise linked records and remove one's own relationships with expected revisions.
- [x] Implement `links`, `follow`, `backlinks --in`, bookmarks and filtered watches. Update reverse indexes and change notifications when links enter or leave a result. Search only selected, authorized source collections. Check access and signatures independently at each hop. Report unavailable targets and unmatched pins without substituting newer contents. Avoid automatic traversal.

**Prove it** — link Mira’s journal to several resources across two IDS hosts. Let Jo link to her photo without modifying it. Edit and move the photo, then compare a stable link with an exact pin. Test cycles, retargeting, removal, revoked access and a failed provider. Prove an unrelated provider receives no backlink query. Repeat after restart and handoff.

## 6. Interactive browsing and actions

- [x] Implement `tn browse` with context, `cd`, `ls`, `open`, `back`, links, bookmarks, inspection and help. Reuse the scriptable commands and their output model. Keep navigation history local and context-specific.
- [x] Match verified resource schemas to [service profiles](../docs/protocols/service-profiles.md#offer-actions-locally) locally with `tn actions`. Show required inputs, missing evidence, possible outputs and applicable permissions. Distinguish a potential action from one the caller can execute.
- [x] Make action execution explicit and scriptable. Select the provider, present the required authority and cost, require authorization before spending and verify the returned resource. Support using that result as another input. Exercise an existing inventory-to-audit flow with a real provider through the SDK.

**Prove it** — run the same navigation and action sequence interactively and from a script. Listing actions on a loaded record makes no remote call and spends nothing. Declining or lacking authority leaves the allowance untouched. An authorized audit returns a verifiable result and charges only the agreed allowance.

## Completion checks

For each stage add executable cases under [features](../features/) and assertions in [tests](../tests/). Build `tn` from the acceptance harness. Check signed examples against [independent implementations](../interop/identity_resources.py). Update the application README, root quickstart, SDK examples and affected service and protocol guides using the [documentation map](../docs/README.md).

Run the documented walkthrough from an empty client directory with independent providers. Confirm a newcomer can complete discovery, inspect records, follow links, watch changes and run an authorized action using only the published instructions. Run the [workspace checks](../docs/architecture/workspace.md) from the repository root after [setup](../README.md#build-and-test-on-linux).

```sh
cargo build --workspace --locked --offline
python3 experiments/identity/tn.py
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --offline --locked -- -D warnings
cargo test --workspace --locked --offline
tests/architecture/verify.sh
python3 interop/identity_resources.py | cmp - interop/identity_resources.json
```
