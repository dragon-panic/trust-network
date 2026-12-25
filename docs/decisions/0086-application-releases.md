# 0086. Distribute Trust Network applications independently of the host

Accepted on 2026-12-23 for online admission and reviewed packages. Extends [host authority](0030-local-application-authority.md), [publications](0046-publications.md) and the [portable interface](0058-portable-host-interface.md).

[ADR 0105](0105-manager-views.md) defines the private management views and their navigation boundary.

The [independent builds](0087-application-builds.md) keep operator approval separate from participant selection. See the [design review](../../plans/application-release-review.md), [protocol](../protocols/application-releases.md), [publisher guide](../applications/publish-application.md) and [participant guide](../applications/application-releases.md).

[ADR 0101](0101-notes-access.md) keeps collection allows for notes specific to the exact release.

## Problem

Mira emails Jo an exact link to Notes. Lee finds the same release in a photographer's catalog. Jo wants to try it before boarding a train and keep working offline. Lee wants to keep the version the photographer reviewed and hear about fixes. Neither wants the photographer to choose which code runs next or which letters it can read.

By default the [Linux installer](../../runtime/tn-app/linux/) supplies reviewed packages alongside trusted programs. The [release commands](../../runtime/tn-app/src/desktop/releases.rs) require durable operator approval even for a preview that runs code. The [distribution exercise](../../tests/acceptance/archive_trackers/releases.rs) already separates the name, the bytes and the reader's decision for a few editors.

## Decision

A **Trust Network application** has an identity on a network. Each release is a signed bundle containing a WebAssembly component and its declaration. It runs in a sandbox on the participant's side. All access to devices, storage, identity and services goes through the runtime. Home, the editor and the publisher use the same interface. Retire the local and remote application categories.

The participant installs native software separately. The reference implementation includes the CLI (`tn`), Application Host (`tn-app`), signing agent (`tn-agent`) and restricted helpers. The host can run without any reference application installed. It owns inspection, launch, permissions, updates and recovery even when Home fails.

A **service** operates on the other side of a request. Its operator chooses identities, software, runtime and connectivity, subject to the agreements and profiles it offers and the networks it joins. A service on the same machine retains its own authority. A service can use other services. The application sandbox imposes no implementation requirements on them.

### Who owns the release feed and who pays for it?

Identify an application by its recognition network and subject GUID. The network's [IRS](0005-collection-resolution.md) recognizes its signing key and assigns its collections to IDS providers. The application identity owns its canonical descriptor and release feed. The descriptor points to the feed, an ordinary [publication](0046-publications.md) whose entries reference exact releases. The application needs no running service or dedicated server. Its signing key stays outside the sandbox. A running copy acts for the participant.

Locate the [descriptor](../../runtime/tn-app/src/releases.rs) in the subject's named `tn-applications` collection at SHA-256 of the ASCII string `descriptor`, schema `tn/application/1`. The subject signs its own feed reference. This leaves its home publication available. The [publisher](../../runtime/tn-app/src/releases/publish.rs) keeps a private journal of exact inputs and checks a complete read through the selected Archive before advancing a name. Resume an interrupted submission, public decision or announcement independently. The [recovery exercise](../../tests/acceptance/publications/recovery.rs) moves identical objects from donated storage to a separate agreement.

The parties choose how to supply and pay for storage, publication and delivery. Mira can delegate part of her storage allowance to Notes under her provider's terms. A cooperative can donate bandwidth. Notes can have dedicated resources under its own agreements. These arrangements can coexist or change independently. Supplying resources alone confers no power to sign releases, edit the feed or access a participant's data.

### One release, several ways to find it

Identify a release by the digest of the complete signed bundle. A title, version label or component digest alone cannot distinguish two declarations over the same code. Keep compression optional at delivery. Bound the decoded size and verify the exact original bundle before admission.

Publish a small signed declaration that can be read separately from the component. Include the identity, version, component hash and length, interface, state format, actions, features, requested operations and bounded descriptive Markdown. The same declaration travels inside the bundle. An IDS release record binds it to the complete bundle digest, size and exact retrieval information. Show the curator, record publisher and code signer separately when they differ. A signature made with a previously unknown key identifies that key. Recognizing its owner requires separate evidence.

