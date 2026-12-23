# 0086. Distribute Trust Network applications independently of the host

Proposed on 2026-12-23. Extends [host authority](0030-local-application-authority.md), [publications](0046-publications.md) and the [portable interface](0058-portable-host-interface.md).

The [independent builds](0087-application-builds.md) use the existing approval flow. The release format, link behavior and update policy below are proposals for [Phase 2](../../plans/application-releases.md#phase-2-design-application-delivery-and-updates).

## Problem

Mira emails Jo a photo editor. Lee finds the same release in a photographer's catalog. Jo wants to try it once on a train. Lee wants to keep the version the photographer reviewed and hear about fixes. Neither wants the photographer to choose which code runs next or which photos it can read.

By default the [Linux installer](../../runtime/tn-app/linux/) supplies reviewed packages alongside trusted programs. The [release commands](../../runtime/tn-app/src/desktop/releases.rs) require durable operator approval even for a preview that runs code. The [distribution exercise](../../tests/acceptance/archive_trackers/releases.rs) already separates the name, the bytes and the reader's decision for a few editors.

## Decision

A **Trust Network application** is a signed bundle containing a WebAssembly component and its declaration. It runs in a sandbox on the participant's side. All access to devices, storage, identity and services goes through the runtime. Home, the editor and the publisher use the same interface. Retire the local and remote application categories.

The participant installs native software separately. The reference implementation includes the CLI (`tn`), Application Host (`tn-app`), signing agent (`tn-agent`) and restricted helpers. The host can run without any reference application installed. It owns inspection, launch, permissions, updates and recovery even when Home fails.

A **service** operates on the other side of a request. Its operator chooses identities, software, runtime and connectivity, subject to the agreements and profiles it offers and the networks it joins. A service on the same machine retains its own authority. A service can use other services. The application sandbox imposes no implementation requirements on them.

### One release, several ways to find it

Identify an application by its signing authority and stable application ID. Identify a release by the digest of the complete signed bundle. A title, version label or component digest alone cannot distinguish two declarations over the same code. Keep compression optional at delivery. Bound the decoded size and verify the exact original bundle before admission.

Publish a small signed declaration that can be read separately from the component. Include the identity, version, component hash and length, interface, state format, actions, features, requested operations and bounded descriptive Markdown. The same declaration travels inside the bundle. An IDS release record binds it to the complete bundle digest, size and exact retrieval information. Show the curator, record publisher and code signer separately when they differ. A signature made with a previously unknown key identifies that key. Recognizing its owner requires separate evidence.

An ordinary [publication](0046-publications.md) can list an exact release or a stable IDS item whose publisher issues successive signed revisions. Offer an immutable copy by content address or as a complete file as well. Keep [Archive delivery](0043-merkle-editions.md) independent of this choice. A changing IDS name can point to immutable bytes on every revision. An exact IDS reference detects substitution. Keeping the bytes and their evidence makes the pin useful after the provider drops that edition.

### What the participant authorizes

| Choice | Effect |
| --- | --- |
| Inspect | Show verified facts and requested access in host controls. Render the author's prose passively. Opening a listing starts no component, follows no embedded links and buys no blocks. Resolve the selected target under its own access rules. |
| Run once | Fetch or reuse the inspected release, check admission and launch one instance with fresh temporary state. Leave no installation, handler preference, standing grant or update subscription. Verified bytes may remain in an evictable cache. |
| Install | Retain the exact bundle and evidence locally, make it available to the chooser and allow private drafts on use. Installation alone starts no code. Choosing Home or a default handler remains separate. |
| Remove | Stop instances and update checks, retire launch permissions and defaults, and offer to keep or delete drafts. Preserve recovery evidence for dispatched operations. |

Running as Jo means the host can act for Jo's [chosen persona](0014-personas.md) on a particular network. An offline calculation needs no identity disclosure. The sandbox receives scoped references and approved results. The host holds the service connections and asks the agent for specific signatures. The agent identifies the native caller. The host distinguishes the applications inside it.

Treat signed requests as a ceiling. Check the live instance, adapter's downstream operations, destination, resource, terms and [participant rules](0079-participant-rules.md) before access. Keep agent confirmation and provider authorization independent. A one-time run can still make a permanent change if Jo approves a public post. Closing the editor discards the temporary draft and leaves that post in place.

For a routine request offer **Deny** or **Allow once**. For installed applications also offer a session or remembered rule where the host can enforce the exact scope. A block wins over an allow. Show the actual recipient and item. If the editor asks for access to all the photos when Jo chose one, refuse the wider request. Queue background work that needs a new decision for review before dispatch.

### Updates

Keep the active release exact in every mode. **Pin** keeps it there until the participant explicitly switches. **Follow latest** permits a verified successor from a chosen stable source under the participant's update policy. A file or bare content hash supplies no next version. Offer to attach a verified source or import another signed release by hand. Following a catalog alone never selects a software update source.

Use the same check for **Check now** and an optional **Check at startup**. Explain which parties a lookup contacts. Default to pinned with manual checks. A pinned user can sign up for notifications. Followers can review each update or opt into automatic activation of compatible releases. Checking, fetching, activating and launching are separate decisions.

An IDS publisher can issue a new record pointing to old code. Have the code signer include an increasing release number in the declaration for each application ID. Check the [source history](0047-public-mirrors.md) and the signed release number independently. Treat the same number with a different release digest as a conflict. A new mirror of the same release requires no reinstall.

For automatic activation require a fresh source, continuous signer, same application ID and a release newer than the highest verified one previously seen. Retain a verified pending candidate for later review. Stop for a conflict, stale or suspended source, missing history, key change, incompatible state or interface, or additional effective access. Keep an offline pin available under local policy, visibly dated. Stage the candidate separately, switch atomically between sessions and retain the previous working release. A deliberate rollback preserves knowledge of newer revisions.

Keep [handler choices](0057-desktop-intents.md), positive grants and private state bound to their reviewed releases. Ask before transferring drafts. Preserve applicable blocks. An automatic code update cannot approve access, migrate a draft silently or resume an interrupted service request.

## Rationale and consequences

Jo can pass the exact release to Lee without introducing Lee to a catalog, a new host or Jo's credentials. A distributor can disappear without taking an installed editor with it. The cost is local retention, explicit decisions about continuity and an updater that can recover from interruption.

This proposal promotes the bundle to a shared contract across independent hosts. The [pre-release compatibility policy](0006-pre-release-compatibility.md) still applies. Keep the current [reviewed-input limit](0060-application-sandbox.md) until the implementation meets the [admission criteria](../../plans/local-applications.md#safety-criteria-before-running-third-party-bundles). Enabling independent publishers requires replacing the public fixture key and reviewing the isolation boundary.
