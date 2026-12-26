# Separate the runtime and publish Trust Network applications

Two-phase plan · 23 December 2026 · [Application release decision](../docs/decisions/0086-application-releases.md)

| Phase | Outcome | Proof |
| --- | --- | --- |
| [1. Reorganize the repository](#phase-1-reorganize-the-repository) | Native programs, the guest kit and reference applications build independently. | Install an empty host, add a reviewed Home and editor, then remove them without rebuilding the host. |
| [2. Design application delivery and updates](#phase-2-design-application-delivery-and-updates) | A participant can open a release, try it, keep it and decide how it changes. | Two people receive the same editor by different routes and make independent update decisions. |

Both phases reached their exit checks on 23 December 2026. The [workspace decision](../docs/decisions/0087-application-builds.md) stands independently of the [release decision](../docs/decisions/0086-application-releases.md). The [design review](application-release-review.md) follows Jo and Lee through both screens. Use the [participant guide](../docs/applications/application-releases.md), [publisher guide](../docs/applications/publish-application.md) or [local development walkthrough](../docs/applications/portable-guest.md#install-a-local-development-build) for current commands. The phase descriptions below preserve the original design questions and measurements.

## Phase 1. Reorganize the repository

The [native programs](../runtime/) build against the shared host interface. The [guest kit](../guest-kit/) builds an example by itself. At the Phase 1 exit, the [reference workspace](../applications/) had 18 independent application targets. Test support owns the [fixture signing key](../tests/fixtures/applications/sign.py) and [sample publications](../tests/fixtures/application_bundles.rs). Calculator lives under [services](../services/calculator/) and the native file transfer library lives under [tools](../tools/trust-share/).

Phase 1 kept the executable names, operator approval commands, signing domain, WIT and worker policy unchanged. Splitting the Cargo targets changed the component bytes. Use a fresh [reviewed starter installation](../runtime/tn-app/linux/) when testing this checkout. Keep the old installation if you need its drafts. Approvals and permission rules for an old release do not carry over to the rebuilt package.

### Phase 1 exit checks

- The [separate builds](../tests/architecture/README.md#build-each-side-in-isolation) exercise a native installation with no starter inventory or application sources, a standalone kit and a guest build with no native sources. The Wasm build reproduced 19 components and 22 signed packages, including the previous Crop version and alternate permission declarations. The declarations retained their fields apart from component length and digest.
- The [empty installation check](../tests/application-runtime/releases.py) admitted Sidebar and Letter, reopened a private draft after restart and restored recovery after removing both packages. Host and worker digests stayed unchanged. A fresh starter installation used the same binaries and added exactly the 18 reviewed releases.
- The [architecture checks](../tests/architecture/) and full workspace tests passed. The [offline system suite](../tests/sandbox/README.md) passed 310 scenarios across 63 features. The [independent host](../tests/architecture/compat/) passed all 14 tests, and two exports produced identical archives.
- The [network lab](../tests/netlab/README.md#check-the-desktop-lab) verified mixed TAP, veth and TUN links, then used the desktop workload over veth for three publications and six reads.
- The [packaging script](../site/package.py) built the download from a disposable committed checkout. The archive contains the native programs, kit, application workspaces and test support.

Repeat the [IPC checks](../tests/sandbox/README.md) after `python3 -B tests/sandbox/build_spec.py --apps`. Use `architecture`, `apps releases distribution compat replacement frozen`, `apps installed integration isolation helpers story`, `spec --system` and `workspace`. When launcher inputs change, rebuild and reinstall the affected [IPC](../tests/sandbox/README.md#install-a-trusted-copy) and [network](../tests/netlab/README.md#install) launchers first.

## Phase 2. Design application delivery and updates

[Jump to the implementation and results](#phase-2-implementation-and-exit-checks).

Start with one editor and two recipients. Mira emails Jo an exact link to Notes. Lee finds it in a photographer's catalog. Jo installs before leaving home and wants to work offline. Lee wants to see what the photographer reviewed and hear about new releases directly from Notes.

### Who supplies the resources?

Enroll Notes as an ordinary identity. Its network and GUID identify the application. Use the [IRS](../docs/decisions/0005-collection-resolution.md) for signing credentials and collection assignments. Give Notes a canonical application descriptor in IDS that points to its own [release feed](../docs/decisions/0046-publications.md). Define how to locate the descriptor without requiring a service endpoint or taking over the optional home publication.

Leave funding to the parties. Exercise a move from donated storage to dedicated capacity under the application's own agreement. Other arrangements, including delegated resources, can use the same addresses. Verify that a change of provider or sponsor leaves the application identity, installed digest, subscriptions and participant permissions intact. Supplying capacity alone must confer no signing or publishing rights.

### What does the link promise?

| Starting point | What opens | What can change |
| --- | --- | --- |
| Publication entry | The curator's description and a separately verifiable target | The curator can edit the listing. This grants no authority over installed software. |
| Stable IDS address | The current signed record under a chosen network, publisher, item and schema | Offer **Install this release** and **Subscribe to feed** independently. A later revision leaves the installed pin intact. |
| Exact IDS address | One signed record revision and digest | The lookup can fail if the provider drops that revision. Keep the bundle and evidence for offline use. |
| Content address | Immutable bytes verified against the address | Resolve the signed release and its recognition evidence before first use. An update source requires a separate choice. |

Reuse [IDS addresses](../crates/trust-protocol/src/resources/address.rs), [publication entries and reviews](../src/publications.rs) and [public proofs](../docs/protocols/publications.md). Work out how to replace the trial catalog with [ordinary publication references](../runtime/tn-app/src/garden.rs). Give publishers **Copy this release** and **Copy latest link** where available. Verify immutable delivery before advancing a stable item. Recover interrupted submission, public release and listing separately.

For the first milestone, verify new releases online before first execution or installation. Defer standalone bundle export and participant sideloading. Later, a USB copy could supply blocks that the host verifies during online admission. Keep operator installation of reviewed packages working throughout.

### What does the participant see?

Show the verified signer, version, size, compatibility, requested access and current installation beside bounded, passive Markdown. Distinguish author, IDS publisher and curator. Resolve a selected target separately. Allow direct opening in the host before Reader or Home is installed. If a stable name changes while the participant is reading, retain the reviewed candidate and offer the new version separately.

| Action | What survives |
| --- | --- |
| **Inspect** | No application execution or installation. A network lookup can disclose interest. |
| **Run once** | Use temporary state even for an installed app. Archive can evict the blocks after use. An explicitly approved service write survives exit. |
| **Install** | Keep a complete offline copy, evidence and reader material. All personas in the local participant profile can launch that release. Each keeps separate drafts and permissions. |
| **Offload** | Release local pins and stop automatic installation. Keep the exact release selection and private data. Warn that a later restore depends on availability. |
| **Delete** | Confirm the scope before deleting private data across personas. Remove the installation, grants and defaults. Preserve service documents, independent subscriptions and recovery evidence for dispatched work. |

### How does storage work?

Reuse the [Archive client](../crates/trust-archive-client/) and [local pins](../crates/trust-local-storage/src/cache.rs). Keep the release selection in the host. Give the profile a host-controlled pin independent of guest private storage. The current saved metadata requires an exact IDS revision. For content links, specify how to obtain that evidence or extend the general pin format. Exercise cache pressure, shared blocks, interrupted installation and insufficient space. A failed install must leave the previous pin intact.

Use [sandbox storage](../docs/decisions/0034-sandbox-storage.md) per application identity, profile, persona and network. Open Notes under two personas and verify that neither sees the other's private drafts or handles. Offload and restore the same release, then delete it. Verify that service documents and another profile's installation survive. Decide how a participant recovers drafts if an offloaded release disappears.

### Applications on the desktop

Build [Applications](../docs/decisions/0086-application-releases.md#applications-on-the-desktop) as a reference Wasm app. Use the existing [sidebar entry](../runtime/tn-app/src/desktop/sidebar.rs) and preserve quick launch and sidebar organization. Keep a minimal trusted chooser available without the app. Move [native program preferences](../docs/applications/tn.md#remember-services-and-programs) and [agent bindings](../docs/applications/signing-agent.md) to `tn program` before assigning `tn app` to bundle management.

Give the desktop and CLI equivalent information and actions for the same authorized context.

| View | What the participant can see and do |
| --- | --- |
| Installed | Launch an app, open a release link or inspect the installed version, identity, digest and offline availability. |
| Updates | Compare installed and announced releases, recommendations, key history and permission changes. Manage subscriptions and check timing independently of installation. |
| Permissions | Compare declared requests with effective grants and blocks for the selected persona. Open the trusted permission controls. |
| Storage | Review download size, local retention and private data usage. Offload, restore or delete with a clear account of what survives. |

Compare the CLI and desktop reports for Notes under the same persona. Deny inventory access, switch personas and change the selected release during review. Verify that no stale request can install different bytes. Offload Applications itself and restore it through host recovery with no Home installed.

### What does an update authorize?

Every installation pins an exact signed bundle. Keep three choices independent.

- **Sources.** Subscribe to any number of application or curator feeds, with or without an installation. Merge duplicate announcements by application identity and digest while preserving each recommendation. Allow direct release links without a subscription.
- **Timing.** Use the same check on demand and optionally at startup. Show who will receive the lookup. Keep the host usable during outages.
- **Activation.** Default to explicit installation. A separate participant rule may allow automatic activation of compatible successors. A newer IDS revision can name older code. Check feed history separately from the application's release sequence. Stop automatic updates on conflict, missing continuity evidence, suspension, incompatible state or broader access.

Walk through [rotation and recovery](../features/network/key_recognition.feature). Specify how the host verifies application key lineage and retains evidence for offline launch. Change the current [release-bound rules](../docs/decisions/0079-participant-rules.md) so remembered permissions persist within their original scope across verified successors. Preserve blocks. Highlight added, changed and removed permissions. Test a refused request for broader access and a conflicting key history.

Decide how to handle an incompatible draft format, handler defaults and rollback. Stage verified bytes before an atomic switch between sessions. Keep the previous working release and its drafts. Leave pending work paused for review.

**Design review.** Draw the inspection screen and the update comparison for Jo and Lee. For each action, list the network requests, whose signature is checked, what is saved locally and what happens if the user declines. Use those examples to settle the open choices in [ADR 0086](../docs/decisions/0086-application-releases.md) and write the acceptance scenarios.

### Implement and verify the agreed design

- Specify the signed declaration, package bytes, optional bounded compression and release record in `docs/protocols/application-releases.md`. Keep the [host specification](../docs/architecture/host-interface.md) focused on behavior. Replace trial identifiers across producers, both hosts, bindings, translation fixtures and inventories together under [ADR 0006](../docs/decisions/0006-pre-release-compatibility.md). Add independent verification vectors. Test that record and listing permissions in the [agent](../runtime/tn-agent/src/policy.rs) cannot sign code.
- Extend [admission](../crates/trust-app-runtime/src/admission.rs) and [release management](../runtime/tn-app/src/desktop/releases.rs) for single-use launch approval, participant installations and independent worker validation. Extend [signed operations](../crates/trust-app-runtime/src/admission/declaration.rs) using the [permission inventory](../docs/protocols/permission-inventory.md). Test substitution, replay, two signers with identical titles, denied disclosure, persona changes, interrupted updates and disk exhaustion. Preserve the [third-party admission criteria](local-applications.md#safety-criteria-before-running-third-party-bundles).
- Extend [Merkle releases](../features/applications/merkle_releases.feature), [knowledge gardens](../features/applications/knowledge_gardens.feature), [publications](../features/applications/publications.feature) and [resource actions](../features/applications/resource_actions.feature). Run focused tests, independent vectors and the Phase 1 regression suites. Update participant and publisher guides alongside working commands. Record accepted decisions and retain historical measurements.

**Phase 2 exit check.** Run both installations with [restricted workers](../tests/application-runtime/). Jo opens an exact link, runs Notes once and installs it. Evict unpinned blocks, disconnect the device and reopen a private draft after restart. Lee subscribes to Notes and the photographer. After Notes rotates its key, a startup check shows a correction. Verify Lee's pin stays put until Lee accepts. The existing permission to edit one letter survives. Both decline a later request for wider access. Change the catalog target, interrupt a switch and take the publisher offline. Verify the active release, drafts, grants and recovery choices independently on each machine.

### Phase 2 implementation and exit checks

The [release protocol](../docs/protocols/application-releases.md) defines the signed package and detached declaration, bounded decoding, public evidence and recognition history. The reference implementation uses online admission, reviewed inputs and zero-price delivery. The native publisher keeps an owner-only unencrypted signing wallet separate from the participant agent. The [feed checker](../runtime/tn-app/src/releases/feeds.rs) accepts inline publications. A streamed publication still needs a separately approved Archive order. Standalone import and unrestricted third-party execution remain outside this milestone.

- The [publisher exercise](../tests/application-runtime/publisher.py) enrolled Notes, assigned its collection, signed a bundle, published both links and the feed, resumed without the original file and retained the same delivery at a second Archive. The [publication scenarios](../features/applications/publications.feature) interrupted submission, release and listing independently.
- In [two empty installations](../tests/acceptance/publications/participants.rs), Jo ran the exact release once and reopened a different installed draft offline after eviction. Lee approved a catalog target, followed both sources, saw the correction at startup and accepted it after a key rotation. A new supplier preserved the selection and rules. Resources temporarily supplied the item picker for the original letter. Its third revision survived deletion. Both participants refused collection listing. A third profile automatically applied only the compatible correction.
- The same run refused a stale approval after offload and a token under another persona. A quota failure and interruption before selection left the previous release and draft intact. With the authorities disconnected, Jo and Lee recovered different drafts and Lee rolled back. The [retired Applications package](../docs/architecture/migration.md#system-manager) required permission to list releases, offloaded itself and returned through host recovery without Home.
- [Local storage tests](../crates/trust-local-storage/src/lib.rs) retained shared blocks for the second profile. On a [dedicated full filesystem](../tests/sandbox/README.md#exercise-a-full-filesystem), staging and selection replacement both failed with the original pin readable after restart.
- The independent builds reproduced 20 components and 23 signed packages for 19 targets with 18 starters. The [independent host](../tests/architecture/compat/) passed 15 tests, the [OpenSSL verifier](../tests/fixtures/applications/verify.py) checked the release vectors and two exports produced identical archives. The [network lab](../tests/netlab/README.md#check-the-desktop-lab) passed the mixed link probe and the veth desktop run with three publications and six reads.
- The [IPC suites](../tests/sandbox/README.md) passed architecture, workspace, application contracts and both Phase 1 application groups. The final system run passed 314 scenarios and 1,180 steps across 63 features. The [download](../site/package.py) built in a disposable committed checkout and included the release protocol, manager, guest kit, host and verification examples.
