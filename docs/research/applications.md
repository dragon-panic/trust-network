# Six applications and the cost of leaving

[Report and recommendations](README.md) · [Platform mechanics and evidence](platforms.md) · [Technology and reuse](technology.md) · [Experiments](experiments.md)

These are proposed implementations. The rows apply each [platform's documented primitives](platforms.md) to the same requirements. A row can call for substantial new code or an outside service. It makes no claim that the complete application ships. Costs below identify what has to be built, operated and trusted. Where local measurements exist, their limits matter.

## 1. Personal accounting

Mira imports a bank statement on a train. A week later she wants an accountant to examine three transactions. The accountant needs evidence of the originals and a way to suggest corrections. Giving the accountant an encrypted copy of the whole ledger and its key would be an expensive way to save three clicks.

**Minimum.** A local file or embedded database, exact amounts with currency and scale, balanced postings, stable transaction identifiers, duplicate detection, corrections and a reproducible export. Keep original statement bytes and transformation provenance. A replaceable importer proposes entries. The ledger validates and commits them. Nothing here requires enrollment, a paid host, a global identifier or an Internet connection.

| Platform | Implementation and limiting cost |
| --- | --- |
| Ethereum | Keep books off-chain. Reconcile chain receipts locally where relevant. Public commitments add fees and may reveal timing without authenticating a bank statement |
| Holochain | Keep private entries on the source chain. Publish agreed extracts to the accountant's cell. A conductor and DNA are substantial overhead for the first import |
| Freenet | A private delegate holds local secrets. A contract can carry encrypted extracts, but making the books publicly replicable adds retention and metadata costs |
| Sandstorm | Give each business its own grain and share an export or restricted review grain. A grain-wide invitation is too broad for three rows |
| Goblins | Give the reviewer a facet that answers only the selected queries and accepts suggestions. Supply storage, backups and UI separately |
| Pear | Replicate a dedicated encrypted journal feed to a second machine. Separate the review feed because readers can retain its entire history |
| Urbit | A Gall agent owns the journal and answers selected peer requests. Convenient for existing ships, expensive onboarding for a spreadsheet user |
| Solid | Use a local client plus a pod folder of statement extracts with policy for the accountant. Test currency and correction semantics between clients |
| Earthstar | Sync receipts and proposed edits in a private group. Have one ledger finalize postings and resolve duplicate imports explicitly |

**TN path.** Start outside TN. If signed publication is useful, a [personal network](../applications/tn-node.md) can operate locally. For review, produce a separate encrypted extract with its own key and an [item grant](../decisions/0025-item-readers.md). A right to fetch one ciphertext is weaker protection than restricting which plaintexts a shared key opens. Keep bank connectors in separately authorized services. Supporters can fund tax rule updates. Hosted reconciliation, professional review and filing can be separately priced services.

**Exit test.** Remove the app, restore the journal into a second client, regenerate balances and prove that importing the same file adds zero postings. Then change accountants. Their prior copies remain. A user can withdraw support or stop paying for a bank connection and keep using the same local ledger.

## 2. Private messaging across devices

Jo's phone is offline, his laptop is online and a group removes his tablet. Which device can read a message sent during that change? A stable name and an encrypted circuit supply only part of the answer.

**Minimum.** Verify identity through an independently checked channel, bind device credentials to it, maintain per-device sessions or group epochs, distribute fresh key material, queue encrypted envelopes with expiry, deduplicate retries and send attachment keys inside protected messages. Keep group membership decisions ordered relative to encryption epochs. [Signal's Sesame specification](https://signal.org/docs/specifications/sesame/) addresses asynchronous multi-device session management. [MLS architecture](https://www.rfc-editor.org/rfc/rfc9750.html) separates group cryptography from authentication and delivery. These are different designs. Neither gives an operator an abuse policy or a phone a background execution guarantee.

| Platform | Implementation and limiting cost |
| --- | --- |
| Ethereum | An optional key commitment could be public. Keep membership, traffic and envelopes elsewhere. Wallet control offers no session ratchet |
| Holochain | Use signals for online peers and encrypted DHT records or mailboxes for delayed delivery. Model each device and reconcile group changes separately |
| Freenet | Start with [River](https://freenet.org/river/) as a room and delegate example. Independently verify epoch changes, private attachments and key custody before promising comparable privacy |
| Sandstorm | A grain can queue mail while phones sleep. End-to-end protection requires independently trusted client code if the server is outside the trust boundary |
| Goblins | Give senders restricted inbox references. Durable queues, device fan-out, spam quotas and forward secrecy still need designs |
| Pear | Direct encrypted streams and replicated feeds suit chat. Retained feeds and offline readers require careful epoch and history policy. [Keet](https://tether.io/news/tether-bitfinex-hypercore-backed-holepunch-launch-keet-mobile/) supplies a deployment reference |
| Urbit | Ship messaging and subscriptions supply routing and state. A hosted ship can see app plaintext unless another client-side layer protects it |
| Solid | A write-limited inbox can receive encrypted messages. Notifications, ordering, delivery retries and device state need an application profile |
| Earthstar | Sync encrypted room entries. A disconnected replica may learn of removal late. A shared secret alone cannot supply per-device exclusion |

**TN path.** Use network recognition as one input to device verification. A user must decide whether to trust a replacement after recovery. Trial [OpenMLS](https://github.com/openmls/openmls) with a separate delivery service, a mailbox quota and encrypted attachment custody. Local clients own plaintext and decide whether to transfer old history. A group authority decides who may join. A relay can observe timing, delay traffic or refuse delivery. A removed tablet retains old material. A sender ignorant of a removal can still send under an older epoch. Require a fresh epoch for the strongest mode and accept the availability cost.

**Exit test.** Replace the relay with two devices asleep, redirect senders, drain or expire the old queue, detect missing envelopes and verify the removed device cannot decrypt a later-epoch message. An old provider can withhold outstanding mail. Independent providers can sell availability, push integration, moderation and attachment retention. Expect the hard costs in device recovery, abuse handling and mobile operations.

## 3. Video publishing and discovery

A film appears in two catalogs. One ranks by sponsorship, the other by the tastes of a local film club. The viewer changes catalogs halfway through playback. The meaningful question is which purchases survive.

**Minimum.** Keep the publisher and edition, encoding manifest, encrypted blocks, authorization to play, prices for delivery, custody promises, captions, discovery and ranking separable. Run playback, watch history and final personalization locally where practical. Transcoding, indexing, popular replicas and regional delivery can exploit scale. A paid editorial list can be small and human.

| Platform | Implementation and limiting cost |
| --- | --- |
| Ethereum | Settle pooled royalties or issue transferable entitlements where public terms help. Stream elsewhere. A token still needs a key and delivery provider |
| Holochain | Use DHT entries for catalogs and reviews with independent validators. Keep large renditions in stores paid for bytes served |
| Freenet | A public contract can merge signed announcements and ratings. Demand-based caching leaves a cold back catalog needing retention |
| Sandstorm | A publisher grain can manage releases. Connect it explicitly to transcoders and delivery infrastructure. The home server's uplink limits direct service |
| Goblins | Compose a catalog object, quote objects and narrowly scoped playback grants. Move media over a separate bulk channel |
| Pear | Seed rendition blocks through Hyperdrives and replicate selected ranges. A publisher still needs live seeds, adaptive playback and accounting |
| Urbit | Subscribe to publisher agents and keep a local watchlist. Let external stores handle high-rate range delivery |
| Solid | Publish linked metadata and retain private preferences in a pod. A compatible indexer needs a shared vocabulary and a permission model |
| Earthstar | Replicate small curated lists and viewing notes. Avoid synchronizing entire films just to discover titles |

**TN path.** [Kerux's recorded trial](../experiments/kerux-exit.md) separates membership and delivery. In the interrupted paced run three routes finished 3,000 frames where one route stopped at 1,050. The first cold seek during interruption took 27.33 seconds. The recovered screening is evidence for substitution. The seek is a reason to benchmark an ordinary CDN. These are local trials with accounting credits, not Internet performance or market prices.

**Exit test.** Preserve publisher follows, exact edition, local progress, valid key rights and delivery receipts while replacing one catalog and one store. Ask a replacement to honor an entitlement issued elsewhere before counting it portable. Price cold starts, cache misses, moderation, rights disputes and creator support. Recommendations can earn subscriptions or sponsorship. Disclose paid placement and allow a local rerank so an index cannot silently redefine the publisher's identity.

## 4. Marketplace

Two people accept the same offer for the last bicycle while one seller's device is offline. A converged record of both acceptances is excellent evidence for a dispute. The seller still has one bicycle.

**Minimum.** Separate revocable listings, signed time-bounded quotes, private negotiation, agreement, exclusive reservation, payment hold, delivery, inspection, release, refund and appeal. Name a decision maker for each, including who pays if a carrier disappears. A seller can allocate the last unit, an escrow agent can hold funds and an arbitrator can apply an agreed remedy. If these are independent, require expiry and compensation when one accepts and another refuses.

| Platform | Implementation and limiting cost |
| --- | --- |
| Ethereum | A contract can atomically reserve on-chain inventory and funds. Real delivery needs an oracle, buyer acknowledgment or arbiter |
| Holochain | Validate offer histories and coordinate signers for acceptance. A scarce item still needs a recognized reservation rule across competing buyers |
| Freenet | Merge public listings, retain signed negotiations privately and obtain a seller-confirmed reservation outside the convergent catalog |
| Sandstorm | Give a shop grain inventory authority and connect it to payment and shipping providers. Buyers rely on that operator's records |
| Goblins | A seller actor serializes reservations. Pass a redemption facet to the buyer and require durable recovery for outstanding promises |
| Pear | Replicate a signed offer feed and private negotiation log. Wait for the seller's durable receipt before shipping against a speculative view |
| Urbit | A merchant agent confirms a sale. Preserve the signed evidence outside that merchant's ship for an independent claim |
| Solid | Exchange linked quotes and receipts across pods. A separate allocator must order competing claims or implement a conditional sale at one resource |
| Earthstar | Replicate a bazaar and reviews offline. A local acceptance stays provisional until the designated allocator responds |

**TN path.** Reuse the separation in [file inspection](../architecture/service-composition.md). A reservation, earned amount and posting are separate. [Reputation](../../services/reputation/README.md) checks a chosen witness, [arbitration](../../services/arbitration/README.md) signs a disposition and [insurance](../../services/insurance/README.md) calculates a capped indemnity. None is a complete bicycle marketplace. A new fulfillment profile must say what counts as delivery, when a hold expires and how a ruling takes effect. Keep searches and comparison local when possible. Price fraud review, capital tied up, claims staff and false positives alongside processing fees.

**Exit test.** Close the listing site after the hold. Both parties should reconstruct the terms, contact the agreed arbiter and obtain one final disposition. A buyer can take signed references elsewhere. Another market can discount witnesses it has never heard of. Competition depends on continuing to reach counterparties and enforce agreements after the storefront changes.

## 5. Federated knowledge garden

Two authors edit the same paragraph on a flight. An agent summarizes both versions. One author publishes a redacted edition and later retracts it. These are four operations with different authority and privacy consequences.

**Minimum.** Local text and attachments, stable links, attributed edit history, explicit concurrent versions, a reviewable publication boundary, provenance of quotations and generated material, and selective subscriptions across independent gardens. [Automerge](https://automerge.org/docs/reference/documents/conflicts/) can preserve concurrent changes while presenting a deterministic value. That is useful for drafts. It cannot decide which sentence an author endorses.

| Platform | Implementation and limiting cost |
| --- | --- |
| Ethereum | Optionally timestamp a digest under a shared public order. Keep drafts and sensitive citation graphs off-chain |
| Holochain | Validate signed publication and link types within a DNA. Bridge schemas explicitly between communities and add an editor merge model |
| Freenet | Merge public editions and replies under contract rules. Preserve private drafts outside replicated state. Retraction cannot erase readers' copies |
| Sandstorm | A notebook grain supports a close working group. Cross-grain citation, offline editing and durable public links need adapters |
| Goblins | Give the summarizer an object exposing only approved fragments. Bound its output path and require human publication authority |
| Pear | Use author feeds and an Autobase index. Treat a signed edition as distinct from a view that can be recomputed |
| Urbit | Subscribe to garden agents and publish revisions through desks or agent APIs. External participants need bridges and stable public addresses |
| Solid | Represent sources, citations and derivatives as linked resources. Test pod moves against absolute links and incoming references |
| Earthstar | Sync selected namespaces or shares, retain author versions and apply an editor CRDT inside documents. Test prefix pruning and invitation leakage |

**TN path.** Edit locally, optionally synchronize drafts, then publish an exact signed edition with [stable and exact links](../decisions/0011-resource-links.md). A summary is a separately attributable derivative carrying its input references. Give a remote model only the selected excerpt if the author accepts that disclosure. Keep prompts, embeddings and cached outputs in the data inventory. [Scoped federation](../applications/federation.md) can convey recognition. Reading the work still requires separate access. A private link can expose the existence of a relationship even when its target cannot be opened.

**Exit test.** Move one collection, change editors and remove an indexing provider. Resolve an exact quotation and a following link, surface a concurrent title edit and check that private drafts never reached the public index. Independent editor, archive, translation, search and model services can charge for distinct work. The dominant costs are merge UX, provenance preservation and preventing accidental disclosure.

## 6. Rent a personal computer and then move it

Mira pays a host to run a scheduler and a notebook. She opens them from a phone. She wants tomorrow's reminder to fire once after a move. She would also like the old host to forget her notes. Only the first wish has a plausible protocol if the host has already seen the plaintext.

| Platform | What to move and what can break |
| --- | --- |
| Ethereum | Move the front end, RPC endpoint and index. Addressed contracts persist on their chain. Hosting arbitrary private jobs still needs a separate computer |
| Holochain | Move conductor state, keys, compatible DNAs and UI. Stop the old writer to avoid a chain fork. A host with the keys can keep a copy |
| Freenet | Reacquire public contracts and export all delegate state. A successor contract or forgotten private variant can strand the user |
| Sandstorm | Restore grains into compatible packages on a second server. Recheck roles, links, external APIs and scheduled tasks. This is a strong hosted control |
| Goblins | Restore persistent actors, outstanding operations and reachable sturdy references. Routing and remote promises complicate host substitution |
| Pear | Reseed complete drives, copy private application state and secure signing authority. Sparse caches can hide missing blocks |
| Urbit | Stop and move the entire pier. Preserve network continuity, verify one live ship and handle key compromise separately. This is a strong whole-computer control |
| Solid | Move data, discovery and policies, then retarget workers and absolute links. A pod alone does not run a scheduler |
| Earthstar | Populate a replacement replica, verify completeness and redirect peers. Recurring execution and exclusive leases are additional services |

**TN path.** Keep the participant root and approval client independent of the rented compute host. Give the host a distinct identity for the scheduler and only the work queue it needs. If the notebook must stay confidential from the host, run its editor and decryption on a trusted device. Use the host for encrypted sync. If the rent buys full-text server search, disclose exactly what the server sees. A mobile browser served entirely by that host changes the trust decision.

1. Inventory releases, schemas, data cutoffs, pending effects, grants, provider-specific subscriptions, billing, recovery factors, keys and external dependents. Verify a copy with a second tool before canceling the first host.
2. Stage compatible apps without writer authority. Stop old scheduling and obtain final evidence. Have the service accepting effects reject the prior writer after a defined cutoff. Deduplicate each occurrence by a stable job and scheduled time.
3. Use [cooperative collection handoff](../services/identity.md#move-a-collection-and-reopen-it) where applicable. Reissue provider-specific permissions, rotate exposed secrets, repoint discovery, resubscribe and reconcile unacknowledged work. A host move can leave the IDS entirely unchanged.
4. If the host disappears, [recovery](../decisions/0028-local-recovery.md) may yield a verified prefix. Suspend ambiguous effects. A local fence is insufficient against another independent writer. State what was lost and which actions need settlement.

**Exit test.** Disable the old route and run through the next scheduled occurrence. Verify exactly one accepted effect **at a cooperating recipient**, a usable mobile client, readable history, costs through cancellation and a second export. Without deduplication at the final sink, report uncertainty. Compare the host's price with self-operation including patching, on-call time, idle capacity, backup restoration and assistance leaving.

[Choose the next experiment](experiments.md)
