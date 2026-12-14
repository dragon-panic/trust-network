# Kerux with independent operators

Jo pays for a film through the society. Halfway through the transaction a disk error can leave him in an awkward position. A household sent a block, he could not save it, and neither side has proof of verification. Changing his credential at the society and library must preserve that uncertainty along with the membership he has already paid for.

The [operator scenarios](../../features/applications/kerux_operators.feature) exercise two independent directories, an identity provider, catalogs, households, a custodian, a clearer, a key service and a delegate. Run the small cases from the repository root on Linux. The isolation check requires a version of `setpriv` with Landlock support. Without the environment variable the driver can also run on a system with only directory separation.

```sh
KERUX_REQUIRE_ISOLATION=1 cargo test --locked --offline --test spec -- --input features/applications/kerux_operators.feature
cargo build --locked --offline --release
work=$(mktemp -d)
KERUX_REQUIRE_ISOLATION=1 python3 experiments/kerux/kerux_screen.py "$work" target/release/kerux target/release/trust-share
```

The [launcher](../../experiments/kerux/kerux_operators.py) starts each service in its own working directory. The [screening](../../experiments/kerux/kerux_screen.py) creates participant wallets in place and exchanges public credentials. The viewer receives a wallet, a public attachment, the film reference and public contact information. Commands that handle the viewer's retained state use its own directory. With isolation enabled they can read the selected attachment and public files. Each daemon has its own writable installation. All processes also need their runtime files and the temporary transport directory. This is a single-machine demonstration. The test harness provisions the operators and stops processes to inject outages.

## Decisions during a handoff

1. The publisher creates three funded custody agreements and signs an offer with `kerux offer ... --delegate`. The key desk receives the private share. Each catalog chooses its publisher independently with `kerux operator list`. A viewer uses `kerux operator open` with a catalog credential and the edition reference. The result must have both original publisher signatures. The fee and the signed edition stay the same when a new catalog lists the release.
2. Each household chooses whether to allow future credential changes when it grants delivery with `trust-share swarm permit ... --renewable`. The permission applies only to an existing viewer and inventory. A tracker advertisement grants no permission.
3. Jo buys and plays the opening. The player saves a checkpoint after flushed output. An interrupted cache write for a later block leaves a dispatch with no acknowledgment. The household earns nothing for that order. The custodian still counts the reservation.
4. The society catalog, studio and staging directory disappear. In the outage test a retained private share and cached blocks suffice for local playback via `play-indexed`. A fresh request to the offline key desk fails. After recovery Jo discards his private share. Both wallets sign the same change for each [network directory](../services/directory.md). The second rotation reuses the replacement key prepared for the first. Each directory checks its own credential revision.
5. The delegate verifies the original membership activation, acceptance, offer, posting and inclusive expiry. Its confirmation binds the original activation reference, current viewer credential and original deadline. A household checks its own renewal decision, custody receipt, publisher, active term and current caller before signing a replacement permit. A second member whose offer omits the delegate cannot obtain that confirmation.
6. The library serves the same edition. Jo explicitly approves one replacement. At the end, the 1,280-credit limit covers 1,024 posted and 256 reserved. A second charge for the first dispatch would require its own matching evidence. The old credential no longer opens a circuit. The original signed purchase and earlier postings still verify.

The following commands show the viewer's part of the handoff in the running fixture. The driver stores the reference and pending request in shell-independent variables. Commands run in the fixture root, with both binaries on the executable path.

```sh
kerux screen-status jo/session
kerux operator rotate library-client jo/wallet.json jo/new
kerux operator open library-client jo/new public/shelves.json "$edition" jo/shelves.film jo/shelves.offer
kerux operator renew library-client jo/new jo/pass public/alice.offer
kerux operator renew library-client jo/new jo/pass public/carol.offer
kerux screen library-client jo/new jo/pass jo/shelves.film public/alice.offer jo/session \
  --cap 1280 --resume --output jo/play.webm --replace-order "$request"
kerux reconcile-screen library-client jo/new jo/session
kerux bill library-client jo/new jo/pass
```

