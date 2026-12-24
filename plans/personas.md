# Let a participant choose a separate identity for each application

**Retired on 2026-12-12.** The [participant guide](../docs/applications/tn.md#choose-a-persona), [agent guide](../docs/applications/signing-agent.md), [ADR 0014](../docs/decisions/0014-personas.md) and [executable scenarios](../features/applications/personas.feature) describe the implemented contract. The checklist below records the completed scope.

Mira uses her calendar as `personal` and publishes photographs as `nightingale`. Each application can recognize her on a return visit. Comparing their credentials gives the two applications no common identifier. Mira can also choose a second pen name in the publisher, or deliberately use one persona in two applications. Only she needs to know which identities she controls.

## Boundaries

- A persona is the participant's local name for one independent identity. Reuse the existing identity, GUID, initial key and named replacements. Creating a persona generates a fresh GUID and independent key. Creating or rotating a key keeps the same GUID. Existing identities, including external signers, already qualify.
- Keep the association between personas private to the trusted local installation. Never publish a parent, persona label, application binding or proof of common control. Preserve existing signed bytes, resource addresses, service authorization and one IRS credential per identity per network. Each network decides which identities to admit. Enrollment, grants, balances, reputation, recovery and resources remain independent.
- Aim for pseudonymity across cooperating applications. An application can correlate every persona deliberately shared with it. A shared recovery credential, payment source, network operator, transport metadata, repeated content or published relationship can also connect identities. The host account, controlling terminal, agent and management CLI remain trusted. Executable checks do not isolate hostile software running as the user. State these limits in the guides.
- Defer master seeds, deterministic derivation, parent or device keys, delegated signing, shared recovery, anonymous transport, home pages and start pages. Leave provider and lab custody unchanged.

## Related decisions and code

Read [AGENTS.md](../AGENTS.md), the [documentation map](../docs/README.md), [identity design](../docs/design/trust-network-design.md), [participant guide](../docs/applications/tn.md) and [agent guide](../docs/applications/signing-agent.md). Follow ADRs [0001](../docs/decisions/0001-workspace.md), [0003](../docs/decisions/0003-authorization-intent.md), [0005](../docs/decisions/0005-collection-resolution.md), [0006](../docs/decisions/0006-pre-release-compatibility.md), [0008](../docs/decisions/0008-participant-client.md), [0009](../docs/decisions/0009-collection-discovery.md), [0011](../docs/decisions/0011-resource-links.md), [0012](../docs/decisions/0012-action-execution.md) and [0013](../docs/decisions/0013-participant-signing-agent.md).

The [CLI](../runtime/tn/src/main.rs) uses the public [SDK](../src/agent.rs). The [agent policy](../runtime/tn-agent/src/policy.rs) identifies Linux peers by executable. The [chooser](../runtime/tn-agent/src/personas.rs) and [signing path](../runtime/tn-agent/src/sign.rs) enforce persona selection independently of the management inventory.

## 1. Establish the local contract

- [x] Write the next [ADR](../docs/decisions/) in the format of ADR 0001, expected `0014-personas.md`. Record who controls bindings, what an application can observe, how existing policy relates to them, the local trust boundary and why the network needs no change. Link affected ADRs and the documentation map. Mark proposals as proposed until accepted.
- [x] Add the scenarios below to `features/applications/personas.feature`. Register `tests/acceptance/personas.rs` in [the harness](../tests/acceptance/main.rs). Reuse the [participant fixtures](../tests/acceptance/tn.rs) and [independent operators](../tests/acceptance/resource_operators.rs). Implement steps with each slice. Keep the existing [tn feature](../features/applications/tn.feature) passing.
- [x] Specify the local SDK and agent messages, errors and policy examples in the agent guide alongside implementation. Separate trusted persona management from an ordinary application's request for a signer. Only an explicitly authorized manager may enumerate the complete inventory or manage bindings. Keep the default `tn` management path. Document any policy changes for existing explicit clients.

## 2. Make personas convenient in tn

CLI contract, with `village` already attached and `publisher` configured by the operator.

```sh
tn persona create personal
tn persona create nightingale
tn persona list
tn persona show nightingale
tn persona use nightingale --network village
tn context list
tn program list
tn program bind publisher nightingale
tn program show publisher
tn program unbind publisher nightingale
```

- [x] Share creation, validation, public display and listing with `tn identity`. Preserve `identity import`, named keys, rotation retries and existing scripts. Keep JSON output machine-readable. Never create a second independent persona registry.
- [x] Reuse [context selection](../runtime/tn/src/local.rs) and `--context NAME@NETWORK`. Let `persona use NAME` resume that persona's last explicitly selected network. Require `--network` on first use or if the saved pin is missing or changed. An explicit context override lasts one invocation. Selecting a context never enrolls an identity or changes another application's selection.
- [x] Keep [catalogs](../runtime/tn/src/catalog.rs), [bookmarks](../runtime/tn/src/links.rs), [groups and defaults](../runtime/tn/src/records.rs) scoped to the identity and network. Check stored state against the subject GUID and pinned network before reuse, including when changing agent sockets or restoring a home under familiar names. Preserve state across key rotation. Keep a [browser](../runtime/tn/src/browser.rs) pinned to its opening context and show it in the prompt. Never switch identity to satisfy a failed read.

## 3. Bind applications and choose a signer

- [x] Give each participating program a unique operator-configured local name and absolute executable in the existing policy. Resolve the caller using the current peer check. An SDK parameter, process argument or CLI alias cannot establish the caller's identity. Unknown programs remain denied without a prompt. An application must be explicitly enabled for interactive selection.
- [x] Implement `program list/show/bind/unbind` through the SDK. Show the manager the executable, selected personas, active choice and effective permissions. Ask for approval in the agent terminal before changing bindings. Allow several personas per program. Binding the first sets its default. Adding another never silently switches it. Provide `tn program use publisher NAME` to select a bound default. Clearing the default leaves the choice unset. Never substitute the first available persona.
- [x] Store remembered choices in authenticated encrypted agent storage under the existing [vault lock and durable write path](../runtime/tn-agent/src/vault.rs). Bind to the configured program and subject GUID. Prevent a reused program name pointing at a different path or a reused identity label from inheriting access. Preserve existing keys, passphrase changes, backups and external signer references. Test opening a vault containing keys and no bindings. Never overwrite an unreadable vault.
- [x] Add a public SDK operation to request a persona and explicitly request a different choice. On first use, the agent terminal offers an eligible existing persona, creation of an independent one, or refusal. Show the verified program and requested permissions. Let the participant choose once or remember. Newly created identities still require independent enrollment. A refused, timed-out or unattended prompt grants nothing. Keep an existing remembered choice unchanged on cancellation.
- [x] Return only the selected public credential and an application-specific opaque signing handle. Keep local aliases, other keys and the chooser inventory inside the trusted interface. The SDK reconnects for each request today. For a one-time choice, keep a dedicated authenticated connection open for the lifetime of the handle. Allow other clients and lock requests to proceed while it is idle. End the approval on disconnect, explicit close, lock, expiry or restart. Only the approval is temporary. Keep a deliberately created identity in the vault. Use current IRS recognition for network-specific key selection and verify every signature as today.
- [x] Enforce the intersection of the application's operation and target policy, the persona choice and any required confirmation on every request. Bindings cannot expand policy. Check direct pinned signing, list, import, creation, rotation, external adapters and any legacy request path. Prevent raw key requests from bypassing selection. Give ordinary callers indistinguishable refusals for unknown and unshared identities. Keep trusted management separate from ordinary application access. Record redacted decisions without exposing a persona map or handles.
- [x] Unbinding or changing the selected persona invalidates earlier handles for that program immediately. Recheck policy after restart. Preserve the identity, other applications' bindings and unrelated grants. Explain that signatures already issued and circuits already opened remain subject to service rules. A portable record omits the network, so a network-only restriction cannot authorize that signature.

## 4. Make disclosure deliberate

- [x] In the trusted record confirmation, show the signing persona and the relation names and destination subjects of signed links, including stable and pinned references. Flag a link to another locally controlled identity privately. Derive this from the typed statement. Never reveal local ownership through an application response, a special refusal or a new network field. Keep labels out of signed links. A relationship can identify the parties without proving common ownership.
- [x] Keep reads, following links and backlink searches under the selected persona. Explain which providers receive a target address. Preserve explicit source selection and existing network checks. Warn in management workflows about reusing one identity across applications or a recovery credential across identities. Allow deliberate reuse.
- [x] Review [audit execution](../runtime/tn/src/actions.rs). A selected persona can read an inventory while a different auditor spends an allowance. Show both roles and the destination in preview. Require an explicit choice to proceed across identities before dispatch. Verify refusal spends nothing. Signing the final report comes too late to prevent a debit. Preserve single-identity and file-based flows.

## 5. Executable specifications and independent checks

Turn each row into a Given/When/Then scenario with observable results. Put CLI journeys in the new feature and extend the existing tn feature wherever its behavior changes. Use [process tests](../tests/architecture/agent.py) for low-level assertions and the [outside SDK client](../tests/architecture/consumer/) for actual application calls. Wire new checks into [verify.sh](../tests/architecture/verify.sh).

| Given | When | Then |
| --- | --- | --- |
| Two personas on one network | Both enroll and one rotates | GUIDs and keys differ, the other credential stays put and neither inherits the other's access |
| Identically named bookmarks, groups and collections | Mira alternates personas, networks and concurrent browser sessions | Each returns only its own state, including after restart and one-call overrides |
| A calendar and publisher running as distinct executables | Each requests an identity | Only the trusted chooser sees the inventory. Each program sees its selection and can sign only within policy |
| An approved program with no default | Mira creates a persona on demand, chooses once, remembers or declines in separate trials | Only remembered access survives restart. Refusal and timeout yield no handle or binding |
| Two pen names bound to one publisher | Mira switches, unbinds and retries old handles | No fallback or stale signature succeeds. A different application keeps its own access |
| A caller supplies a guessed alias, pinned credential, another program's handle or false program name | It tries listing and signing through each SDK path | No hidden identity is disclosed or used. Unknown executables cannot trigger the chooser |
| A photo and rating under different personas | Mira previews, declines, then approves the signed link | Decline publishes nothing. Approval exposes only the intended resource relationship. Following it never borrows target authority |
| Inventory reader and auditor differ | Mira declines the cross-persona action, then explicitly executes | The first attempt spends nothing. The second charges only the auditor's authorized allowance |

Also check lock and idle expiry, changed program paths, a restored vault, stale context pins, policy narrowing, failed persistence and audit writes, external signing and wrong-key replies. Inspect actual application responses and signed fixtures for unintended aliases, bindings or a shared identifier. Use real independent Linux processes and separate client homes. Do not infer anonymity from a successful signature test.

## 6. Documentation and completion

- [x] Update the [root quickstart](../GETTING_STARTED.md), [tn README](../runtime/tn/README.md), [agent README](../runtime/tn-agent/README.md), [participant guide](../docs/applications/tn.md), [agent guide](../docs/applications/signing-agent.md), SDK rustdoc and [outside client example](../tests/architecture/consumer/README.md). Include the CLI above, a complete policy, first use, two pen names, refusal, switching, unbinding, backup and the limits of privacy. Keep command help and JSON examples consistent.
- [x] Update the [design](../docs/design/trust-network-design.md), [workspace guide](../docs/architecture/workspace.md), [tests guide](../tests/README.md) and [architecture checks guide](../tests/architecture/README.md) where the local boundary and test instructions change. Keep the local agent contract distinct from network specifications. Document any storage transition in a dedicated migration document.
- [x] Extend the [walkthrough](../experiments/identity/tn.py) or add a companion with two applications, two personas, a denied operation and a deliberate disclosure. Keep the existing two-provider browser demonstration usable. Run the guides with empty private homes and disposable keys. Verify examples and links against the final tree.
- [x] Run from the repository root after [Linux setup](../GETTING_STARTED.md#build-on-linux). Check that the focused run discovers the new scenarios and has no skipped steps. Add the companion command if applicable.

```sh
cargo build --workspace --locked --offline
cargo test --locked --offline --test spec -- --input features/applications/personas.feature
cargo test --locked --offline --test spec -- --input features/applications/tn.feature
tests/architecture/verify.sh
python3 experiments/identity/tn.py
python3 interop/identity_resources.py | cmp - interop/identity_resources.json
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo doc --workspace --no-deps --locked --offline
cargo test --workspace --locked --offline
```

The focused persona run passed eight scenarios and 28 steps. The workspace acceptance run passed 165 scenarios and 650 steps. The checks above and the interactive browser walkthrough passed.
