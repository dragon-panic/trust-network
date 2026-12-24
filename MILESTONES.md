# Reference implementation goal

## Independent application releases

Jo [opened Notes](docs/applications/application-releases.md) from an exact link. Lee found it in a photographer’s publication. In the [restricted-worker exercise](tests/acceptance/publications/participants.rs) Jo reopened a private draft after disconnecting. Lee checked the rotated signing key and accepted a correction. The new editor could still revise the same letter. Both participants declined collection access. A third profile accepted the compatible correction automatically and stopped at the broader request.

The [publication exercise](tests/acceptance/publications/recovery.rs) moved the same release from a donated copy to a dedicated Archive agreement. [ADR 0086](docs/decisions/0086-application-releases.md) keeps operator review, participant selection and permission to edit a document independent.

## Private links and live transit

The [isolated lab](tests/netlab/README.md) ran on one Linux host with veth, TUN, TAP and mixed links. A laptop [joined, enrolled and read Friday's signed note](docs/experiments/virtual-links.md#read-one-signed-note) directly and through a relay. Monday stayed private. Withdrawal stopped Friday's next read on the open circuit and survived restart.

In [twelve screenings](docs/experiments/virtual-links.md#change-carriers-during-playback), cutting either primary link or withdrawing the relay interrupted an Archive dispatch. Every run recovered the same order over the independent link and reproduced the uninterrupted video and audio. The [two-laptop race](docs/experiments/virtual-links.md#race-two-laptops) issued one commitment for the last five cents. The [five-workshop trial](docs/experiments/virtual-links.md#measure-the-shared-line) measured the effect of local playback priority and a drop from 100 to 40 Mbps on a shared line.

## Personal file sharing

The [signed Files trial](tests/application-runtime/files.py) saved a private recording, played it in a separate Viewer process and recovered a share index on another installation using the network pin and encrypted vault. Jo downloaded a single member and shared it independently. Rotation stopped the previous reader from opening the updated publication. Removing a download left the publication in place. The [walkthrough](docs/applications/files.md) covers both consoles and applications.

The [workspace suite](tests/sandbox/README.md) passed 219 scenarios and 887 steps across 38 features. The [outside client](tests/architecture/consumer/) reopened an attachment after interruption and verified 1,600,000 bytes without repurchasing a cached block. [Playback](docs/experiments/local-applications.md#files-and-viewer) fetched zero additional Archive bytes on replay. In two [paid swarm trials](docs/experiments/block-market.md) replay avoided 130 purchases. The faster cold route differed between runs.

## Signed identity resources

The [Python implementation](interop/identity_resources.py) and [Rust SDK](tests/integration/identity_resources.rs) reproduced the same signed watchlist entry, exact reference and removal. The [two resource scenarios](features/services/resource_contracts.feature) passed all eight steps, including a refusal to treat the quoted proof as the raw proof and independent verification of both the archive and holder signatures. [Reproduce the examples](tests/README.md#reproduce-the-signed-resource-examples).

The [directory trial](features/network/key_recognition.feature) verified key rotation with storage offline, recovery with and without the agreed signer, historical descriptor evidence and refusal of both local and routed introductions on conflict or outage. The clean workspace run passed 127 scenarios and 496 steps. The independent client received 42 for Mira and an explicit refusal for the observer.

The [watchlist trial](features/services/identity_resources.feature) passed seven scenarios and 27 steps. Racing edits produced one accepted revision. Retrying after restart returned the same reference without appending an event. A separate process served six 32 KiB values over one encrypted reply. The [Kerux example](docs/services/identity.md#save-and-reopen-a-film) exercises a conditional edit and signed removal.

The [delegation trial](features/services/resource_access.feature) passed six scenarios and 23 steps. A [standalone player](tests/architecture/consumer) opened a Kerux entry using only its own wallet and the SDK. Withdrawing the society’s subscription stopped the next poll while listing survived restart. [Cursor tests](tests/integration/identity_resources.rs) resumed at 64 matching changes and required a new snapshot at 65. [Try the player](docs/applications/first-application.md#open-one-film-in-another-application).

The [application exchange trial](features/applications/resource_actions.feature) passed three scenarios and 14 steps. With the ticket removed, file and IDS inputs produced independently signed observations of one inventory. Only audit bytes changed. [Run the comparison](tools/trust-share/README.md#audit-without-the-private-ticket). A photo edit retained Jo’s rating, skipped the recipe tied to the previous signature and refused a crop over an unknown inline mask. The file, media and archive interoperability regressions passed eight, seventeen and fourteen scenarios respectively.

The [routing trial](features/network/collection_resolution.feature) passed three scenarios and 15 steps with separate network, cooperative and studio processes. The household feed resumed through a studio assignment conflict. The network rotated Mira’s key with both providers stopped. Both rejected the old key on restart and returned independently verifiable historical records. [Reproduce the outage](docs/services/directory.md#route-two-private-calendars).

The [provider handoff](features/network/collection_exit.feature) passed three scenarios and 19 steps. The replacement returned identical signed records, preserved removals, rejected the former provider’s grant and left other feeds running. After rotating her key, Mira could still verify the original entry and edit it only with her new wallet. A backup at revision 8 stayed suspended until the source returned with a removal at revision 9. [Run the move](docs/services/identity.md#move-a-collection-and-reopen-it).

In [five paired release trials](docs/experiments/identity-resources.md), editing and following two collections took 12 private lookups and 12 remote admission checks whether they shared a host or used two. Opening the entry in another player took four of each. Moving the watchlist and restoring access took ten lookups, nine admissions and about 8.7 KB of private history transfer. [Raw observations](experiments/identity/collection-costs.json).

Verification on 2026-12-12 passed all 149 scenarios and 595 steps across 23 features in a fresh copy. The [architecture check](tests/architecture/verify.sh) verified 43 packages and the independent SDK client. Formatting, Clippy with warnings denied and Rust documentation passed. The [application examples](README.md#try-it-yourself), the [two seating scenarios](docs/applications/first-application.md), the player withdrawal and the inventory-only audit also passed on fresh installations.

The release checks passed [32 MiB paid recovery](experiments/storage/cas-paid-swarm.feature), [ten minutes of playback with concurrent seeks](experiments/media/performance.feature) and [organizer exit](docs/experiments/kerux-exit.md#direct-irs-recognition-trial). Both multi-provider screenings decoded 3,000 frames. The interrupted single route retained 1,050 frames. The independent verifier accounted for 44 postings and zero unpaid dispatches in the interrupted multi-provider case. [Five isolated runs](experiments/media/kerux-directory-measurements.json).

## Authorization across service profiles

Make authorization intent part of the [Trust Protocol](docs/protocols/authorization.md). Each service profile declares its command, query and subscription permissions, resource kinds and public events. The service owns enforcement and the effective cutoff for withdrawal.

Acceptance requires a client using the [SDK](src/lib.rs) to express a direct grant, a versioned role and a withdrawal by signed reference. [Collection](features/services/authorization.feature) must stop Jo's next publication and subscription on an open circuit while preserving an independent read grant across restart. Replaying the withdrawn grant must fail. The [profile tests](tests/integration/authorization.rs), [runner scenarios](features/services/orders.feature) and [archive checks](features/services/archive.feature) exercise scope, signature, budget and delivery constraints.

The workspace run passed 121 scenarios and 470 steps. The SDK contract tests also verified a provider-defined profile outside the reference catalog. [Architecture decision](docs/decisions/0003-authorization-intent.md)

## File sharing

Build a Rust reference implementation that lets two people share a file, replace a provider, and account for the work from records they can keep. Use the scenarios below to decide when each milestone is complete.

| Milestone | Observable completion condition | Executable specification |
| --- | --- | --- |
| 1. A local trust network | An attached client resolves a known calculator through the IRS, obtains NCS authorization, and receives 42. A registered observer is refused. The same query works through a stream transport. | [Networks](features/network/networks.feature) |
| 2. Authority, federation and exit | A network reviews selected peer records, issues local credentials, rotates keys, reassigns a collection and opens a fresh session. The calculator cooperative can form a second network and make its own admission decisions. | [Networks](features/network/networks.feature), [sponsored visits](features/network/federation.feature) |
| 3. Provider-owned event histories | Each command checks that provider's invariants before appending. Queries rebuild from committed events. A partial write, lost reply or damaged stream has a bounded, testable effect. | [Event history](features/network/event_history.feature) |
| 4. Storage and computation | A recipient verifies an encrypted file at two independent archives. Audit and retrieval use separate orders. General and standing function orders enforce scope, spending limits, edition, revocation cutoff, retry and pickup terms. | [Archive](features/services/archive.feature) · [Orders](features/services/orders.feature) |
| 5. Evidence and institutional services | Matching signed observations earn one fee. Only the selected custodian can post it. A dispute can hold funds for the named arbitrator. Independent discovery, reputation, insurance, queueing and publication services have their own acceptance rules. | [Accounts](features/services/accounts.feature) · [Cooperation](features/network/cooperation.feature) · [Production fitness test](features/services/production.feature) |
| 6. File sharing | A publisher shares real bytes with a named reader. A separate client reconstructs them, keeps a verifiable receipt and retries without paying twice. Another participant with the ticket is refused. The file-sharing steps execute against the Rust implementation. | [File sharing](features/applications/file_sharing.feature) |

All six milestones passed their acceptance checks. The original milestone suite executed 58 scenarios and 245 steps across eight features with `cargo test --locked --offline`. The file-sharing scenarios include a reader workstation provisioned with its own wallet, an interrupted publication resumed from the outbox, an empty file, and an audited inventory. Formatting and Clippy checks also passed.

## Follow-up milestone — independent archive custody

Acceptance requires a second implementation to serve the unchanged private ticket after the original archive goes offline. Both hosts verify quotes and hashes, reject changed orders and recover identical retries after restart. Two buyers can obtain the same ciphertext independently. Reproduce the same verified transfer with one circuit and with a circuit per block, recording requests, ciphertext bytes, archive history records and elapsed time. [Executable acceptance criteria](features/services/archive_interop.feature) · [Profile, results and signed examples](docs/services/archive.md)

The combined suite passed 72 Gherkin scenarios and 287 steps across nine features. A separate Rust test verifies the Python-generated signed examples, their reference digests and rejection of altered terms.

## How the documents map to the experiment

The minimum protocol objects, administrative roles, private connectivity and voluntary federation come from [The Trust Internet](docs/design/trust-network-design.md). The calculator tests network emergence. The file application exercises private reachability, delayed delivery, content verification and replica exit drawn from the Signal, Tailscale and BitTorrent comparisons. Their application protocols and business rules remain distinct.

The [service profile guide](docs/protocols/service-profiles.md) explains the authority, evidence and retry rules exercised by the [Friday editor scenario](features/services/production.feature). One order survives a lost reply, revocation and a new edition. One nine-credit posting closes the reservation.

The [file inspection walkthrough](docs/architecture/service-composition.md) traces a metered order through the archive, collection, runner, clearinghouse and payment custodian. At two credits per started KiB, a 45 KiB inspection earns 90 of the 120 credits reserved. The custodian releases the remaining 30 when it posts the fee.

## Other named services

| Capability | Concrete rule exercised by the reference profile |
| --- | --- |
| Registration, governance and dispute resolution | The local directory operator controls assignments and explicit peer evidence. A foreign claim cannot replace or veto a local decision. |
| Discovery and marketplace offers | A service opts into a searchable descriptor index. The issuer signs an offer and a delegate accepts its exact reference. Publishing an offer has no effect on circuit permission. |
| Messaging, message queues, relayed connectivity and transit | A bounded relay admits an encrypted frame and returns an admission receipt. The recipient can pull and acknowledge it separately. The application issues its own response. |
| Content and peer discovery, replication and delivery | A signed inventory identifies a host and the addresses it retained. Moving those ciphertext blocks preserves the private share. The replacement agrees to its own retention and delivery terms. |
| Resource accounting, metering and auditing | Host dispatch counts ciphertext bytes by purpose. The auditor signs the digest, observed time and sample outcome. The runner meters eligible input independently. |
| General and identity function services | One job pins one edition. An identity function can act on signed release notifications under a standing collection and budget grant. |
| Clearing, settlement, payment and escrow | The clearer signs its calculation and a narrower instruction. The custodian checks the reservation, clearer, payee, unit, amount, dispute state and prior posting. |
| Arbitration and insurance | The named arbitrator can dispose of a particular dispute. An insurer recognizes a loss statement only for the named reservation and assessor, up to the policy cap. |
| Reputation | A relying party chooses which reader's signed observation it credits. The reference retains the issuer, order and observed output. |

The optional profiles supply local rules where the architecture names a service without prescribing its terms. Their examples can be varied independently of the calculator. [Cooperation scenarios](features/network/cooperation.feature)

## Follow-up goal — Kerux experiments before a service plan

Run an interrupted screening, exercise catalog and studio exit, compare household prices and test a fictional conditional season with randomized paid fallback. Record decisions in the Rust reference implementation where the experiment identifies a distinct authority or accounting rule. Dragon selected a fictional scenario for the season trial. [Acceptance criteria and findings](docs/experiments/kerux-experiments.md) · [Executable specifications](features/services/screening.feature)

The goal passed seven new screening scenarios. The full suite passed 79 scenarios and 317 steps across ten features, the signed-vector integration test, formatting and Clippy.

## Follow-up goal — a playable Kerux media service

Acceptance requires a signed audiovisual edition, a zero-based seek that transfers fewer bytes than the full film, and independent catalog decisions. A fresh player must recover the film after one catalog and its publisher exit. A member must be able to inspect a bounded delivery offer and reconcile signed traffic without being charged twice for replayed evidence. The original whole-file and fixed-block screening profiles must continue to pass. [Walkthrough](docs/experiments/media-streaming.md) · [Media Gherkin](features/applications/media.feature) · [Range-read regression](tests/integration/archive_range.rs)

The release walkthrough decoded a four-second audiovisual stream and a one-second seek. The suite passed 86 scenarios and 340 steps across 11 features, including seven new media scenarios. The range-read regression, signature vectors, formatting and Clippy also passed.

## Completed goal — harden a Kerux screening across independent services

| Milestone | Acceptance condition |
| --- | --- |
| 1. Recover the last funded batch | Given an allowance exactly large enough for one final order, interrupt the run after archive dispatch, after durable viewer verification, and after a clearing match but before its reply. On restart, show the archive debit, the viewer's acknowledged bytes, the matched fee and the allowance the archive will actually honor. The archive can file its own observation. Refiling creates no second fee. A fresh paid delivery requires an explicit spending decision. |
| 2. Resume at an independent archive | Given two archives holding the same signed edition, stop the first between segments. Resume at the next segment under the second operator's delivery terms using the existing membership. Verify the joined output against the original. Withhold local delivery authority or exceed the viewer's fallback price ceiling and verify that the second archive dispatches zero bytes. |
| 3. Rotate credentials and withdraw authority separately | Rotate the viewer's signing key under the same identity. Try a fresh introduction with each credential, then withdraw the key-service grant and the delivery grant in separate runs. Record what a fresh viewer and a viewer holding a cached key can do in each case. Verify and replay a receipt made before rotation without accruing another fee. |
| 4. Measure a ten-minute screening | Run a ten-minute audio and video edition across a link with a recorded delay while a second viewer seeks. Record time to first decoded frame, count and duration of stalls, seek latency and ciphertext per viewer. Compare the same archive decision at short and long event histories. Use the measurements to decide whether to change segment packaging, batch size or projection loading. |

Use executable Gherkin for the service guarantees and keep the timing measurements with their fixture and reproduction command. Each service owns its own evidence. A matched fee needs both observations, and the archive owns the decision to dispatch again.

The first recovery experiment funds exactly one encrypted manifest and drops the dispatch result before the viewer signs. A fresh client receives a signed clearing statement showing zero matched bytes, zero fee and the full original clearing allowance. The reopened archive refuses a newly signed order for the same manifest because its delivery allowance is exhausted. The client therefore needs the archive's own balance to quote a retry. Reproduce with `cargo test --locked --offline --test spec -- --input features/applications/media.feature`. [Media scenarios](features/applications/media.feature)


All four milestones passed. The archive can file while the viewer and its pass are offline. The resumed two-host film matched the original 629,424 bytes. Rotation preserved historical filing, and independent key and delivery withdrawals produced different outcomes for a cached share. The final ten-minute run started in 0.576 seconds and completed with zero measured stalls while the second member sought four times.

The ordinary suite passed 94 scenarios and 369 steps, the range-read and signed-vector regressions, formatting and Clippy. The separate paced feature passed its four steps on both recorded runs. [Verified walkthrough and design decisions](docs/experiments/media-hardening.md) · [Paced acceptance criteria](experiments/media/performance.feature) · [Measurements](experiments/media/kerux-measurements.json)

## Follow-up goal — paid participant-operated CAS swarm

Stream large files through Kerux index blocks, distribute partial custody across independently enrolled providers, discover blocks through a peer-run DHT and fetch them under a shared fee ceiling. Verify posted retention and delivery earnings across restart in the file-sharing application. [Six milestones and Gherkin acceptance cases](docs/architecture/paid-cas-swarm.md)

All six milestones have an implementation and executable specifications. Three partial providers reconstructed a 32 MiB file with the publisher offline. Two served concurrently, the reader resumed from a verified prefix with one further block request, and the custodian reconciled every posted credit to a provider. The reader later sold two cached blocks under its own offer. [Walkthrough](docs/architecture/cas-swarm-walkthrough.md#paid-recovery-with-the-publisher-offline) · [Recorded measurements](experiments/storage/cas-paid-swarm-measurements.json) · [Recovery acceptance scenario](experiments/storage/cas-paid-swarm.feature)

## A screening after the organizer’s exit

Jo bought access once, played through the society, sold cached blocks and finished through the library after the studio, first catalog and one household disappeared. [Reproduce the exit](docs/experiments/kerux-exit.md#reproduce-the-trials) or compare the [original archive and purchase baselines](docs/experiments/kerux-exit.md#original-archive-and-purchase-baselines) with the [controlled purchases](docs/experiments/kerux-exit.md#observed-purchase-costs).

### Recovery during outages

The player now probes each service independently, retains local receipts and records output progress. A stalled command and every combination of archive and clearer outages preserve the local report. Killing a pipe writer during output and a file writer between flush and checkpoint demonstrated the two recovery paths. The full offline suite passed 108 scenarios and 422 steps, four unit tests and both integration regressions. [Recovery commands](docs/experiments/media-hardening.md#recover-progress-during-an-outage) · [Media scenarios](features/applications/media.feature)

### Local indexed playback

The 20,942,636-byte film matched its source after seek and resume. A cold seek fetched six blocks and replay with the staging blocks offline fetched zero. The release experiment sampled 6,536 KiB and 6,616 KiB of peak playback memory for approximately 32 MiB and 256 MiB of media. The offline suite passed 110 scenarios and 428 steps, five unit tests and both integration regressions. [Walkthrough and measurements](docs/experiments/media-indexed.md) · [Indexed scenarios](features/applications/indexed_media.feature)

### Membership, paid playback and seed income

The [six paid media scenarios](features/applications/paid_media.feature) exercised activation after posting with Mira offline, a race under one custodian limit, cached replay and a switch from Alice to Carol during playback. Jo replaced an uncertain dispatch by naming its request. The clearer lost its reply, and two reconciliations recovered the same signed posting with the key service offline. After the final block was restored, the output matched the source with 1,024 credits posted and 256 still reserved under the original 1,280-credit cap. The unmatched dispatch earned nothing.

In a separate screening a second member paid Jo twice at 512 credits per block for the index and opening payload. Both signed entries appeared in the buyer’s bill and Jo’s earnings. His own delivery allowance stayed unchanged. [Commands and recovery steps](docs/experiments/media-indexed.md#buy-access-and-play-from-households)

The offline suite passed 116 scenarios and 450 steps, six unit tests and both integration regressions. The release build passed the [32 MiB paid swarm trial](experiments/storage/cas-paid-swarm.feature) with concurrent deliveries, recovery and retention settlement. These checks still used a shared lab for the service operators.

### Separate operators and credential rotation

The [operator scenarios](features/services/media_operators.feature) passed in the 118-scenario, 457-step offline suite. Six unit tests and both integration regressions passed. A separate release trial used Landlock restrictions on the viewers and service processes. Both networks refused Jo’s old credential. A conflicting key blocked authentication for that subject. A conflicting assignment blocked only its collection. A third catalog returned the same signed edition and a moved household remained reachable.

After the studio, original catalog and Bob disappeared, Jo finished through the library with 1,024 credits posted and 256 still reserved. The replacement posting survived a dropped reply and two reconciliations across service restarts. The output matched the source. A reader without delegated authority could not renew. A household could refuse independently. Retained playback material worked during a key-service outage while fresh issuance failed. [Reproduction and wire examples](docs/experiments/media-operators.md)

### Purchase measurements and recovery

The [four-purchase comparison](experiments/media/kerux-cost-measurements.json) measured 48 cold purchases across independent custody and payment history lengths. Each delivered the same 32 MiB for 33,280 credits. Snapshots reduced median purchase time from 2.033 to 1.665 seconds. The experimental four-order batches used 329 circuits instead of 425 and took 3.270 seconds. Batching remains opt-in. The custodian recovered the same state after a deleted or truncated projection.

The offline suite passed 119 scenarios and 460 steps, six unit tests and both integration regressions. The existing [paid swarm](experiments/storage/cas-paid-swarm.feature) and [paced archive](experiments/media/performance.feature) regression trials passed. The archive trial decoded 3,000 frames with four concurrent seek requests over the ten-minute programme.

### Architectural fitness test passed — the organizer exits

The [release driver](experiments/media/exit.py) and [long-running scenario](experiments/media/exit.feature) passed the short exit and four paced comparisons. The short output matched all 20,942,636 source bytes. Both paced swarm attempts matched the same 8,827,916-byte source and decoded 3,000 frames plus audio. The interrupted single route stopped after 1,050 frames. It retained the correct 3,145,052-byte prefix.

Jo bought access once for 100 credits, earned 512 selling cached blocks in the paced run and spent his original 8,960-credit delivery cap exactly. When Bob disappeared, the rotated viewer recovered the same edition through the library. The lost posting was recovered once. Repeated reconciliation and projection rebuilds preserved the signed statements. Bob’s separate 12-credit retention installment stayed on hold. The [independent verifier](experiments/media/verify.py) found no duplicate charges, unmatched dispatches or unexplained debits. No manual intervention or call to Mira or an administrator was needed after publication.

In these two scheduled conditions, the three-route system completed one additional screening at 6,400 additional committed credits, including the concurrent reader’s deliveries. Both controls funded the same three retention agreements. The automated trial does not estimate human labor savings. [Measurements](experiments/media/kerux-exit-measurements.json) · [Walkthrough, model and limitations](docs/experiments/kerux-exit.md)

## Trust Network workspace verified on 2026-12-12

The [migration inventory](docs/architecture/migration.md) maps the original monolith to a root SDK, ten foundation and contract crates, nineteen services, six capabilities, three applications, three tools and a test package. The [decision record](docs/decisions/0001-workspace.md) describes the public boundary and command compatibility.

Formatting, Clippy with warnings denied, release builds, six unit tests, the two archive regressions, the dependency test and all 119 scenarios with 460 steps passed. The [standalone SDK client](tests/architecture/consumer) received 42 for Mira and a circuit refusal for an observer. Both directions of the cross-version pickup test passed. Payment and custody projections rebuilt byte for byte. The Python archive checks, paid 32 MiB recovery, ten-minute archive screening and 48 cold purchases passed. [Methods and observations](docs/experiments/workspace-verification.md)

The [original exit trial](experiments/media/exit.feature) passed the 20,942,636-byte short run and all four paced comparisons under mandatory operator isolation. The interrupted swarm decoded all 3,000 frames within Jo's 8,960-credit cap. The interrupted single route retained its prefix. All five cases reconciled without unpaid dispatches, repeated bytes or publisher or administrator intervention. [Final release measurements](experiments/media/workspace-exit-measurements.json)
