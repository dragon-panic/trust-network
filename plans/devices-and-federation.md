# Attach to a network and federate selected relationships

**Planned, step 3 of [Personal networks](personal-networks.md).** Start with its reading list and execution rules. Require the local node, explicit enrollment, service preferences and working note from step 1. Read [network scenarios](../features/network/networks.feature), [key recognition](../features/network/key_recognition.feature), [directory guide](../docs/services/directory.md) and [operator attachment examples](../docs/applications/kerux-operators.md#wire-examples-for-the-operator-profile).

Mira uses an invitation to attach a second installation to her personal network. She grants a reader access to one note. The family network recognizes one selected identity. A photography network separately enrolls Nightingale without receiving a statement linking her personas.

### Resume

[ADR 0023](../docs/decisions/0023-connection-methods.md) and the [transport guide](../docs/architecture/transport.md) cover bootstrap, signed service routes and private assignments. Offline focused suites pass devices 5/25, networks 13/47, key recognition 4/18, collection resolution 3/15 and Kerux operators 4/13 (scenarios/steps). QR code, link and file round trips pass. One-use competition, restart, withdrawal and expiry pass. An item grant stops on an open circuit. A signed note survives handoff and host restart. Invitation journeys pass tn 8/30, private collections 12/72 and passwords 4/30. Both independent installation experiments pass. Continue with scoped federation.

## A. Keep transport choices in attachments and service routes

- [x] Record the boundary in the next ADR. Follow [attachment and bootstrap](../docs/trust-internet-design.md#attachment-and-bootstrap) and [circuit realization](../docs/trust-internet-design.md#circuit-state-and-fulfillment). Trace [framing](../crates/trust-transport/src/lib.rs), [named pipes](../crates/trust-transport/src/pipe.rs), [Authority](../crates/trust-client/src/lib.rs), [routing](../crates/trust-client/src/routing.rs), [directory host](../services/runtime/src/directory_host.rs) and [operator commands](../applications/kerux/src/operator.rs). Locate assumptions about absolute paths, FIFO rendezvous and `Channel<Pipe, Pipe>` at bootstrap, directory calls, signed routes and IDS locators.
- [x] Reuse the local IPC implementation. Keep path interpretation in the local adapter. Preserve existing pipe attachments, signed bytes, subprocess fixtures and framing. Define how an attachment names an available connection method and carries its method-specific endpoint and verification details. Keep this representation local to the attachment mechanism. No universal address format, transport negotiation protocol, plugin loader or second production adapter is required.
- [x] Apply the same separation when opening a resolved service route. Keep the trusted issuer, service identity and signed assignment independent of how the client reaches the endpoint. A new address alone cannot change a pin or assignment. Preserve signed introductions, fresh directory checks, encrypted circuits and existing authorization. Keep the agent socket and operator console local.
- [x] Treat endpoints as data. Resolve only supported methods under local policy. Reject unsupported methods, conflicting pins and disallowed IPC paths before sending private material. Never execute instructions from an invitation or fall back to a different route without consent. Distinguish an unsupported method, an unavailable endpoint and a refusal. Preserve pending edits and the last usable attachment on failure.
- [x] Exercise the whole path over IPC between independent local processes, each with its own private state. Only share the endpoints and explicitly exchanged artifacts. Rerun [step 2](private-collections.md) selective import, encrypted sync and withdrawal after joining. Use an unsupported method fixture to prove that a missing adapter cannot silently trigger another transport. Leave Internet, Tor, I2P, Tailscale and custom privacy mesh integration for separate work.

## B. Join any network with a minimal invitation

- [x] Write an invitation ADR covering personal and independently operated networks. Reuse ordinary attachment, registration, [IRS recognition](../docs/decisions/0005-collection-resolution.md) and circuit admission. A new installation may use a fresh local reader identity with separately revocable grants. No special membership registry for devices. Keep one authoritative home directory and circuit service. Hosting services requires separate provisioning.
- [x] Define one versioned invitation as a link, QR code or file. Include only the network identifier, authority pin, bootstrap method with its endpoint and required verification details, and optional expiring enrollment reference. A QR code can carry an attachment but cannot make a local pipe accessible from a different machine. Keep persona labels, inventories, private keys, recovery material and bearer secrets out of invitations. Verify the origin or compare fingerprints through a trusted channel before accepting a new pin. Refuse conflicting attachments. A public link alone grants nothing.
- [x] Add `tn network invite` and `tn network join`. Example commands follow. Allow a scan or pasted link through the local interface. Inspect the network and proposed terms, confirm attachment and offer enrollment separately. For a restricted invitation bind approval to the requesting public credential and transaction. Serialize redemption and withdrawal, expire unused offers and return signed evidence on retry. A join can finish with an attachment alone.

```sh
# On the inviting network
tn network invite home --qr
# On a new installation, scan or paste at the prompt
tn network join
```

- [x] Attachment alone leaves the persona inventory empty on a fresh installation. Preserve any existing local inventory. Use a separate [selective import](private-collections.md#bring-selected-personas-to-another-installation) for a participant who also controls another installation. A network operator cannot initiate that transfer on the participant's behalf.
- [x] Require an explicit grant for service access. Demonstrate a device with an independently enrolled local reader identity, a permitted circuit, private assignment lookup and read access to one item. Reuse the grant and withdrawal flows from [step 2](private-collections.md#b-device-state-and-synchronization). Joining does not activate a persona or grant administrative powers.
- [x] Withdraw the reader’s own grants. Check authorization on new connections and enforce the documented cutoff for subsequent requests on existing connections. Keep [NCS admission](../services/circuit/src/lib.rs), [lookup permission](../services/directory/src/lib.rs) and service grants independently enforceable. Show outstanding withdrawals and copies outside the home network’s control. A disconnected device may retain previously disclosed data.
- [x] Run a second independent IDS process using its own locally generated service credential. Demonstrate moving one collection via the [cooperative handoff](../docs/services/identity.md#move-a-collection-and-reopen-it) while its identity and item addresses stay stable. Never reassign an existing collection by editing a locator file. Keep provider identity, new endpoint, assignment revision and each reader's required grants explicit. Test loss of the authoritative directory independently of loss of one IDS.

## C. Recognize another network selectively

- [ ] Record which party owns each recognition decision. Extend the [directory's local record, recognize and withdraw operations](../services/directory/src/lib.rs) and [private queries](../crates/trust-protocol/src/resolution.rs). Start with one-way recognition under explicitly pinned authorities. A reciprocal relationship is two decisions. Scope each agreement to issuer, recipient, selected subjects, record kinds, permitted collections, revision and validity policy. Do not enumerate someone's personal network for a peer.
- [ ] Provide a CLI to offer, inspect, accept, list, refresh and withdraw federation agreements. Preview the exact disclosures first. Use an explicit signed exchange such as `tn federation offer family --identity personal --out offer.json`, `tn federation inspect offer.json`, `tn federation accept offer.json` on the recipient, and `tn federation show/refresh/withdraw NAME`. Define trusted peer setup, renewal, signed receipts, idempotent retries, stale revisions, withdrawal delivery per recipient and how a recipient stops relying on a record. Prevent an old import from reviving a withdrawn agreement. Do not make imported recognition transitive.
- [ ] An agreement can convey recognition. Admission, resource access, pricing and private lookup still require separate decisions. For the first live journey, import one subject credential into the family network, permit an introduction and explicitly grant access to a family-hosted item. Exercise a rotation, conflicting recognition and withdrawal. Keep credential disputes distinct from placement disputes. Specify the effect of an unreachable peer and an expired agreement. Keep direct, independent persona enrollment available when revealing the home network would correlate identities.

## Proof and documentation

Continue the [README journey](personal-networks.md#teach-the-same-journey-in-the-readme-guides-and-scenarios) in the existing [tn feature](../features/applications/tn.feature) and [acceptance steps](../tests/acceptance/tn.rs). Start with the local network from step 1. Create the independent family network only after the first local note verifies. Use the public CLI for each participant action. Keep the existing scenarios for participants who start with an operator attachment.

| Given | When | Then |
| --- | --- | --- |
| Mira has a signed note and a preferred service in `personal@home` | Attach to `family` without enrolling | Home stays selected and usable. Attachment alone grants no access, publishes no local inventory and creates no federation agreement |
| Both networks are attached | Enroll a selected persona at family, obtain a grant and switch contexts | Use the granted family service. The home note and service preferences remain scoped to home |
| The family network is offline | Return to home, restart the client and read the note | Verify the original note and home pins without contacting family. A family request reports unavailability without falling back to home |

Register `features/network/devices.feature` and `features/network/federation.feature` in matching acceptance modules. Reuse the [operator fixtures](../tests/acceptance/resource_operators.rs) and [network tests](../tests/acceptance/network.rs). Add these cases before implementing each slice.

| Given | When | Then |
| --- | --- | --- |
| Home and family invitations | Join via link, QR and file, then try a conflicting pin | Equivalent verified attachments, no silent replacement and no persona inventory or keys transferred |
| An unsupported attachment method or an unavailable local pipe | Open a QR invitation, then try a signed service route with the same failure | Report the precise failure. No network fallback, changed pins, enrollment or disclosures |
| A one-use invitation | Two enrollments race, then the invitation expires | One approved credential, no duplicate enrollment or implicit grants |
| A joined device with only one reader grant | Read the shared note, try another and withdraw the reader grant mid-session | Only the granted read succeeds before the cutoff. Another device remains usable |
| An independently operated IDS over IPC | Move the notes, restart and change the endpoint | Verify the original note, reject a substituted service and refuse the stale writer |
| Home, family and a third network | Family accepts a scoped offer and the third imports from family | Family sees exactly the agreed evidence. It cannot export imported records as its own |
| A federated persona and an independently enrolled pen name | Rotate, lose a withdrawal reply, retry and replay the old offer | Preserve independent enrollment. Report remaining authority and refuse stale evidence |
| A transport outage, a directory outage and a disputed collection | Fetch unrelated records and retry interrupted writes | Preserve the correct scope of each failure. No silent destination change or duplicate revision |

- [ ] Add `experiments/network/personal.py` with independent installations communicating entirely over IPC. Provide a transport guide, invitation and federation operator guides, activation and exit examples, and updated attachment and wire fixtures. Recheck the [network](../features/network/networks.feature), [collection resolution](../features/network/collection_resolution.feature) and [operator](../features/applications/kerux_operators.feature) features. Run the [shared completion checks](personal-networks.md#completion-checks-for-a-fresh-session).