An ordinary [publication](0046-publications.md) can list an exact release or a stable IDS item whose publisher issues successive signed revisions. A changing IDS name can point to immutable bytes on every revision. An exact IDS reference detects substitution.

Require an exact public IDS revision as evidence even for a `sha256:` link. Compare the claimed bundle digest independently. Freeze the exact address during review and recheck that address at admission. A stable publication can announce a different target while the participant is reading. A signed review remains tied to its cited revision.

Start with online verification for first admission, including **Run once**. Defer participant sideloading from detached files. A future USB import could supply the bytes while the host verifies the same release through the ordinary online checks. Keep the existing operator workflow for reviewed fixtures. [ADR 0088](0088-development-builds.md) also uses this workflow for privately signed development builds.

### Installation and private storage

Use [Archive delivery](0043-merkle-editions.md) and the [general local block cache](../../crates/trust-local-storage/src/cache.rs) for release bytes. The host records which exact release the participant chose. Installation also pins the complete verified content locally and retains the evidence and any reader material needed for offline launch. An ordinary cache entry can be evicted. A remote supplier can disappear. Neither event should break an installed editor. A [local pin](0039-archive-intermediaries.md) creates no advertisement or permission to serve the blocks.

Install once per participant profile on this device. All its personas can launch that version. Keep [private storage](0034-sandbox-storage.md) separate by profile, application identity, persona and network. Switching from Jo's personal persona to a club persona opens another private space. Never hand the new instance the old instance's state or references. After continuity checks, offer to copy compatible drafts when switching versions. A fresh start keeps the previous snapshot available for rollback. A different state format always needs a fresh start. A document saved to a service has its own lifetime and access rules.

### What the participant authorizes

| Choice | Effect |
| --- | --- |
| Inspect | Show verified facts and requested access in host controls. Render the author's prose passively. Opening a listing starts no component, follows no embedded links and buys no blocks. Resolve the selected target under its own access rules. |
| Run once | Check admission and launch one instance with fresh temporary state. Leave no installation, handler preference, standing grant or update subscription. Archive may evict the cached blocks after use. |
| Install | Commit the offline pin before adding the release to the chooser. Installation alone starts no code. Choosing Home or a default handler remains separate. |
| Offload | Stop execution and automatic installation. Release the application's local content pins. Keep the selected digest, evidence and private data. Restoring requires the exact release or an explicitly approved replacement. |
| Delete | Stop instances and automatic installation. Release local content pins, retire grants and defaults and confirm deletion of private data across the profile's personas. Preserve service documents, independent subscriptions and evidence needed to reconcile dispatched operations. |

Running as Jo means the host can act for Jo's [chosen persona](0014-personas.md) on a particular network. An offline calculation needs no identity disclosure. The sandbox receives scoped references and approved results. The host holds the service connections and asks the agent for specific signatures. The agent identifies the native caller. The host distinguishes the applications inside it.

Treat signed requests as a ceiling. Check the live instance, adapter's downstream operations, destination, resource, terms and [participant rules](0079-participant-rules.md) before access. Keep agent confirmation and provider authorization independent. A one-time run can still make a permanent change if Jo approves a public post. Closing the editor discards the temporary draft and leaves that post in place.

For a routine request offer **Deny** or **Allow once**. For installed applications also offer a session or remembered rule where the host can enforce the exact scope. A block wins over an allow. Show the actual recipient and item. If the editor asks for access to all the photos when Jo chose one, refuse the wider request. Queue background work that needs a new decision for review before dispatch.

### Applications on the desktop

Offer **Applications** as a replaceable reference Wasm application. Give it and the `tn app` CLI the same host operations for inspecting releases, comparing updates and requesting changes. An installation list can reveal private interests. Require permission to see it and limit results to the authorized profile and context. Show storage totals without opening private drafts. Keep the contents of other personas' permissions and data private.

The host verifies the target and presents the exact release, permission changes and consequences in trusted controls before committing a change. Applications cannot approve its own requests. Keep the [host chooser and recovery controls](0057-desktop-intents.md) available when Applications is absent, denied access, offloaded or broken. A participant can use them to install Applications itself.

