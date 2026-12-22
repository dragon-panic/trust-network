# Experiments that could change the recommendation

[Report and recommendations](README.md) · [Platform evidence](platforms.md) · [Technology and reuse](technology.md) · [Applications](applications.md)

These are proposed trials. The thresholds are decision rules for a pilot, not measured results. Start with synthetic records and test credits. Preserve fixtures, implementation versions, counts of manual decisions, developer hours, wall time, transferred bytes, failed attempts and repair time. Report failed cases alongside successful runs. Keep accepted findings in [experiments](../experiments/) and record any lasting architectural constraint separately.

## Different ways to present the same application

These are design targets. Each implementation must document the actual runtime, component loading path, trust assumptions and supported features.

| Host | How someone edits and saves the invitation | What to exercise |
| --- | --- | --- |
| Line CLI | Name a field, replace its value and activate a numbered button. | Reproducible transcripts and an explicit policy for noninteractive decisions. |
| Full-screen TUI | Focus the field, type, tab to Save and press Enter. | Resizing, focus, Back and a trusted prompt outside guest input. |
| Electron | Use a desktop form and a host-owned chooser. | Keep native integration behind the host. Guest text cannot become script or privileged input. |
| Browser | Render controls in a page and run the component through a compatible adapter. | Verify the mapping from the admitted component to any generated code. Test page reload and missing storage. |
| iOS | Use a native form, a sheet for selection and a visible way to cancel. | Test suspension between approval and reply, and refuse unsupported loading or execution modes. |
| Android | Use native controls and a picker, then return to the initiating task. | Test activity recreation, Back and stale results after a persona change. |

A new renderer on the reference host is useful. A second host independently implements admission, state transitions, permissions and result routing. Both can use generated WIT bindings. Neither package format compatibility nor matching screens prove equivalent isolation.

## One component, two runners