For [private collections](../services/directory.md#route-two-private-calendars), enroll the network and IDS credentials as participants. Permit the owner and any authorized readers to connect to both the network and their selected provider. Permit each IDS to connect to the network. Use a signed circuit introduction on the network endpoint, then send the lookup as an encrypted Query. Public `Resolve` refuses private assignments. The selected provider endpoint accepts a separate circuit for the resource commands. See the [provisioning example](../../tests/acceptance/resource_operators.rs) and [operator commands for moving a collection](../services/identity.md#move-a-collection-and-reopen-it).

## Withdraw a paid delegation

Keep the signed offer and all three custody triples used to publish it. Permit the publisher to connect to the delegate, key service and households. Each needs its own service identity. The publisher can then withdraw the delegate's authority for that offer, even if one household is unreachable. Run this from the [withdrawal fixture](../../experiments/kerux/kerux_revocation.py) root while the operators are running.

```sh
kerux revoke-delegation society-client mira/wallet.json public/access mira/withdrawal \
  --custody public/alice.offer public/alice.agreement public/alice.receipt \
  --custody public/bob.offer public/bob.agreement public/bob.receipt \
  --custody public/carol.offer public/carol.agreement public/carol.receipt
```

The command verifies the signed terms and matches the complete receipt set before sending anything. It saves the signed request in `mira/withdrawal/withdrawal.json` and each verified [receipt](../protocols/authorization.md#deliver-a-withdrawal) in `mira/withdrawal/<service-guid>.json`. Use a separate outbox for each offer. Standard output lists the offer digest, acknowledged service GUIDs and pending pairs of GUID and error. The command exits unsuccessfully while any recipient is pending.

**Retry the same command** when a recipient returns or a reply is lost. Valid receipts let the publisher skip recipients that are now offline. If a local receipt fails verification, preserve it elsewhere and retry with its path vacant. The command never overwrites conflicting evidence.

Each cutoff is independent. The delegate stops signing confirmations. The key service refuses shares based on earlier confirmations. Each household refuses permit renewal under the withdrawn delegation. Until a household receives the command it may still honor an old confirmation. The withdrawal leaves an original buyer's direct access, already issued permits, cached keys and settled payments intact.

## Wire examples for the operator profile

The attachment profile is `kerux/operators/1`. Its `roles` map pins credentials and its `networks` map contains network credentials and transport endpoints. The society and library maintain separate admission streams and recognize individual keys and assignments. Each lookup and admission includes a random nonce. The signed `kerux/directory-decision/1` answer has fields `question, reply`. The question digest covers the exact request. For an IRS resolution, the reply contains a second [signed statement](../protocols/authorization.md#directory-evidence) that a provider can retain as evidence.

The [connection method](../architecture/transport.md) for an absolute pipe directory is `local-fifo/1`. Existing paths remain valid. The descriptor description can equivalently carry the method object serialized as JSON text.

A service rechecks both keys with the network on every circuit request. For a route, the client asks the IRS for the public descriptor collection, then verifies the service signature on the descriptor retrieved from that IDS. A conflicting key prevents fresh introductions. Disagreement about a public assignment blocks route discovery while the credential remains available. A household can advertise a new route while its signed offer keeps its original location field. A route query returns null inside `Route` before the first publication. The operator signs the next [descriptor record](../services/identity.md#public-descriptors) and submits it to the assigned provider with the expected revision.

The [local transport](../../crates/trust-transport/src/pipe.rs) uses a 36-byte rendezvous ID on a named pipe and a one-byte ready signal. The two streams then carry [length-prefixed frames](../../crates/trust-transport/src/lib.rs). Directory questions carry public information. Application exchanges run inside authenticated circuits. The tables show decoded JSON bodies before framing. Uppercase strings stand for nested values, including signed objects. A GUID uses a 16-byte integer array and a reference uses a 32-byte integer array. Each signed object has `issuer`, `body` and `signature`. A successful service response encloses the result in `{"Ok":...}`. A refusal returns `{"Err":"reason"}`.

| Decision | Example request | Example result |
| --- | --- | --- |
| Resolve a key at the IRS | `{"nonce":"N","decision":{"Resolve":{"nonce":"Q","subject":"GUID","collection":null}}}` | `{"Resolution":"SIGNED_RESOLUTION"}` with no assignment |
| Resolve the public assignment | Same request with the subject GUID in `collection` | Signed resolution with one assignment |
| Retrieve the route from the IDS | `{"nonce":"N","decision":{"Route":"GUID"}}` | `{"Route":"SIGNED_RECORD"}` |
| Admit a circuit | `{"nonce":"N","decision":{"Admit":"SIGNED_CONNECT"}}` | `"Admitted"` |
| Rotate at the IRS | `{"nonce":"N","decision":{"Change":{"approval":"OLD_SIGNATURE","possession":"NEW_SIGNATURE"}}}` | `{"Changed":"CREDENTIAL"}` after both keys sign the same `irs/key-change/1` body |
| Move a provider | `{"nonce":"N","decision":{"Advertise":{"network":"GUID","submission":"SUBMISSION"}}}` | `{"Route":"SIGNED_RECORD"}` after the IDS verifies the fresh assignment and issuer |
| Retrieve a catalog listing | `{"IndexedEditionV1":"EDITION"}` | `{"edition":"SIGNED_EDITION","offer":"SIGNED_OFFER"}` |
| Deposit a private share | `{"KeruxV1":{"Membership":{"Deposit":["OFFER","CHILD"]}}}` | `null` |
| Pay for access | `{"KeruxV1":{"Membership":{"Purchase":["OFFER","ACCEPTANCE","FUNDING"]}}}` | Signed `payment/posting/1` |
| Activate membership | `{"KeruxV1":{"Membership":{"Activate":"PURCHASE"}}}` | Signed `kerux/membership-activation/1` |
| Withdraw at the delegate or key service | `{"KeruxV1":{"Membership":{"RevokeDelegation":["Delegate",{"offer":"OFFER","claim":"REVOKE"}]}}}` (use `"KeyService"` at the key service) | Signed `authorization/revoked/1` for `kerux/membership/1` and the signed offer reference |
| Withdraw at each household | `{"RevokeDelegation":{"offer":"OFFER","claim":"REVOKE"}}` | The same receipt body signed by that household |
| Confirm continuity | `{"KeruxV1":{"Membership":{"Confirm":"PASS"}}}` | Signed `kerux/continuing-membership/1` with `{"activation":"REF","viewer":"CURRENT","through":1900000000}` |
| Obtain a share | `{"KeruxV1":{"Membership":{"Issue":["PASS","CONFIRMATION"]}}}` | Private CAS child. The original credential can supply `null` for the confirmation |
| Renew a permit | `{"Renew":{"pass":"PASS","confirmation":"CONFIRMATION"}}` | Signed `swarm/delivery-grant/1` or an explicit household refusal |
| Authorize spending | `{"KeruxV1":{"Limit":{"payer":"GUID","purpose":"EDITION","cap":1280}}}` | Signed `payment/spending-limit/1` with the same fields |
| Reserve one attempt | `{"KeruxV1":{"Allocate":["EDITION","TERMS"]}}` | Signed `payment/reservation/1` |
| Acknowledge verification | `{"Acknowledge":"SIGNED_ACK"}` | `null` |
| File delivery evidence | `{"KeruxV1":{"ClearDelivery":"EVIDENCE"}}` | Signed `payment/posting/1` |
| Inspect delivery | `{"KeruxV1":{"Statement":"EDITION"}}` | `["SIGNED_USAGE","SIGNED_LINES"]` at one revision |

For withdrawal, send a Command as the publisher. `OFFER` is the signed `kerux/access-offer/1` and `REVOKE` is the publisher's signed `authorization/revoke/1` naming its reference. A household checks its own custody receipt against the offer. Each recipient verifies the caller and withdrawal locally.

The [decision handlers](../../capabilities/swarm/src/decisions.rs) and [membership definitions](../../capabilities/swarm/src/membership.rs) define the serialized fields. A stored share, wallet or playable decryption key belongs in the participant's private directory.
