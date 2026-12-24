# Publish once, follow from any reader

**Retired · 17 December 2026** · [Publishing vision](../docs/design/trust-network-publishing.md) · [Trust Internet design](../docs/design/trust-network-design.md) · [Publication model](../docs/decisions/0046-publications.md) · [Public mirrors](../docs/decisions/0047-public-mirrors.md)

## Implementation and verification

Start with the [participant guide](../docs/applications/publications.md) and [proof format](../docs/protocols/publications.md). The [runnable examples](../tests/acceptance/publications.rs) cover an authorized journal, an outside reader starting from home, a withdrawn recommendation, a corrected cut and independent changes of provider. The [private collection scenarios](../features/applications/private_collections.feature) exercise key custody and access changes. The [collection exit scenarios](../features/network/collection_exit.feature) cover grants and uncertain cutoffs. The original scope follows below.

The [live trials](../docs/experiments/publications.md) used 1, 10 and 100 processes with independent homes and synthetic payloads. The 1,000-reader audience remains a separate simulation. Shared discovery cost two cold observations per authority at every live audience size and zero on the warm poll. After simultaneous expiry at 100 readers, one key required one refresh per operator. The [overload tests](../services/record-directory/src/breaker.rs) exercise refusal and recovery with controlled clocks. [ADR 0048](../docs/decisions/0048-public-query-admission.md) covers admission during outages. [ADR 0049](../docs/decisions/0049-irs-resource-store.md) records why the IRS retains its subject stream.

The installed offline launcher passed the six baseline features, publication scenarios, outside SDK and architecture checks and workspace suite. The workspace snapshot passed 260 scenarios and 967 steps. Focused checks on the later edits cover portable withdrawal history, seed retries, signed proofs, interrupted upload, peer reconciliation and the outside reader. The [vectors](../interop/publications.json) reproduce byte for byte with the [Python implementation](../interop/publications.py).

## Original scope

The grower saves a four-minute video. Jo can open it from a direct link before she tells anyone else. She announces it in *Field notes*. María recommends the first cut with a note about the ditch at 2:35. Jo follows both publications, sees the video once and can tell who made it, who recommended it and which cut María watched.

**First working result** — do that on a personal network using the existing authorized Identity Data Service (IDS) path. Let the grower replace the video without announcing it. Show Jo that María reviewed an earlier edition. Then announce the correction as a separate entry. Jo sees one new entry.

**Distribution goal** — a stranger who knows the grower's identity can open her public home, follow *Field notes* privately and read the next edition without the grower approving a reader, keeping a subscriber list or serving a request per follower. Measure the work at her IDS **and** at the network's Identity Resolution Service (IRS). A popular publication should cost its publisher roughly the work of supplying an edition to the chosen mirrors and seeds.

## What to build

| Participant action | Application responsibility | Durable records |
| --- | --- | --- |
| Save or revise a work | Files or another authoring application manages drafts, signatures, availability and access | Library, individual resources and exact editions |
| Introduce a work to an audience | A publication editor serves authors and curators alike | Publications, entries and optional signed reviews |
| Follow and organize sources | Reader checks for changes and assembles personal feeds | Private subscriptions, saved views and reading state |
| Open a selected target | The host offers an authorized viewer, player or application | Optional private pins, saved copies and annotations |

These are roles. Start with one editor and one reader using the [participant SDK](../src/lib.rs), [Files and Viewer](../docs/applications/files.md) and the [garden trial](../runtime/tn-app/src/garden.rs). The editor can publish a reference to an application without building it. A homepage application is optional. Keep signing, disclosure, installation, execution and spending with the [trusted host](../docs/decisions/0030-local-application-authority.md).

Use named IDS collections where placement, permissions or key custody differ. Several publications can share one collection. One publication can reference works held by many identities and providers. An owner can still authorize a library manager to list a collection. A visitor gets only the published selections and whatever direct access the visitor independently holds.

## One public read, from a name to the bytes

1. Jo selects a network he has already verified. His Reader derives the address of **home** from the grower's identity. This is the only publication address it can assume.
2. Jo's chosen record Directory checks its cache and approved peers. On a cold miss it asks the pinned network's IRS for the public assignment of that exact collection, then asks the assigned IDS for the public edition. A network must support this limited public lookup before a cold reader can start from an identity alone.
3. The Directory returns the signed pointer and evidence. Jo verifies the network's decision using his local pin, the grower's signature using the recognized credential and the acceptance receipt using the assigned IDS credential. The signed edition commits to the Archive root. Tomorrow a different Directory can carry the same proof.
4. Jo obtains the home document by hash from an Archive under his delivery policy. He selects *Field notes* and saves its stable address. Browsing the journal need never download the video. A direct video link skips home and the journal entirely.

