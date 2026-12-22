# Media delivery with independent operators

This exercise uses the [test service fixture](../../tests/fixtures) and disposable homes. To publish your own recording, use [Publisher](../applications/tn-app.md#publish-a-post-and-a-recording-together).

Jo pays for a film through the society. Halfway through the transaction a disk error can leave him in an awkward position. A household sent a block, he could not save it, and neither side has proof of verification. Changing his credential at the society and library must preserve that uncertainty along with the membership he has already paid for.

The [operator scenarios](../../features/services/media_operators.feature) exercise two independent directories, an identity provider, catalogs, households, a custodian, a clearer, a key service and a delegate. Run the small cases from the repository root on Linux. The isolation check requires a version of `setpriv` with Landlock support. Without the environment variable the driver can also run on a system with only directory separation.

```sh
"$HOME/.local/bin/tn-ipc-test" spec features/services/media_operators.feature
cargo build --locked --offline --release --features trust-tests/service-fixtures
work=$(mktemp -d)
TN_REQUIRE_ISOLATION=1 python3 tests/media/screen.py "$work" target/release/service-fixture target/release/trust-share
```

The [launcher](../../tests/media/operators.py) starts each service in its own working directory. The [screening](../../tests/media/screen.py) creates participant wallets in place and exchanges public credentials. The viewer receives a wallet, a public attachment, the film reference and public contact information. Commands that handle the viewer's retained state use its own directory. With isolation enabled they can read the selected attachment and public files. Each daemon has its own writable installation. All processes also need their runtime files and the temporary transport directory. This is a single-machine demonstration. The test harness provisions the operators and stops processes to inject outages.

## Decisions during a handoff

1. The publisher creates three funded custody agreements and signs an offer with `service-fixture offer ... --delegate`. The key desk receives the private share. Each catalog chooses its publisher independently with `service-fixture operator list`. A viewer uses `service-fixture operator open` with a catalog credential and the edition reference. The result must have both original publisher signatures. The fee and the signed edition stay the same when a new catalog lists the release.
2. Jo selects household offers. A household checks the acting credential, its live inventory, the quoted price and funding. The delegate has no role in buying blocks.
3. Jo buys and plays the opening. The player saves a checkpoint after flushed output. An interrupted cache write for a later block leaves a dispatch with no acknowledgment. The household earns nothing for that order. The custodian still counts the reservation.
4. The society catalog, studio and staging directory disappear. In the outage test a retained private share and cached blocks suffice for local playback via `play-indexed`. A fresh request to the offline key desk fails. After recovery Jo discards his private share. Both wallets sign the same change for each [network directory](../services/directory.md). The second rotation reuses the replacement key prepared for the first. Each directory checks its own credential revision.
5. The delegate verifies the original membership activation, acceptance, offer, posting and inclusive expiry. Its confirmation binds the original activation reference, current viewer credential and original deadline. The key service checks this confirmation before issuing the private share.
6. The library serves the same edition. Jo explicitly approves one replacement. At the end, the 1,280-credit limit covers 1,024 posted and 256 reserved. A second charge for the first dispatch would require its own matching evidence. The old credential no longer opens a circuit. The original signed purchase and earlier postings still verify.

The following commands show the viewer's part of the handoff in the running fixture. The driver stores the reference and pending request in shell-independent variables. Commands run in the fixture root, with both binaries on the executable path.

```sh
service-fixture screen-status jo/session
service-fixture operator rotate library-client jo/wallet.json jo/new
service-fixture operator open library-client jo/new public/shelves.json "$edition" jo/shelves.film jo/shelves.offer
service-fixture screen library-client jo/new jo/pass jo/shelves.film public/suppliers jo/session \
  --cap 1280 --resume --output jo/play.webm --replace-order "$request"
service-fixture reconcile-screen library-client jo/new jo/session
service-fixture bill library-client jo/new jo/pass
```

For [private collections](../services/directory.md#route-two-private-calendars), enroll the network and IDS credentials as participants. Permit the owner and any authorized readers to connect to both the network and their selected provider. Permit each IDS to connect to the network. Use a signed circuit introduction on the network endpoint, then send the lookup as an encrypted Query. Public `Resolve` refuses private assignments. The selected provider endpoint accepts a separate circuit for the resource commands. See the [provisioning example](../../tests/acceptance/resource_operators.rs) and [operator commands for moving a collection](../services/identity.md#move-a-collection-and-reopen-it).

## Withdraw a paid delegation

Permit the publisher to reach the delegate and key service. Run from the [withdrawal fixture](../../tests/media/revocation.py) root while the operators are running.

```sh
service-fixture revoke-delegation society-client mira/wallet.json public/access mira/withdrawal
```

The command verifies the signed terms before sending anything. It saves the signed request in `mira/withdrawal/withdrawal.json` and each verified [receipt](../protocols/authorization.md#deliver-a-withdrawal) in `mira/withdrawal/<service-guid>.json`. Use a separate outbox for each offer. Standard output lists the offer digest, acknowledged service GUIDs and pending pairs of GUID and error. The command exits unsuccessfully while any recipient is pending.

**Retry the same command** when a recipient returns or a reply is lost. Valid receipts let the publisher skip recipients that are now offline. If a local receipt fails verification, preserve it elsewhere and retry with its path vacant. The command never overwrites conflicting evidence.

Each cutoff is independent. The delegate stops signing confirmations. The key service refuses shares based on earlier confirmations. Withdrawal leaves the original buyer’s direct access, retained keys, storage agreements and settled payments intact.

## Wire examples for the operator profile

The attachment profile is `tn/operators/1`. Its `roles` map pins credentials and its `networks` map contains network credentials and transport endpoints. The society and library maintain separate admission streams and recognize individual keys and assignments. Each lookup and admission includes a random nonce. The signed `irs/directory-decision/1` answer has fields `question, reply`. The question digest covers the exact request. For an IRS resolution, the reply contains a second [signed statement](../protocols/authorization.md#directory-evidence) that a provider can retain as evidence.

An operator signs a [service registration](../services/directory.md#look-up-a-key-or-a-route) for each selected network and profile. An absolute pipe directory uses `local-fifo/1`. Use `service-fixture operator introduce NETWORK_HOME WALLET SERVICE PROFILE` to test an introduction with a pinned service credential. A service rechecks both keys and admission with the network on every circuit request. Changing the endpoint leaves signed commercial offers and optional detailed descriptors intact.

The [local transport](../../crates/trust-transport/src/pipe.rs) uses a 36-byte rendezvous ID on a named pipe and a one-byte ready signal. The two streams then carry [length-prefixed frames](../../crates/trust-transport/src/lib.rs). Directory questions carry public information. Application exchanges run inside authenticated circuits. The tables show decoded JSON bodies before framing. Uppercase strings stand for nested values, including signed objects. A GUID uses a 16-byte integer array and a reference uses a 32-byte integer array. Each signed object has `issuer`, `body` and `signature`. A successful service response encloses the result in `{"Ok":...}`. A refusal returns `{"Err":"reason"}`.

| Decision | Example request | Example result |
| --- | --- | --- |
| Resolve a key at the IRS | `{"nonce":"N","decision":{"Resolve":{"nonce":"Q","subject":"GUID","collection":null}}}` | `{"Resolution":"SIGNED_RESOLUTION"}` with no assignment |
| Resolve the public assignment | Same request with the subject GUID in `collection` | Signed resolution with one assignment |
| Register or move a profile | `{"nonce":"N","decision":{"RegisterService":"SIGNED_REGISTRATION"}}` | `{"Registered":"DIGEST"}` |
| Withdraw a profile | `{"nonce":"N","decision":{"WithdrawService":"SIGNED_WITHDRAWAL"}}` | `{"Registered":"DIGEST"}` |
| Admit a circuit | `{"nonce":"N","decision":{"Admit":"SIGNED_CONNECT"}}` | `"Admitted"` |
| Rotate at the IRS | `{"nonce":"N","decision":{"Change":{"approval":"OLD_SIGNATURE","possession":"NEW_SIGNATURE"}}}` | `{"Changed":"CREDENTIAL"}` after both keys sign the same `irs/key-change/1` body |
| Retrieve a catalog listing | `{"IndexedEditionV1":"EDITION"}` | `{"edition":"SIGNED_EDITION","offer":"SIGNED_OFFER"}` |
| Deposit a private share | `{"SwarmV1":{"Membership":{"Deposit":["OFFER","CHILD"]}}}` | `null` |
| Pay for access | `{"SwarmV1":{"Membership":{"Purchase":["OFFER","ACCEPTANCE","FUNDING"]}}}` | Signed `payment/posting/1` |
| Activate membership | `{"SwarmV1":{"Membership":{"Activate":"PURCHASE"}}}` | Signed `membership/activation/1` |
| Withdraw at the delegate or key service | `{"SwarmV1":{"Membership":{"RevokeDelegation":["Delegate",{"offer":"OFFER","claim":"REVOKE"}]}}}` (use `"KeyService"` at the key service) | Signed `authorization/revoked/1` for `membership/1` and the signed offer reference |
| Confirm continuity | `{"SwarmV1":{"Membership":{"Confirm":"PASS"}}}` | Signed `membership/confirmation/1` with `{"activation":"REF","viewer":"CURRENT","through":1900000000}` |
| Obtain a share | `{"SwarmV1":{"Membership":{"Issue":["PASS","CONFIRMATION"]}}}` | Private CAS child. The original credential can supply `null` for the confirmation |
| Authorize spending | `{"SwarmV1":{"Limit":{"payer":"GUID","purpose":"EDITION","cap":1280}}}` | Signed `payment/spending-limit/1` with the same fields |
| Reserve one attempt | `{"SwarmV1":{"Allocate":["EDITION","TERMS"]}}` | Signed `payment/reservation/1` |
| Acknowledge verification | `{"Acknowledge":"SIGNED_ACK"}` | `null` |
| File delivery evidence | `{"SwarmV1":{"ClearDelivery":"EVIDENCE"}}` | Signed `payment/posting/1` |
| Inspect delivery | `{"SwarmV1":{"Statement":"EDITION"}}` | `["SIGNED_USAGE","SIGNED_LINES"]` at one revision |

For withdrawal, send a Command as the publisher. `OFFER` is the signed `membership/offer/1` and `REVOKE` is the publisher's signed `authorization/revoke/1` naming its reference. Each recipient verifies the caller and withdrawal locally.

The [decision handlers](../../capabilities/swarm/src/decisions.rs) and [membership definitions](../../capabilities/swarm/src/membership.rs) define the serialized fields. A stored share, wallet or playable decryption key belongs in the participant's private directory.
