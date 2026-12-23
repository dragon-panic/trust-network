# Separate the runtime and publish Trust Network applications

Two-phase plan · 23 December 2026 · [Application release proposal](../docs/decisions/0086-application-releases.md)

| Phase | Outcome | Proof |
| --- | --- | --- |
| [1. Reorganize the repository](#phase-1-reorganize-the-repository) | Native programs, the guest kit and reference applications build independently. | Install an empty host, add a reviewed Home and editor, then remove them without rebuilding the host. |
| [2. Design application delivery and updates](#phase-2-design-application-delivery-and-updates) | A participant can open a release, try it, keep it and decide how it changes. | Two people receive the same editor by different routes and make independent update decisions. |

Phase 1 was completed on 23 December 2026. The [workspace decision](../docs/decisions/0087-application-builds.md) stands independently of the [release proposal](../docs/decisions/0086-application-releases.md). Phase 2 remains open.

## Phase 1. Reorganize the repository

The [native programs](../runtime/) build against the shared host interface. The [guest kit](../guest-kit/) builds an example by itself. The [reference workspace](../applications/) has 18 independent application targets. Test support owns the [fixture signing key](../tests/fixtures/applications/sign.py) and [sample publications](../tests/fixtures/application_bundles.rs). Calculator lives under [services](../services/calculator/) and the native file transfer library lives under [tools](../tools/trust-share/).

The executable names, operator approval commands, signing domain, WIT and worker policy are unchanged. Splitting the Cargo targets changed the component bytes. Use a fresh [reviewed starter installation](../runtime/tn-app/linux/) when testing this checkout. Keep the old installation if you need its drafts. Approvals and permission rules for an old release do not carry over to the rebuilt package.

### Phase 1 exit checks

- The [separate builds](../tests/architecture/README.md#build-each-side-in-isolation) exercise a native installation with no starter inventory or application sources, a standalone kit and a guest build with no native sources. The Wasm build reproduced 19 components and 22 signed packages, including the previous Crop version and alternate permission declarations. The declarations retained their fields apart from component length and digest.
- The [empty installation check](../tests/application-runtime/releases.py) admitted Sidebar and Letter, reopened a private draft after restart and restored recovery after removing both packages. Host and worker digests stayed unchanged. A fresh starter installation used the same binaries and added exactly the 18 reviewed releases.
- The [architecture checks](../tests/architecture/) and full workspace tests passed. The [offline system suite](../tests/sandbox/README.md) passed 310 scenarios across 63 features. The [independent host](../tests/architecture/compat/) passed all 14 tests, and two exports produced identical archives.
- The [network lab](../tests/netlab/README.md#check-the-desktop-lab) verified mixed TAP, veth and TUN links, then used the desktop workload over veth for three publications and six reads.
- The [packaging script](../site/package.py) built the download from a disposable committed checkout. The archive contains the native programs, kit, application workspaces and test support.

Repeat the [IPC checks](../tests/sandbox/README.md) after `python3 -B tests/sandbox/build_spec.py --apps`. Use `architecture`, `apps releases distribution compat replacement frozen`, `apps installed integration isolation helpers story`, `spec --system` and `workspace`. When launcher inputs change, rebuild and reinstall the affected [IPC](../tests/sandbox/README.md#install-a-trusted-copy) and [network](../tests/netlab/README.md#install) launchers first.

## Phase 2. Design application delivery and updates

Start with one editor and two recipients. Mira sends Jo a copy on a USB stick. Lee finds it in a photographer's catalog. Jo wants to work offline. Lee wants to see what the photographer reviewed and follow Mira's corrections. Work through the following choices in the trusted host before fixing the wire format or CLI.

### What does the link promise?

| Starting point | What opens | What can change |
| --- | --- | --- |
| Publication entry | The curator's description and a separately verifiable target | The curator can edit the listing. This grants no authority over installed software. |
| Stable IDS address | The current signed release record under a chosen network, publisher, item and schema | The publisher can issue another revision. Offer **Pin this release** and **Follow latest**. |
| Exact IDS address | One signed record revision and digest | The lookup can fail if the provider drops that revision. Keep the bundle and evidence for offline use. |
| Content address | Immutable bytes verified against the address | Fetching bytes may be necessary to identify the application. An update source requires a separate choice. |
| Email attachment or USB file | A complete signed bundle, inspectable offline | Import a successor manually or explicitly attach a verified source. |

Reuse [IDS addresses](../crates/trust-protocol/src/resources/address.rs), [publication entries and reviews](../src/publications.rs) and [public proofs](../docs/protocols/publications.md). Work out how to replace the [trial catalog](../runtime/tn-app/src/garden.rs). Give publishers **Copy this release**, **Copy latest link** where available and **Export bundle**. Verify immutable delivery before advancing a stable item. Recover interrupted submission, public release and listing separately.

### What does the participant see?

Show the verified signer, version, size, compatibility, requested access and current installation beside bounded, passive Markdown. Distinguish author, IDS publisher and curator. Resolve a selected target separately. Allow direct opening in the host before Reader or Home is installed. If a stable name changes while the participant is reading, retain the reviewed candidate and offer the new version separately.

| Action | What survives |
| --- | --- |
| **Inspect** | No application execution or installation. A network lookup can disclose interest. |
| **Run once** | Verified bytes may stay in an evictable cache. Use a fresh instance and temporary state even if the application is installed. An explicitly approved service write survives exit. |
| **Install** | Retain the exact release and evidence, make it available in the chooser and allow private drafts. Choose defaults and grant access separately. |
| **Remove** | Stop instances and update checks, retire defaults and grants, offer to keep or delete drafts and retain evidence needed to reconcile dispatched work. |

Design one flow for the CLI, terminal and window. Decide how to move [native program preferences](../docs/applications/tn.md#remember-services-and-applications) and [agent bindings](../docs/applications/signing-agent.md) to `tn program` before assigning `tn app` to bundle management.

### What does an update authorize?

Keep three choices independent. Start with pinned, manual checks and review before switching.

- **Version.** Pin an exact release or follow a stable source. A pinned participant can still ask about updates and switch explicitly.
- **Timing.** Use the same check on demand and optionally at startup. Show who will receive the lookup. Keep the host usable during outages.
- **Activation.** Offer review or automatic activation for compatible successors when following. Compare signer, application ID, interface, state and effective access. A newer IDS revision can name older code. Track source history separately from the signer's release sequence. Stop on conflict, missing evidence, suspension, signer change or broader access.

Walk through a compatible correction, a new write request and an incompatible draft format. Decide how a participant carries drafts forward, handles a signing key change and recovers after rollback. Preserve blocks. Never silently transfer grants, handler defaults or pending work. Stage verified bytes before an atomic switch between sessions. Keep the previous working release and its drafts.

**Design review.** Draw the inspection screen and the update comparison for Jo and Lee. For each action, list the network requests, whose signature is checked, what is saved locally and what happens if the user declines. Use those examples to settle the open choices in [ADR 0086](../docs/decisions/0086-application-releases.md) and write the acceptance scenarios.

### Implement and verify the agreed design

- Specify the signed declaration, package bytes, optional bounded compression and release record in `docs/protocols/application-releases.md`. Keep the [host specification](../docs/architecture/host-interface.md) focused on behavior. Replace trial identifiers across producers, both hosts, bindings, translation fixtures and inventories together under [ADR 0006](../docs/decisions/0006-pre-release-compatibility.md). Add independent verification vectors. Test that record and listing permissions in the [agent](../runtime/tn-agent/src/policy.rs) cannot sign code.
- Extend [admission](../crates/trust-app-runtime/src/admission.rs) and [release management](../runtime/tn-app/src/desktop/releases.rs) for single-use launch approval, participant installations and independent worker validation. Extend [signed operations](../crates/trust-app-runtime/src/admission/declaration.rs) using the [permission inventory](../docs/protocols/permission-inventory.md). Test substitution, replay, two signers with identical titles, denied disclosure, persona changes, interrupted updates and disk exhaustion. Preserve the [third-party admission criteria](local-applications.md#safety-criteria-before-running-third-party-bundles).
- Extend [Merkle releases](../features/applications/merkle_releases.feature), [knowledge gardens](../features/applications/knowledge_gardens.feature), [publications](../features/applications/publications.feature) and [resource actions](../features/applications/resource_actions.feature). Run focused tests, independent vectors and the Phase 1 regression suites. Update participant and publisher guides alongside working commands. Record accepted decisions and retain historical measurements.

**Phase 2 exit check.** Run both installations with [restricted workers](../tests/application-runtime/). Jo runs the detached editor once, installs it pinned and reopens a draft offline. Lee follows Mira through IDS and accepts a compatible startup update. Both decline a later request for wider access. Change the catalog target, interrupt a switch and take the publisher offline. Verify the active release, drafts, grants and recovery choices independently on each machine.
