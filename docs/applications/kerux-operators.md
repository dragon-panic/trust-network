# Kerux with independent operators

Jo pays for a film through the society. Halfway through the transaction a disk error can leave him in an awkward position. A household sent a block, he could not save it, and neither side has proof of verification. Changing his credential at the library must preserve that uncertainty along with the membership he has already paid for.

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
4. The society catalog, studio and staging directory disappear. In the outage test a retained private share and cached blocks suffice for local playback via `play-indexed`. A fresh request to the offline key desk fails. After recovery Jo discards his private share. His replacement wallet proves possession of the new credential and the old wallet authorizes the change at the identity provider. Repeating the command with the same paths reuses the prepared key.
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
  --cap 1280 --resume --output jo/play.ts --replace-order "$request"
kerux reconcile-screen library-client jo/new jo/session
kerux bill library-client jo/new jo/pass
```

## Wire examples for the operator profile

The attachment profile is `kerux/operators/1`. Its `roles` map pins credentials and its `networks` map contains network credentials and transport endpoints. The society and library have separate admission streams and recognize individual signed directory bindings. A contradictory binding stops lookup only for its subject. Each lookup and admission includes a random nonce. The signed answer binds the hash of the exact question. A service resolves the caller again on each circuit request. The identity service associates a GUID with a current credential and accepts a signed endpoint descriptor for a move. The immutable household offer can therefore keep its original location field.

The [local transport](../../crates/trust-transport/src/pipe.rs) uses a 36-byte rendezvous ID on a named pipe and a one-byte ready signal. The two streams then carry [length-prefixed frames](../../crates/trust-transport/src/lib.rs). Directory questions carry public information. Application exchanges run inside authenticated circuits. The tables show decoded JSON bodies before framing. Uppercase strings stand for nested values, including signed objects. A GUID uses a 16-byte integer array and a reference uses a 32-byte integer array. Each signed object has `issuer`, `body` and `signature`. A successful service response encloses the result in `{"Ok":...}`. A refusal returns `{"Err":"reason"}`.

| Decision | Example request | Example result |
| --- | --- | --- |
| Locate a service | `{"nonce":"N","decision":{"Locate":"GUID"}}` | Signed `kerux/directory-decision/1` with `{"question":"HASH","record":{"credential":"C","endpoint":"PATH","identity":"IDS"}}` |
| Admit a circuit | `{"nonce":"N","decision":{"Admit":"SIGNED_CONNECT"}}` | Signed directory decision for the current caller |
| Rotate at the IDS | `{"nonce":"N","decision":{"Rotate":{"from":"OLD_SIGNATURE","to":"NEW_SIGNATURE"}}}` | Signed directory decision for the replacement. Both sign the same `kerux/credential-change/1` body with `provider`, `previous` and `next` |
| Move a provider | `{"nonce":"N","decision":{"Advertise":"SIGNED_DESCRIPTOR"}}` | Current route from a `kerux/endpoint/1` descriptor |
| Retrieve a catalog listing | `{"IndexedEditionV1":"EDITION"}` | `{"edition":"SIGNED_EDITION","offer":"SIGNED_OFFER"}` |
| Deposit a private share | `{"KeruxV1":{"Membership":{"Deposit":["OFFER","CHILD"]}}}` | `null` |
| Pay for access | `{"KeruxV1":{"Membership":{"Purchase":["OFFER","ACCEPTANCE","FUNDING"]}}}` | Signed `payment/posting/1` |
| Activate membership | `{"KeruxV1":{"Membership":{"Activate":"PURCHASE"}}}` | Signed `kerux/membership-activation/1` |
| Confirm continuity | `{"KeruxV1":{"Membership":{"Confirm":"PASS"}}}` | Signed `kerux/continuing-membership/1` with `{"activation":"REF","viewer":"CURRENT","through":1900000000}` |
| Obtain a share | `{"KeruxV1":{"Membership":{"Issue":["PASS","CONFIRMATION"]}}}` | Private CAS child. The original credential can supply `null` for the confirmation |
| Renew a permit | `{"Renew":{"pass":"PASS","confirmation":"CONFIRMATION"}}` | Signed `swarm/delivery-grant/1` or an explicit household refusal |
| Authorize spending | `{"KeruxV1":{"Limit":{"payer":"GUID","purpose":"EDITION","cap":1280}}}` | Signed `payment/spending-limit/1` with the same fields |
| Reserve one attempt | `{"KeruxV1":{"Allocate":["EDITION","TERMS"]}}` | Signed `payment/reservation/1` |
| Acknowledge verification | `{"Acknowledge":"SIGNED_ACK"}` | `null` |
| File delivery evidence | `{"KeruxV1":{"ClearDelivery":"EVIDENCE"}}` | Signed `payment/posting/1` |
| Inspect delivery | `{"KeruxV1":{"Statement":"EDITION"}}` | `["SIGNED_USAGE","SIGNED_LINES"]` at one revision |

The [decision handlers](../../capabilities/swarm/src/decisions.rs) and [membership definitions](../../capabilities/swarm/src/membership.rs) define the serialized fields. A stored share, wallet or playable decryption key belongs in the participant's private directory.
