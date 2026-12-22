# Publish mixed media and retire Kerux

**Completed · 22 December 2026** · [Publishing](../docs/trust-network-publishing.md) · [Communities](../docs/trust-network-communities.md) · [Desktop](../docs/trust-network-desktop.md)

Nightingale posts a change of venue, writes a long account of Friday's concert and publishes three recordings. Jo follows her once. He sees all three entries in the same feed. He can recommend the essay, save the second recording and assemble a listening order of his own. Neither of them has to choose a platform according to the length of the text or the kind of attachment.

**Outcome.** Ship one path through Files, Publisher and Reader for creating, sharing, opening and following works. Retire Kerux as a separate application, installation and service vocabulary. Preserve the useful delivery, accounting and recovery behavior under the services and capabilities that own it.

## How to work through this plan

Read [AGENTS.md](../AGENTS.md), [CONTRIBUTING.md](../CONTRIBUTING.md) and the decisions linked below. Resume at the first unchecked task. Keep each change runnable. Replace a dependency and its consumers together. Record the checks, observed behavior and remaining gaps [below](#implementation-record) after each stage. Add runnable scenarios under [features](../features/applications/) and update the relevant [guides and decisions](../docs/README.md) as behavior ships. Keep plans separate from current instructions.

Start with the [portable interface](../docs/architecture/host-interface.md) and [guest kit](../applications/guest-kit/). Use the existing [intents](../docs/decisions/0057-desktop-intents.md) for replaceable workflows. Change the versioned contract only where an operation cannot be expressed. Update bindings, inspected packages, admission records, independent hosts and success and refusal cases together. Preserve [sandbox boundaries](../docs/decisions/0060-application-sandbox.md) and [private state](../docs/decisions/0034-sandbox-storage.md).

## Decisions for the implementation

| User action | Default experience | Who decides |
| --- | --- | --- |
| Write or import | Type in Publisher, choose files, or invoke a specialist editor. Offer Publish from Files and editors. | The editor owns its draft. The host confirms imports and writes. The IDS accepts a particular resource revision. |
| Publish or curate | Combine text, photographs, recordings and arbitrary attachments in one entry. Arrange entries as a single, set, ordered list or feed. | The publisher signs the selection. Original authors and independent reviews remain attributable. A curator can cite a work without possessing it. |
| Choose an audience | Show who can see the listing and who can open each work. Support private, named, transferable, community and public access. | The owner controls disclosure. The relevant services enforce access. A link alone confers no new grant. A protected link can carry secrets. |
| Read or play | Reader displays authorized content in context. Offer Open with for other handlers. | The host binds each request to the live instance, persona and selected revision. It owns rendering, credentials, devices and spending decisions. |

Use normal shared code for controls, portable packages for replaceable workflows and typed host operations for services. Keep the one-step interaction when someone writes a sentence and presses Publish. Show any additional disclosure, charge or grant explicitly. A refused publication leaves the draft available. A completed resource save survives a later refusal.

Reuse the [publication document](../src/publications.rs) and [stable and exact references](../docs/decisions/0046-publications.md). A short post has its own address, just like an article. Preserve its entry ID through corrections. Give a separate announcement a new ID. A playlist orders works. The internal time index belongs to a specific cut. Keep follows, reading marks, notes, pins and viewing position in [private reading state](../src/publications/reader.rs), independent of the application and delivery receipts.

## Build sequence

### 1. Share a private program through Files

- [x] Capture the existing [two-installation story](../experiments/local-applications/combined.py), [file delivery](../experiments/local-applications/files_trial.py) and indexed and paid screening results. Map the current Kerux commands, adapters, signed formats, tests and build dependencies to replacements or explicit removals before deleting them.
- [x] Use one [encrypted Files share](../applications/tn-app/src/desktop/files/shares.rs) as the first private playlist. Preserve member order, title and author evidence. Expose the existing limits of 16 items, eight named readers and a 32 KiB envelope before submission. Offer a reviewed snapshot of named recipients. Keep transferable links distinct.
- [x] Unify [Files Play](../applications/tn-app/src/desktop/files/actions.rs) and the recording catalog's presentation request. Check known type, byte limits and helper availability before delivery. Verify actual media in the restricted decoder. Obtain duration without asking the viewer to type it. Keep offline playback independent of purchasing.
- [x] Carry the selected revision through the host and prompt for a fresh read even on a cache hit. Save progress against the exact work, independently of the row number. Verify that replacing a viewer transfers no grants.

**Exit test.** Nightingale orders three recordings and gives Jo one protected link. A separate installation opens the list, plays the second item and saves it. An outsider with the same named link cannot read the titles. A refused read or a known unsupported playback type causes zero payload delivery. Reordering uploads no media. The following link sees the change, an exact link cannot silently substitute it and Jo resumes the same cut. Withdrawal blocks a new opening while a saved authorized copy still plays. Run without Kerux programs, passes or operator data in either participant installation.

### 2. Compose, publish and read a mixed feed

- [x] Extend [Publisher](../applications/tn-app/src/desktop/publications/editor.rs) to compose text inline, invoke a chosen editor and attach several named references to one entry. Support a long Markdown article, a photograph, a video and an unknown binary type. Preserve original bytes. Default to exact cuts and make following changes explicit.
- [x] Give [Reader](../applications/guest-kit/desktop/src/reader.rs) selectable references from the verified edition. Connect a selection to the authorized resource or share through verified revision and author evidence. A private library address or matching filename cannot establish access. Keep protected links and keys out of public records.
- [x] Render authorized text in place and support safe Markdown, JPEG and PNG display, the existing WebM profile and verified download for unrecognized types. Keep native media parsing isolated. Disable active content and external fetches during rendering. Review a flattened image rendition separately from its original and metadata.
- [x] Promote the [public stream exercise](../tests/acceptance/publications.rs) into the host for large selections. Use [verified Merkle releases](../docs/decisions/0043-merkle-editions.md) above eight references or the inline byte limit.
- [x] Extend that path to individual works with separate public release material. Preserve private originals.
- [x] Journal edition submission, selection retention and public decisions separately. Check an interrupted release or suspension against a fresh observation.
- [x] Journal accepted work and grants independently of the edition. Reconcile lost replies before retrying. Show which steps succeeded, what remains private and what has already become public. Keep [signing and reading permissions](../docs/decisions/0063-publication-access.md) independent.

**Exit test.** Publish “The north door is locked. Use the garden entrance.” and correct it without a duplicate alert. Add a long article with a photograph, video and downloadable attachment in one entry. Follow once from another installation. Open the public works using their links and a recognized network. Listing the feed alone fetches no targets. Verify displayed text, decoded pictures and video, and downloaded bytes. Replace the reader and recover reading state. Publish a playlist with more than eight references, reorder it without uploading media, and distinguish suspension of the list from withdrawal of a work. Kill the host between accepting and announcing a work. Recover without duplicate entries or grants.

### 3. Delegate access to a community

- [x] Distinguish “these people today” from “eligible members when they open it”. Show the recognized authority, qualifying membership or role, expiry, freshness and whether new members get back issues. Check authority to publish as the club separately.
- [x] Reuse [item grants](../docs/decisions/0025-item-readers.md) and evaluate the [key desk](../services/keydesk/src/lib.rs) for issuing protected material. Its current grant binds a member and root. Add the missing current-membership decision at the responsible service. Keep the club roster out of public selections and supplier requests. Preserve separate approval for [key disclosure](../docs/decisions/0018-private-readers.md).
- [x] Fail closed on missing or stale evidence for new access. Handle expiry, withdrawal and provider changes. Protect future releases with fresh keys. Explain what a person can still read with previously obtained keys and bytes.

**Exit test.** Publish a public program with members-only recordings and a private program with hidden titles. Admit a new member, apply the selected back-issue rule, remove a member and interrupt the membership service. Check fresh access, offline copies and future releases independently. A member without editorial authority cannot publish as the club. A fixed recipient list stays fixed.

### 4. Extract the remaining media and service capabilities

| Kerux responsibility | Destination | Evidence to preserve |
| --- | --- | --- |
| Catalog, watchlist and saved position | Publications and participant reading state | Exact cut, private notes, following and reader replacement |
| [Segment map](../capabilities/webm/src/indexed.rs), WebM validation and [output recovery](../capabilities/webm/src/progress.rs) | Shared media support and restricted host presentation | Seek without opening blocks, reject damaged indexes, resume without duplicate output |
| Membership and key release | Community authority and key service | Expiry, revocation, credential rotation and recovery after issuer exit |
| Supplier choice, spending and settlement | Archive, delivery and payment clients | Separate disclosure and spending approvals, ceilings, reconciliation and receipt replay |
| Comparative trials and operator fixtures | Relevant service tests and experiments | Independent providers, interruptions, cache replay and operator exit |

- [x] Move reusable behavior out of the product. Keep the default publication path usable without a membership purchase or paid provider. Retain independent offline and metered source policies. Preserve [paid approvals](../docs/decisions/0062-screening-approval.md) on seeks and supplier changes.
- [x] Port [indexed media](../features/applications/indexed_media.feature), [paid recovery](../features/applications/paid_media.feature) and [independent operators](../features/services/media_operators.feature) to their new owners. Keep service decisions out of the SDK and application runtime. Record amendments to [WebM editions](../docs/decisions/0029-kerux-webm.md) and other superseded decisions.

**Exit test.** Seek and resume under changing supply with the publisher offline. Verify the exact output, receipts and balances after an interrupted payment. A cached replay adds no orders. A failed admission, expired authorization or unavailable device initiates no new paid delivery. Repeat the free stories with the paid components absent.

### 5. Retire Kerux and verify a clean installation

- [x] Retire the application package, CLI, special guest requests, dedicated helper builds and operator-only launch paths. Update the [installer](../applications/tn-app/linux/install.py), [sandbox builder](../tests/sandbox/build_apps.py), launcher inventories, manifests, lockfiles, fixtures, guides, site and examples with their callers. Keep reviewed releases and regular test inputs independent of experimental drivers.
- [x] Review [profile names](../crates/trust-protocol/src/profiles.rs), signed records, journals and [stored block encoding](../crates/trust-cas/src/block.rs) individually. Apply [pre-release compatibility](../docs/decisions/0006-pre-release-compatibility.md) across producers, consumers and vectors together. Keep original names in historical evidence where needed.
- [x] Audit tracked references and the workspace dependency graph. Confirm that normal builds, installation, help and supported workflows require no Kerux executable, package, operator setup or special media service. Verify affected links and current instructions from an extracted source archive.

**Exit test.** Install text-only and playback configurations from clean sources. Repeat the private program, public mixed feed, membership changes and independent service tests. Verify that the text-only installation can publish a recording and decline playback before delivery. Report exactly which services and devices were exercised.

## Verification and handoff

Use [check selection](../CONTRIBUTING.md#choose-checks) and the installed [IPC launcher](../tests/sandbox/README.md). Begin with focused tests. The starting checkout supports these commands. Update selectors as coverage moves.

```sh
python3 -B tests/sandbox/build_spec.py --apps
/home/dragon/.local/bin/tn-ipc-test apps text-playlist playlist story files
/home/dragon/.local/bin/tn-ipc-test apps images publications mixed community compat
/home/dragon/.local/bin/tn-ipc-test spec features/applications/publications.feature features/network/public_placement.feature features/services/public_mirrors.feature
/home/dragon/.local/bin/tn-ipc-test apps media offline live
/home/dragon/.local/bin/tn-ipc-test spec features/applications/indexed_media.feature
/home/dragon/.local/bin/tn-ipc-test spec features/applications/paid_media.feature
/home/dragon/.local/bin/tn-ipc-test spec features/services/media_operators.feature
```

Finish with the affected installed and integration checks, system acceptance, architecture and independent SDK checks, workspace tests and documentation checks. For protocol changes run the relevant [network lab](../tests/netlab/README.md) workload. Distinguish simulated membership, real local services, virtual devices and physical hardware in the results. Preserve regression coverage and historical evidence when retiring the plan.

## Implementation record

### Stage 1 baseline · 21 December 2026

At `ba9cc8c`, acceptance build `e826f0d8afe23000` passed 13 scenarios and 43 steps across indexed media, paid media and independent operators. Application build `a9fee1f2365e75a3` passed `apps story files offline live` with separate local installations and virtual devices. The invitation disclosed three references and granted zero reads. Jo retained 174,527 bytes after separate approval. Suspension and withdrawal were independent. First, repeat and independent plays delivered 1,048,576, zero and 1,048,576 bytes. A cold seek recovered 1,003,313 bytes without the first data block. The interrupted Archive reconciled 906,095 bytes. Four household orders delivered 1,048,576 bytes for 1,024 credits after a 100-credit membership. Replay added zero orders.

#### Removal inventory

| Starting point | Destination and regression coverage |
| --- | --- |
| `publish`, `index`, `replicate`, `capacity`, `list`, `unlist`, `serve-catalog`, `browse`, `open` | Files, Archive retention, Publisher and Reader. Replace the catalog and directory profiles with verified publication lookup. Prove ordered, pinned and following links. |
| `watchlist` save, open, list, removal and sharing | Private reading state and explicit publication sharing. Preserve credential, collection move and reader replacement cases. Replace the watchlist schema and vectors in [identity interop](../interop/identity_resources.py) together. |
| `play`, `play-indexed`, `screen`, `tn-source`, `tn-screen` and Screenings | Host presentation, cache-only reads and authorized delivery adapters. Migrate both signed WebM edition formats and segment validation. Retain cold seek, malformed inputs, cancellation and offline checks. |
| `offer`, `buy`, `member-share`, `revoke-delegation`, `admit`, `withdraw`, `quote` | Service-level membership, key and order cases. Replace the membership profile with its consumers, preserving revocation and outage tests. |
| `screen-status`, `status`, `bill`, `file-dispatches`, `reconcile`, `reconcile-screen` | Delivery and settlement operations. Keep exact retry, uncertain outcomes and receipt limits in paid tests. |
| `serve-ids`, `operator` and household lab | Keep assignment, credential rotation, federation, independent service exit and ledger rebuild tests with service fixtures. Remove demo provisioning from the participant installation. |
| Workspace and tests manifests, [acceptance builder](../tests/sandbox/build_spec.py), launcher inventories, network and storage experiments | Update tests, architecture consumer, release packaging and clean builds with the replacements. Recheck the Python [Merkle vector](../interop/merkle.py) when changing the CAS encoding. Audit names in the CLI, lab, site and linked guides. |

The baseline used test balances and local IPC. It did not exercise physical devices. No paths have been removed yet.

### Stage 1 delivered · 21 December 2026

Application build `30523bf569b65d93` passed `apps text-playlist playlist story files media`. The [three-installation test](../tests/application-runtime/playlist.py) used only desktop packages and ordinary participant programs. Jo stopped the second recording at one second. After Nightingale reordered the list without rewriting the retained blocks, Wave asked again and resumed the same recording at one second. An outsider saw no titles. An exact link refused the changed list. Withdrawal blocked a fresh opening and left the saved recording playable. Refused reads and unsupported playback caused no payload delivery. Both restricted decoders matched the reference frames and sound using virtual devices.

Acceptance build `0db131a34f300a16` passed the three [personal Files scenarios](../features/applications/personal_files.feature), including separation by credential, persona and revision. The [position decision](../docs/decisions/0066-playback-position.md) describes local state. The runtime and app passed 21 focused Rust tests and package-only Clippy. Dependency Clippy reported the existing large enum variant in `TrackerRequest`. The launcher tools passed 23 tests. The participant installations required no Kerux. The test generator still uses its WebM fixture code.

### Stage 2 in progress · 21 December 2026

[Publisher and Reader](../applications/tn-app/src/desktop/publications/streams.rs) now handle public Merkle selections with an explicitly selected zero-price Archive. [Recovery](../docs/decisions/0067-publication-release-recovery.md) keeps the submission, retention agreement and public decision separate. The IDS may arrange its own backing storage. The publisher retains a distinct encrypted tree, then chooses whether to publish its key. Without a supplier the ordinary direct stream path remains available on a direct-serving IDS.

Application build `41234823c67a4432` passed `apps publications playlist`. The [publication exercise](../experiments/local-applications/publications.py) used two personas on a local node and virtual consoles. It stopped after service acceptance at submission, release and suspension. The same profile recovered each outcome. Declining public release left the stored tree unreadable through the public link. The reader bought only the selection blocks. A replacement reader refreshed the same follow. Reordering nine entries preserved the target, changed the first row and invalidated the old exact link. A repeat refresh placed zero orders. Suspending the selection left its target public.

Acceptance build `bc00f657258b4720` passed seven scenarios and 15 steps across private files, publications, placement and mirrors. Ten focused SDK tests passed, including changed roots, missing predecessors and altered document bytes. The two-installation invitation passed on application build `446c3efaaeab763a` before renaming the runtime's child process I/O module to distinguish it from service transport.

The IPC architecture suite passed for all 54 packages, the independent SDK client and agent policy. Formatting, package-level Clippy and 478 relative links in the affected documents passed. The architecture suite still builds Kerux as expected at this point.

The nine rows in the public exercise refer to one previously released inline edition. The independent work and protected share cases follow below.

### Stage 2 delivered · 21 December 2026

[Publisher and Reader](../docs/applications/tn-app.md#publish-a-post-and-a-recording-together) use the [0.8.0 guest interface](../docs/architecture/host-interface.md). [Individual works](../docs/decisions/0068-individual-works.md) live in `tn-works`. The IDS fixes a collection's allowed schemas when it is defined. A separate collection keeps existing feeds and their permissions intact. A named Files share can appear in a public list by its ordinary address. The owner-only ticket travels separately.

Application build `3ef47b9c84e9071c` passed [apps mixed](../tests/application-runtime/mixed.py) with two vaults, one local node, restricted guests, a zero-price Archive and virtual SDL devices. Jo followed once. A lost submission reply recovered the accepted post. Its correction produced no duplicate alert. Nightingale published a 37,881-byte Markdown article, JPEG, WebM, arbitrary bytes and PNG without installed playback helpers. She also attached a note from a separate editor and approved a flattened PNG after refusing the first preview. Jo downloaded all five original files byte for byte. The flattened PNG dropped the test metadata and preserved the pixels. Decoded RGB matched FFmpeg exactly for PNG and within two channel values for JPEG. Truncated inputs failed. Missing presentation support stopped the selected video before delivery. Gazette replayed the saved recording offline with no new orders.

Withdrawing one file left the list public. Another public edition cited a named recording. After interruption following the grant, Files recovered the same revision and released a link separately. The reader without the ticket saw no private title. Jo supplied it, refused delivery, then opened and played the recording. Withdrawal blocked reopening it with the same ticket. Files journals the grant. Reader checks it again before fetching even a cached member. The same build passed `apps playlist files story`, including changes of player and the independent invitation workflow.

Build `7f4db7b88bb7eec9` passed the guest contracts, independent host compatibility, installed checks and local service integration. The [CLI scenario](../features/applications/publications.feature) also checks that correcting a work leaves the prior citation unchanged. Acceptance build `dae10986c87ef5cc` passed eight scenarios and 18 steps across publications, private files, public placement and mirrors. The focused Rust suites passed 33 tests and the sandbox tooling passed 23. The final stage 2 architecture check passed across 54 packages, including the independent SDK consumer and agent checks. Markdown is passive source with line breaks. The tests used virtual devices. The test media generator and older screening paths still depend on Kerux.

### Stage 3 starting point · 21 December 2026

The [current key desk](../services/keydesk/src/lib.rs) checks an individual, publisher-issued membership against a root, expiry and withdrawal. The [swarm pass](../capabilities/swarm/src/membership.rs) also carries purchase and settlement evidence. Neither consults a changing roster at read time. The [named Files path](../applications/tn-app/src/desktop/files/named.rs) uses a fixed item grant and a separate ticket. Leave those semantics intact. Establish the responsible membership authority, admission history and fresh role decision before offering a changing audience. Keep permission to publish as the club independent of eligibility to read.

### Stage 3 delivered · 21 December 2026

The [community desk](../docs/decisions/0069-community-access.md) orders chair-approved seats and editor-approved releases. Each publisher signs their own program. The chair can grant either role independently. The desk alone receives the item grant, then an explicitly released key. Fixed recipients remain independent. [Operator and participant instructions](../docs/applications/communities.md) explain the disclosure, admission cutoff and limits of withdrawal.

Application build `5576bade1deba940` passed [apps community](../tests/application-runtime/community.py) with four independent vaults, a separate persistent desk, a local network, IDS and Archive, and virtual playback. A public listing disclosed no protected titles or roster. Lee joined late and opened only the back issue that allowed it. Jo's named invitation survived removal. A new revision replaced the film with a private article. The desk rejected the former editor's release. Reinstating the editor let Lee open the following link. Neither the obsolete exact link nor Jo's readmission unlocked it. A restart and repeat release preserved the cutoff. An outage blocked new requests while Jo replayed his saved recording. Refusing IDS access and then withdrawing the program each stopped a fresh opening. The same build passed `apps mixed playlist files story`. Files now keeps the just-saved share selected for key release.

Acceptance build `011eadc938c5176c` passed the three [publication scenarios](../features/applications/publications.feature) and nine steps. Six authorization tests and two key desk tests passed, including expiry, credential replacement and uninterrupted renewal. The architecture suite passed across 54 packages, the independent SDK and agent checks. Package Clippy passed with the pre-existing `TrackerRequest` size warning allowed in trust-protocol. The network lab passed `probe mixed` and `note veth` for the underlying item workflow. Community traffic used local IPC. The desk pins provider and assignment and checks them on each request. The desktop exercise cut the desk's route to the provider. It did not transfer the entire collection.

### Stage 4 extraction · 21 December 2026

[Shared WebM](../capabilities/webm) owns the signed archive and indexed editions, bounded playlist and framing checks, staged publication, range reads and output recovery. Its indexed source takes ciphertext requests. It has no service, supplier or payment dependency. [Media delivery](../capabilities/media-delivery) handles metered orders, membership, stock-only sources and reconciliation. The [decision](../docs/decisions/0070-webm-delivery.md) records the replacement schemas, removal of special catalog and directory profiles, and the retained CAS associated data. Changing the latter would invalidate unrelated encrypted files. Independent Python and Rust encoders agreed on the updated signed edition. Eight resource vectors, eight Archive tests, six authorization cases, custody, partition and interrupted output recovery passed.

The [indexed cases](../tests/acceptance/media/indexed.rs) exercise the library without a CLI. The [paid cases](../tests/acceptance/media/purchase.rs) now prepare the index, validate household terms, purchase access and verify statements directly. Acceptance build `6e782f35f4333b30` passed 32 scenarios and 105 steps across indexed, paid, operator, Archive and publication features. All three mixed-link lab trials ended with four replacement segments and matching output. The A cut also passed after the profile change. These were virtual TAP, veth and TUN links.

Interface 0.9.0 removes the guest screening request. A metered presentation opens the host's own menu. Approval for a purchase remains distinct from authority to present. All 19 desktop components reproduced with zero imports. Build `50bd76a6dde3a789` passed contracts, live services, offline replay, installations, independent host compatibility and helper failures. The interrupted Archive reconciled 906,098 bytes. Households delivered 1,048,576 bytes in four orders at 1,024 credits. Replay added zero. The installer now omits both trial source adapters. All 24 launcher tool tests passed. The remaining application shell still supplies operator processes and fixtures for service tests.

### Stage 4 delivered · 22 December 2026

Acceptance build `c602a4ffcead00a4` passed 38 scenarios and 128 steps across indexed, paid, independent operator, resource access, Archive and publication tests. The complete system tier passed 279 scenarios and 1,004 steps. After moving the fixture generator to [tests/media](../tests/media), the mixed TAP, veth and TUN probe and `screen-exit mixed` passed with four replacement segments and identical output. The independent [exit verifier](../experiments/media/verify-exit.py) checked 91 dispatches after loss of the publisher, catalog and one household. Jo paid 19,456 delivery credits and earned 1,280. The second reconciliation reported zero repeated bytes and zero unpaid dispatches.

### Stage 5 retirement · 22 December 2026

The workspace has 55 packages. The [test package](../tests/fixtures) provides an opt-in process fixture for interruption and operator cases. The installer takes its reviewed desktop packages directly from the [guest kit](../applications/guest-kit/fixtures). All 19 reproduced. The [launcher](../tests/sandbox/README.md) verifies a separate stock text-only host alongside the playback test host. Neither normal installation needs a catalog operator, playback pass or trial source adapter.

Application build `74f7b23129128f45` passed the [text-only program](../tests/application-runtime/playlist.py), private playlist, mixed feed, changing community, installed, integration, Files, approval, helper failure and compatibility checks. The text-only publisher shared three recordings and a refusal delivered zero bytes. The installed participants used separate homes on local IPC with a local IDS, Archive, key desk and agents. Playback used SDL virtual devices. The architecture suite checked the independent SDK, signing permissions and service boundaries. No physical display, sound device or live payment network was used.

### Stage 5 verified · 22 December 2026

The [download](../site/sources/trust-network.tar.gz) was built from implementation commit `96d8cb2`. Its archive comment and revision file matched. All 16 citations matched their archive members byte for byte. All 3,821 local Markdown references within that snapshot and 191 site links and assets resolved. The paper still names the original experiment and points to its relocated data.

An empty extraction passed the dependency check and locked offline workspace build. Help for the four normal entry points omitted the retired commands. With the experiments tree moved outside the checkout, the participant installer built text and virtual playback installations in new directories. Both contained the CLI, agent, node, desktop, worker and reviewed packages. Playback added only the decoder and presenter. The installed checks covered forms, photo edits, player restart, malformed packages, missing and substituted helpers, device recovery and presenter loss.

With the experiments restored, the independent SDK walkthrough opened Friday's entry and refused access after withdrawal. The Archive walkthrough returned the exact third second and identical reconciled bills. The indexed walkthrough fetched six blocks for the cold seek, resumed after seven segments and replayed all 20 segments from cache with zero fetches. These walkthroughs used the debug service fixture, a local subprocess transport and FFmpeg.

The independent workspace run passed 61 features, 279 scenarios and 1,004 steps, plus 138 other tests. Cargo ignored one disk and timing experiment. After moving the reviewed guests, system build `5f38531bc92d1dfb` repeated all 279 scenarios and 1,004 steps. The application suite also passed the service story, live and offline trials and media checks, including 100 and 1,000 frames compared with FFmpeg. Formatting, scoped Clippy, the architecture and SDK checks and 24 build and launcher tests passed.

The remaining product name in executable code is the authenticated [block encoding](../docs/protocols/merkle-archives.md#check-a-path) and its independent vector. Historical plans, decisions, trial reports and timings retain their original attribution. Use fresh lab homes for the updated pre-release records.