Start with the [portable editor cases](../architecture/host-interface.md#a-small-compatibility-test). Use separate host implementations with the same admitted guest. The estimator below tests a richer domain operation beyond that core.

**Question.** Can a developer implement one [estimating app](README.md#how-to-build-an-app) and use it in two independent hosts without learning TN transport, key management or presentation internals?

**Build.** Compile a component that exports the proposed `step` function. First inspect its actual imports. Use a Wasmtime terminal host and a second host rendering a local form, with independently written adapters. Try [jco](https://github.com/bytecodealliance/jco) for the browser path. Use the same component digest, starting document, mock supplier and event fixtures. Record build dependencies, amount of host-specific app code, first-run effort and bytes copied per edit. Compare a plain bundled web version for authoring effort.

1. Open a blank estimate, edit the panel count, save, restart on the other host and reproduce the total. Run without TN credentials. Compare document semantics, available actions and labels across renderers.
2. Decline stock lookup. Verify that local calculations continue and no service request is sent. Approve one synthetic request, lose the reply, restart and show the unresolved outcome without a second dispatch.
3. Supply ordinary test components that require an unavailable import, exceed a deliberately small work quota or return an invalid view. Refuse incompatible code before providing the document. Keep the last committed document and the other instance responsive. Run a separate isolation review for each host.
4. Have a developer unfamiliar with the host build a second small app from the kit. Track which steps need intervention and which application-specific decisions leaked into the host.

**Expectation.** Typed actions and private document state should travel easily. Toolchain imports, view expressiveness and the cost of copying state are likely to dominate the next decision.

**Pass or fail.** Require the same guest artifact on both hosts, no platform-specific guest code, equivalent results, bounded failure and no unapproved external effects in the fixtures. A mock answers interface questions only. If a host needs special knowledge of cabinetry, extract a typed service extension. If document copying dominates, compare a bounded borrowed resource. If both hosts need identical application-specific fixes, revise the contract before standardizing it.

## Attach a cropped photo without sharing the original

**Question.** Can a composer, a photo source and two interchangeable editors cooperate without app-specific integrations? Test the [picker and sharing flow](README.md#open-with-pick-and-share) with a synthetic image containing an obvious margin and dummy metadata.

**Build.** Ask for one image from inside the composer. Select the original through the host. Offer two handlers for `photography/1 · Develop`, request a crop and save the reviewed rendition through a local service. Give the composer a chance to open that exact revision with its own approval. Repeat with the second editor, cancel at each chooser and change the source revision between preview and export.

**Expectation and decision.** Both editors should work without changes to the composer. Only the chosen editor receives the selected input. Neither gets the album. The exported file must decode to the approved pixels with no original attachment or private metadata. A revision change must preserve the reviewed input or require fresh review. Cancellation returns no result and sends nothing. If the composer needs to understand a particular editor's private format, revise the result contract.

## Share a release from a personal network

**Question.** Can a developer with only a personal node give a new user a working app link without purchasing hosting or administering a separate server?

**Build.** Use three independent installations. Mira publishes one signed edition and sends the link to Jo, who has no prior enrollment on her network. Jo opens it, tries it on a local photo and explicitly agrees to serve a copy. Shut down Mira's node. Have Lee open the same link with an empty cache. Repeat with no available peer, then send the release as an attachment. Use a second release to distinguish sharing a version from following updates.

**Expectation and decision.** Jo and Lee should receive identical verified code, keep their data local and reopen the app offline. The original link must still select the first edition. With all sources offline, show that delivery is pending. Record required setup steps, third-party dependencies, who pays for transfer and whether any unpublished records are visible. A prearranged reader grant, shared filesystem or manually supplied peer address leaves part of the test unresolved. A real cross-device trial requires a new transport adapter.

## Separate support from service charges

**Question.** Can the same signed app circulate freely while its author receives support and a supplier recovers the expense of a remote operation?

**Build.** Share a signed release directly between two installations with the author offline. Use a simulated recurring contribution and test credits for a separately quoted hosted stock lookup. Repeat with CAS where delivery is available. Record any bandwidth charge separately.

**Expectation and decision.** Mira starts and cancels contributions. Jo never contributes and buys one lookup. Both can install the same public update, reopen old projects and prepare quotes offline. Require no contribution checks at launch or update, no future contributions after effective cancellation and only the approved service charge. If any local feature depends on payment status, separate those responsibilities in the host. A test-credit run cannot establish whether real users will fund development.

## 1. Replace the ledger without a network

**Question.** Is the valuable common interface a file, a collection schema or an execution environment?

**Build.** Use an embedded store and a documented export. Make two independent readers, for example Rust and Python using only the format description. Include 100 synthetic transactions, two currencies with different scales, a refund, duplicate source IDs, a correction, an attachment, a removed item and an unknown extension. Run without TN enrollment. Repeat publication of selected entries through [typed collections](../services/identity.md#portable-value-schemas).

**Expectation.** Format and business semantics will account for more integration work than storage. Signatures help a recipient check provenance.

**Pass or fail.** Both readers reproduce exact balances, identifiers, provenance and correction history. A second import adds zero entries. Unknown material survives round-trip or blocks lossy export. Missing attachments and a stale deletion must be reported. If the second client needs the first client's private database or code, fix the export before designing a runner. If files suffice, keep network publication optional.

## 2. Lend one file to two independent importers

**Question.** Can one trusted broker distinguish untrusted guests without expanding participant key authority?

**Build.** Run the [sample importer](technology.md#execution-and-authority) in Wasmtime and a trusted native control. Give each of two instances one different source. Configure tiny test budgets for input, output, CPU, memory, logging and concurrent calls. Include benign fixtures that ask for an unavailable resource, retain a stale handle, return an oversized result and run past a deadline. Switch personas and close one instance. Review output in the host.

**Expectation.** An explicit input resource is enough. The broker will need separate accounting for host work and result conversion.

**Pass or fail.** No unintended file, identity, raw key, socket or service effect becomes available. The other instance remains usable after a limit is reached. Closing or switching invalidates old access. Record cold start and peak memory against native. If any operation requires lending an owner circuit, stop and narrow the adapter. If the narrow interface costs too much to implement, compare it with an importer running inside the isolated web bundle.

## 3. Buy one operation and lose the reply

**Question.** How much reusable service composition is missing today?

**Build.** Adapt [file inspection](../architecture/service-composition.md) to a reviewed extract. Let two callers share a small provider-enforced budget. Drop the reply after acceptance, restart the client, deliver a [withdrawal](../decisions/0007-service-revocation.md) to one recipient while another is offline, then reconcile. Compare retrying a posting with requesting another Archive dispatch under the [existing rules](../protocols/service-profiles.md).

**Expectation.** A broker can present one workflow while the services retain different retry rules. A receipt and a status query matter more than transparent remote invocation.

**Pass or fail.** No order exceeds the shared ceiling, no posting occurs twice, extra dispatches are visible and charged according to the profile, and unresolved delivery remains marked pending. The historical decision survives withdrawal. If clients cannot distinguish unknown from rejected, revise that service's contract. Propose shared syntax only after a second unrelated service exhibits the same gap.

## 4. Move the hosted notebook with work in flight

**Question.** Can a user leave without restoring a stale writer or paying twice?

**Build.** Use two isolated local operator homes, a separately controlled approval client and a mock scheduler with one cooperating recipient. Start from [collection handoff](../experiments/identity-resources.md) and [recovery constraints](../decisions/0028-local-recovery.md). Add a manifest of code digests, live data, key versions, outstanding effects, recipients and grants. Compare a full cold move with a per-app export. Repeat with an omitted secret variant, an unavailable old host and a backup just before cancellation.

**Expectation.** Cooperative handoff should work. Abrupt loss should expose uncertainty that no amount of rehashing can remove.

**Pass or fail.** A clean move preserves exact references and yields one accepted reminder at the recipient. The previous writer can no longer act there. Missing secrets, an uncertain cutoff or a recipient unable to deduplicate must prevent a claim of clean continuity. Measure outage, operator steps and remaining dependencies. If only full-image moves work, limit portability claims. If independent witnesses would have changed the failed case, price them before adding a protocol.

## 5. Use one action from a browser, a terminal and an agent

**Question.** What must be common across interfaces and execution sites?

**Build.** Present the same five-entry preview through native HTML, a restricted [A2UI catalog](https://a2ui.org/specification/v1.0/schemas/), a text client and a headless caller. Try jco for the pure parser. Keep a phone browser as a real target. Start with a fixture web adapter and label its trust boundary. The [current IPC adapter](../decisions/0023-connection-methods.md) cannot serve the phone directly. Simulate latency, reconnects, an expired quote and a changed recipient.

**Expectation.** Shared typed actions will travel farther than shared layout. Browser distribution and independent approval will be harder than displaying a form.

**Pass or fail.** All clients produce equivalent proposals. Keyboard and screen-reader users can identify the amount, recipient and effect, correct a row and cancel. Stale previews fail, an under-authorized agent stops and a dropped reply recovers the original result. If rendering needs arbitrary executable widgets, keep the action model and use separate views. If browser binding costs dominate, move only parsing or presentation to the other side.

## 6. Change the publisher's code, signer and mirror independently

**Question.** Does content addressing lower distribution cost without coupling upgrades to state loss?

**Build.** Package the importer as [OCI artifacts with TUF metadata](technology.md#release-discovery-and-installation). Use a local archive and HTTPS fixture as controls, then add one Hypercore or IPFS mirror. Rotate the release key, change one requested import, replace a mirror and interrupt a schema migration. Test an expired update and continued offline use of a previously approved release.

**Expectation.** Simple mirrors will win for a small app. A peer source may help during an outage or a large repeated download.

**Pass or fail.** Every accepted copy matches its pinned digest. A stale channel cannot authorize a new install. New powers require a separate decision. Interrupted migration leaves one coherent code and state pair. Record availability, transferred bytes, warm and cold start, metadata exposure and seeding cost. Retain a peer adapter only if a measured availability or cost benefit justifies operation.

## 7. Split a garden and a chat room

**Question.** Can draft reconciliation and confidential membership stay outside base identity?

**Build.** Use three replicas, two disconnected writers and a shared paragraph. Compare [Automerge conflict handling](https://automerge.org/docs/reference/documents/conflicts/) with an explicit conflict list. Try Willow area selection separately, without assuming a complete sync implementation. Publish one reviewed edition through TN. In a separate small [MLS](https://www.rfc-editor.org/rfc/rfc9750.html) group, remove a device and enqueue messages on both sides of the membership change.

**Expectation.** Replicas can converge while authors still disagree. Security consequences depend on which epoch a sender actually knew.

**Pass or fail.** Deliver edits in different orders and recover both authors' contributions or an explicit conflict. No private draft enters the public export. The removed device cannot open new-epoch messages. Show stale-epoch delivery and old copies honestly. If a common identity service must order every paragraph or inspect every message, revisit the boundary. Keep separate protocols where their guarantees differ.

## 8. Can support sustain the developer?

**Question.** Can voluntary contributions pay for development while hosted services cover their own operating costs?

**Build.** In an opt-in pilot, make the same application available to everyone. Offer one-time and recurring support through the runner and a separately priced hosted service. Record net contributions, cancellations, sponsor concentration, maintenance hours, service costs and paid requests. Use voluntary feedback rather than monitoring local launches. Offer a complete export and observe whether people keep supporting the author.

**Expectation.** A small group of businesses may contribute more than a large audience of occasional users. A hosted service may cost more in support and upstream charges than its compute bill suggests.

**Pass or fail.** Compare net recurring contributions with a declared maintenance budget over several billing periods and repeat without the largest sponsor. Separately compare service receipts with hosting, labor and upstream expenses. If development is underfunded, test a specific improvement campaign or organizational sponsorship. If the service loses money, revise its price or scope. Preserve the ability to leave and keep using the local application.

## Decision sequence

Start with the two runners and the support and service trial. Use 1 and 2 to test data portability and narrower authority, 3 and 6 for service recovery and updates. Defer 4, 5 and 7 until an application needs remote hosting, richer interactions or collaboration. Record costs throughout for the funding trial.