Use the signed operations `list-applications` and `review-application`. The [host controls](../../runtime/tn-app/src/desktop/management/controls.rs) mediate disclosure and bind selections to short-lived row references. A [review](../../runtime/tn-app/src/desktop/management.rs) expires after five minutes. Consume it once under the profile lock. Check the principal, supplier, selection generation and exact release again. Native preferences and agent bindings use `tn program`. The signing agent continues to see the installed native caller. Its record and publication permissions cannot sign an application declaration.

### Updates

Every installation pins an exact release. A participant can follow the application's feed, several curators or none, even without installing anything. A subscription supplies information and grants no authority. Group announcements by application identity and release digest. Show who recommended each release. A participant can also open an exact release link without subscribing.

Use the same check for **Check now** and an optional **Check at startup**. Explain which parties a lookup contacts. Default to manual checks and explicit installation. Any automatic installation requires a separate participant rule. Checking, fetching, activating and launching are separate decisions.

An IDS publisher can issue a new record pointing to old code. Have the application sign an increasing release number that continues across key rotations. Check the [source history](0047-public-mirrors.md) and the signed release number independently. Treat the same number with a different release digest as a conflict. A new mirror of the same release requires no reinstall.

Verify continuity under the application's network rules across [rotation and recovery](../services/directory.md#change-the-signing-key). Show which occurred. Preserve historical acceptance evidence with offline bundles. A former key's signature alone cannot date a release. Missing or conflicting evidence stops permission carryover and automatic activation. An installed pin remains usable offline under local policy.

Extend [IRS resolution](0005-collection-resolution.md) with an owner-only [key history](../../crates/trust-protocol/src/resolution/history.rs). The publisher can attach the signed history to release records. Check up to sixteen consecutive changes against the enrollment commitment and fresh recognition. Disclose the signed registration only when a recovery relies on it. The [lineage check](../../runtime/tn-app/src/lineage.rs) requires the earlier evidence to agree with the new chain. A former key requires independently verifiable acceptance under that key.

For a verified successor, carry forward remembered [participant rules](0079-participant-rules.md) for the same application within their original persona, network, operation, destination, resource and expiry limits. Preserve blocks. Show new, changed and removed requests before switching. If Notes may edit one letter and now requests the whole collection, it retains access to that letter alone. Wider access needs a separate decision. Record the exact release responsible for each action.

Automatic activation also requires fresh evidence, a newer release than any previously verified, compatible state and interface, and no expanded access. Stage the candidate separately, switch atomically between sessions and retain the previous working release. A deliberate rollback preserves knowledge of newer revisions. Ask before transferring drafts or changing [handler choices](0057-desktop-intents.md). Never resume interrupted work solely because code changed.

The [installation store](../../runtime/tn-app/src/desktop/installed.rs) seals the selection and drafts in a profile scope. Stage a complete new pin and verify it with a restricted worker before committing the selection. A live instance holds a shared lease. Activation needs an exclusive lease. Retain the previous pin until it ages out or the participant offloads. Reclaim abandoned staging pins against the durable selection. Offloading both pins makes rollback dependent on recovering the bytes. A compatible verified successor can recover retained drafts even if the original supplier disappears.

Automatic activation includes copying compatible drafts. Limit the rule to the approving persona, pinned network and chosen zero-price Archive credential. Manual switches, rollback and offload cancel it. Keep release numbers already seen across rollback. Defaults stay bound to exact releases. A new installation after deletion receives a new local identity for permission continuity. Independent subscriptions and service documents survive.

## Rationale and consequences

Jo can pass an exact link to Lee without sharing Jo's credentials. A distributor can disappear without taking an installed editor with it. Offloading gives up that guarantee. Show this consequence before freeing the last local copy.

The [Jo and Lee exercise](../../tests/acceptance/publications/participants.rs) checks the two routes through restricted workers. The [manager scenario](../../features/applications/resource_actions.feature) also exercises refusal and host recovery.

The bundle is a shared contract across independent hosts. The [pre-release compatibility policy](0006-pre-release-compatibility.md) still applies. Keep the current [reviewed-input limit](0060-application-sandbox.md) until the implementation meets the [admission criteria](../../plans/local-applications.md#safety-criteria-before-running-third-party-bundles). Use dedicated keys for publication. The public fixture seed has no private authority. Opening admission to unreviewed inputs still requires an isolation review.