Build the editorial and reader behavior in steps 1–3. Steps 4–6 add the public path and are independently testable with a small signed fixture. Step 7 can run separately. Use step 8 to measure the combined result.

## 1. Publish and open by reference

- [x] Define a versioned publication schema with title, description, form, optional presentation hints and entries. Reuse the IDS envelope for the publisher, item address, schema and revision. An entry has a stable ID, one or more named references, optional title, summary, tags, editorial date and attribution. Keep publisher commentary distinct from verified target metadata. Bind a review to the exact edition it evaluates.
- [x] Give home a deterministic item address under the subject in the selected network. Specify and test the collection name, item key derivation and schema with independent vectors. Keep the existing reserved service descriptor collection separate. Allow an empty home and an identity with no home. Since an IDS removal retires an address, test suspending and restoring public release separately from deleting the item.
- [x] Support creating, previewing, signing and conditionally revising publications. Show which addresses and descriptions will become visible. Never copy a private capability, local path or library key into a public entry. Follow [stable or exact links](../docs/decisions/0011-resource-links.md) across hosts. Use explicit network selection for qualified links.
- [x] Encode all four forms as one document with a form field and an array of entries. Start with a small fixture within the [record validator's](../crates/trust-protocol/src/resources.rs) eight named links and 32 KiB inline limit. For larger editions use the existing [signed item stream](../docs/services/identity.md#read-signed-item-data) to carry the same complete document with references in its body.

**Check** — browse home, an unlisted publication by direct link, a public description of a restricted notebook and two different descriptions of the same application. No public operation lists all publications, drafts or collections. A guessed address provides no private read authority. Opening home runs no application. An interrupted upload leaves the prior edition readable.

## 2. Distinguish a new edition from a new entry

| Form | What the publisher controls | Default reader question |
| --- | --- | --- |
| Single | One selected work, such as a report or recommended software release | Which edition is selected now? |
| Set | Membership, such as a portfolio or people directory | What belongs here now? |
| Ordered list | Membership and deliberate order, such as a top ten | What is the current selection and order? |
| Published feed | Entries in the publisher's chronological order | Which entries here haven't I seen? |

- [x] Check the publication's signed revision and digest. Skip an unchanged body. For a newer edition, fetch and verify the complete document. Reject duplicate entry IDs. Keep the previous copy if retrieval or verification fails. Use [IDS notices](../docs/services/identity.md#follow-changes) as optional refresh hints.
- [x] Compare entries locally by publication address and entry ID. Preserve IDs across edits and moves. A second announcement gets a new ID even when it links to the same work. A change to the linked work alone leaves the publication unchanged. Following the work is a separate choice.
- [x] Show the latest selection for singles, sets and lists. Ignore order for sets. For feeds, highlight unseen IDs in the supplied order. Save the verified edition and seen IDs together so retries and reordering produce no new alerts. Keep read status separate. An absent entry has left the selection. Its target may still be available.

**Check** — while Jo is away, revise a report twelve times, reorder the top ten five times and publish thirty journal entries. With all entries retained, show one current report, one current list and thirty new entries. A backdated addition counts once. Correcting its title counts zero times. Repeat with only the last twenty entries retained. Jo sees twenty and the reader makes no claim about what it missed.

**When to extend** — encourage feed publishers to retain earlier entries. If a publisher adds and removes an entry between checks, the reader may never see it. Introduce a change history only for a demonstrated need to recover missed entries. Measure bytes and refresh time before adding publication pages or incremental synchronization. Archive can already reuse identical blocks.

## 3. Make follows portable

- [x] Save a follow as a [private value](../docs/protocols/private-collections.md) with the source's network and stable address, change preferences, labels and freshness policy. Store saved queries, exact pins, reading progress and annotations separately from disposable indexes and provider cursors. Keep device approvals local. A pin identifies an edition. Offer a separate save for offline bytes and any required reader material.
- [x] Build a personal feed from selected follows. Group identical verified editions while retaining each introduction and reviewer. Show two cuts separately when a review covers only one. Deduplicate syndicated reviews by their signed reference. Keep unread state per introduction. Let Jo publish an edited selection without exposing the private query.
- [x] Follow only the named source by default. Bound optional traversal by depth, distinct visits, bytes and disclosure policy. Handle cycles, denied targets and unavailable branches. Give a player the gardening subset through a separate encrypted collection or a host-mediated selection. Keep family records, payment choices and reading history outside that grant.

**Check** — remove María's recommendation, revoke the first reader's future access and open the same follows with an independent reader. Preserve the direct follow, exact save and note. Unfollowing the grower leaves a paid membership alone. A public follow can be saved offline. A later direct request may reveal interest.

## 4. Serve a public copy without a reader grant

Today a [fresh item read](../docs/services/archive.md#reading-the-same-resource-through-a-new-supplier) still visits the assigned IDS. Introduce a distinct SDK operation for obtaining a publicly released edition. Keep private reads, current authorization and writes on their existing paths. Apply network admission and supplier terms independently of free access to the work.

| Reader asks | Evidence to return | What can go wrong |
| --- | --- | --- |
| Is this the edition I saved? | Exact signed revision, original IRS lookup and signed decision, IDS acceptance receipt, verified bytes | Missing evidence or unavailable bytes |
| What's the newest copy you've seen? | Verified edition plus a signed observation within the allowed age | Stale, incomplete, conflicting or withdrawn |
| Is this still current? | Request-bound resolution and authoritative response for the current assignment | Current state unavailable if the authority cannot answer |

- [x] Give the publisher an explicit public release action. Stage the [Merkle edition](../docs/services/identity.md#pin-a-merkle-edition), arrange initial stock and independently test retrieval. For a free public copy, distribute the root-bound reader material with the public release. Use separate encryption for restricted works. An index can be public while a linked work requires membership. Report acceptance, seeding and announcement failures separately and make each retry safe.
- [x] Define the portable evidence for an accepted release. Verify the pinned network, subject, requested item, schema, credential and assignment at acceptance, provider signature, receipt digests, revision chain and content commitment. Publish only evidence cleared for public disclosure. If the existing receipt would reveal a private locator, use a dedicated public assignment or a new scoped attestation. Never expose a private placement through a proof.
- [x] Start with opt-in public placement at the IRS and an authoritative IDS lookup by known address for home and explicitly released works. Keep unrestricted lookup of a public placement separate from any right to enumerate that collection. Return a signed observation binding network, item, exact revision digest or withdrawal, assignment revision, observation time and deadline. Bind fresh answers to the caller's challenge separately. A cache hit cannot reset the observation clock.

**Check** — a stranger with network access discovers home and reads a video through a new Archive without owner action. Rotate the publisher's key. The old accepted edition still verifies. A backdated replacement signed with the old key and lacking matching acceptance fails. With a saved copy, stop all providers and verify locally. With only a pin and no supplier, report missing content.

## 5. Let the Directory mirror the IDS and IRS

The [record Directory](../docs/services/record-directory.md) already replicates signed records and resolves through peers. Today its values have a 2,048-byte limit and a maximum lifetime of 24 hours. Its [client](../crates/trust-client/src/directory.rs) resolves each distinct publisher on each page. A naïve mirror would still send readers back to the IRS.

- [x] Define distinct, versioned lookup keys for a public edition and public credential recognition. Derive them from canonical network, subject and resource coordinates as applicable. Match the expected issuer and scope even when several publishers occupy a key. Keep supplier advertisements separate. Test collisions of record IDs, full keys and partial pages.
- [x] Carry small references inline and address larger evidence bundles by digest. Separate the publication revision from the Directory renewal counter and the issuer's freshness deadline. Renewing an advertisement cannot announce a new essay. Test a quiet publication beyond 24 hours. Compare short renewed listings with persistent signed references plus bounded refresh. Specify withdrawal retention and replay protection before extending any lifetime.
- [x] Let the publisher or authorized operator seed selected mirrors after acceptance. Support a cold miss through an approved origin. Today's publish call authenticates the record owner. Add an explicit relay path for original signed evidence, or let the mirror sign its own listing of that evidence. Never give the mirror the publisher's signing key. Journal pending distribution and retry the identical decision after a lost reply.
- [x] For IRS evidence start with public credentials. Verify the network signature against the local attachment. The existing [recognition](../crates/trust-protocol/src/federation.rs) gives a revision. Add a reusable, time-bounded IRS observation for cached reliance. Keep the existing [nonce-bound resolution](../crates/trust-protocol/src/resolution.rs) for fresh requests. Bundle evidence with a pointer to avoid recursive Directory lookups. Mirror only explicitly public routes or assignments. Preserve conflict and withdrawal decisions.
- [x] A reader remembers the greatest verified revision and digest for each authority and scope across restarts. Reject rollback, stop on equal-revision conflicts and report gaps awaiting verification. A verified withdrawal supersedes older copies. An empty or incomplete lookup cannot prove withdrawal. A first-time visitor may miss a newer record. Show the observation time and allow an explicit fresh check.

**Check** — on established circuits a warm reader path makes zero per-item calls to either origin during the freshness window. After expiry distinguish an available historical copy from a current answer. Repeat through a provider move, an unavailable mirror, key recovery, forged evidence, conflicting peers and replay of a withdrawn listing. A missing public record never triggers private collection enumeration.

## 6. Protect both origins under load

- [x] Start with the reader's chosen Directory. Serve verified records within the tighter of issuer and reader limits. Share one in-flight refresh per key, scope and freshness requirement per operator. Bound upstream concurrency, peer hops, response sizes, timeouts and retries. Keep discovery read-only. Route durable replication through explicit operator work.
- [x] Adapt the [tracker breaker](../tools/tn-node/src/breaker.rs) for Directory requests to both authorities. Authenticate overload scope, issuer and deadline. Keep timeouts local. During cooldown use approved peers, then admit one recovery probe per operator with jitter and reopen gradually. A refusal stops that route. A mirror cannot satisfy a fresh challenge on the authority's behalf.
- [x] Exercise the first visit with no copies, simultaneous expiry, an overload on the first request, two busy mirrors, network partition and recovery in both orders. Compare publisher push, demand-driven refresh and direct polling. Check what each service learns, including the lookup key and the requesting operator.

**Check** — 100 simultaneous requests through one cold mirror for the same public observation cause at most one concurrent origin refresh. During a signed cooldown no ordinary retry reaches that origin. A reader requiring fresh authority sees an explicit failure during an outage. Measure probes across independent mirrors as well as within one.

## 7. Test the IRS as a profile over network-owned resources

Run this experiment independently of publication delivery. The [current IRS](../services/directory/src/lib.rs) already signs network decisions. Keep it as the control. A shared store earns its place if it simplifies operation while preserving the same decisions and failure boundaries.

- [x] Represent network-issued credential, placement and service decisions as versioned resources under the network identity. Preserve the subject's original signed registrations. Keep enrollment, rotation, recovery, scoped federation and consistent resolution under IRS commands. Deny generic resource edits to these records. Keep one authoritative history and snapshot per decision.
- [x] Bootstrap from the locally pinned [attachment](../docs/applications/invitations.md). Start the authority and open its backing store without resolving itself, consulting a mirror or obtaining an introduction from itself. Keep the operator's signing secret outside public storage. Test a cold start with ordinary IDS hosts unavailable.
- [x] Preserve endpoint approval for the same pin. On a changed network key show the old and proposed fingerprints and suspend affected operations. Require explicit replacement after independent verification, for example by calling the operator at an already known number. Preserve the prior pin for historical evidence. Test refusal, restart and a counterfeit self-signed network. Defer automatic rotation.

**Decision** — compare replay, outages, concurrent updates, operator work and dependency direction against the control. Keep separate storage if sharing introduces circular calls or weakens isolation. Record the outcome in an ADR before changing the service boundary.

## 8. Prove the cost of a reader and the cost of leaving

Use the [audience trial](../docs/experiments/merkle-archives.md#reconcile-a-thousand-readers) as a behavioral baseline. It uses one live subscription and simulated reader states. Use separate processes and homes for the new load trials. Report live callers, simulated readers and already open circuits separately.

- [x] Compare 1, 10 and 100 simultaneous readers through one shared Directory and through independent mirrors. Scale to 1,000 where practical. Fix the edition, refresh policy and supplier stock. Separate first attachment, circuit establishment, polling, release propagation and payload delivery. Include an unpopular journal served directly.
- [x] Count origin calls and bytes separately for the IRS, IDS and first Archive. Include probes, credential lookups, signatures, replication, upstream fills, storage, fees and total traffic. Report median, 95th percentile and last discovery time, stale responses, missed entries and duplicate notifications. Repeat when the publisher is offline and when every cache has evicted the work.
- [x] Move the grower's IDS on Friday using a verified cutoff. Publish on Saturday. Replace the curator, Directory, Archive and reader one at a time. Reconcile without rebuilding public follows. Reauthorize restricted access separately. Check the original review, saved cut and remaining grants. A lost host with an uncertain cutoff must leave writes suspended.

**Done when** — a new reader can complete the opening story from a pinned network and the grower's identity. A warm mirror serves the next reader without upstream work on that item. With mirror count and freshness fixed, origin refreshes follow changed keys and refresh intervals as readership grows. Report where that stops holding and who pays the additional cost.

## Verification and handoff

Run the existing baseline from the repository root with the [offline launcher](../tests/sandbox/README.md). Add new scenarios under [applications](../features/applications/), [services](../features/services/) and [network](../features/network/) as each step lands.

```sh
"$HOME/.local/bin/tn-ipc-test" spec features/applications/knowledge_gardens.feature features/services/record_directory.feature features/network/key_recognition.feature features/network/collection_exit.feature features/applications/merkle_audience.feature features/services/merkle_trackers.feature
```

Publish signed interoperability vectors and exercise an [outside SDK consumer](../tests/architecture/consumer/). Run unattended measurement scripts with the launcher's `experiment` command, then `architecture` and `workspace`. Keep raw inputs and results under [experiments](../experiments/). Update the [current guides](../docs/README.md), scenarios and decisions together under the [pre-release rule](../docs/decisions/0006-pre-release-compatibility.md). Retire this plan when the guides and runnable examples stand alone.
