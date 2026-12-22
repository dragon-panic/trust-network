# Implementing a compatible application host

**Portable host specification · tn:host-trial@0.9.0 · pre-release**

[Desktop design](../trust-network-desktop.md) · [Host decision](../decisions/0058-portable-host-interface.md) · [WIT source](../../applications/guest-kit/wit-host/host.wit) · [Guest tutorial](../applications/portable-guest.md) · [Compatibility cases](../../applications/guest-kit/compat/cases.json)

Imagine writing Notes once. On the train I open it in an Android host, on my laptop in an Electron host and over a terminal connection in a line interface. I want **Save** to mean the same thing in all three places. If I save an invitation on the train, the laptop can request the accepted revision through my library. My unfinished drafts and the phone's approvals stay on the phone.

A **host** is the program I trust to run components, present their views and enforce the limits of each sandbox. A **guest** is one of those components, including Home. Anyone should be able to implement either end from the contract. A new host can choose its own engine, language, presentation, storage and service adapters. It must earn the participant's trust separately.

The Linux [runner](../applications/tn-app.md) already has line and terminal presentations of one host. [Player and Screenings](../../applications/guest-kit/desktop/src/player.rs) use the same controls and scoped references as the other portable applications. The interface below is the pre-release contract for portable applications. The [Linux sandbox](../decisions/0060-application-sandbox.md) specifies how the reference installation isolates execution and decoding. The [restricted desktop trial](../applications/tn-app.md#install-the-restricted-desktop-fixtures) implements core controls and navigation.

## What an implementation agrees to

The [WebAssembly Interface Types definition](../../applications/guest-kit/wit-host/host.wit) specifies the calls and data. This document specifies their meaning. The core supports a text editor and a caller that needs a saved item. The version also defines typed optional proposals for navigation, library access, publications, files, presentation, jobs, image editing, prices and orders. An implementation advertises only operations it can handle.

| Shared contract | Host choice |
| --- | --- |
| Identity of the admitted release, exact interface version, required and optional features, state format | Installation, publisher policy, runtime and update mechanism |
| Ordered controls, semantic events, one turn at a time, one pending request per instance | Terminal commands, native widgets, touch, focus and visual layout |
| Action, input revision, requested access, expected result and refusal | Handler ranking, available applications, grant duration and stricter local policy |
| Private state boundaries, cancellation, recovery and the meaning of a successful save | Where to store state, process boundaries, scheduling and local resource ceilings |

### Before opening a document

Distribute the exact component and an inspected declaration together. The declaration identifies the publisher, application, release, component digest, WIT package and world, state format, required and optional features, and offered action/schema pairs. Bind those declarations to the release during inspection. Packaging and signing formats remain experimental. A matching name is insufficient to select a release.

1. Apply installation policy. Verify the release and actual component interface before supplying document data. Require the exact `tn:host-trial@0.9.0` package and `sandbox` world. Reject extra imports, incompatible state or unknown required features. Explicitly review a change of release or expansion of access.
2. Every implementation supports the core turn and controls. Define `available` as the intersection of declared features and supported features. `intents` enables requests to choose or invoke another handler. `text` enables reading or saving a plain-text service resource. An editor may offer an action without itself calling another app. Missing optional features leave the core usable. Hosts need no network, credentials or filesystem access for a calculation.
3. Decide authority again at use. Feature support answers “Can this host perform the operation?” Permission answers “May this instance perform it on this item now?” A compatible host can decline. A host unable to enforce a required restriction refuses to launch the component.

Keep the core interface usable when adding features. A new variant in an existing WIT type changes the binding even if a guest never selects that variant. Give an incompatible world its own version. A host that also implements the original world can continue to run the unchanged editor. An application that needs the new world declares that requirement explicitly.

### Release declarations and navigation

The [Notes declaration](../../applications/guest-kit/fixtures/notes.json) names the release and state version. The arrays `features` and `optional` list required and optional capabilities. Each `offers` tuple gives a lower-case verb, input schema and result schema. A null position means no item. The [test package](../../experiments/local-applications/desktop_packages.py) contains a 64-byte Ed25519 signature, a little-endian 32-bit declaration length, the exact JSON bytes without a trailing newline, then the component. The signature covers `tn-local-fixture-v1`, a zero byte and the declaration. Check the component length and SHA-256 against the signed values and the entire declaration against local inspection policy.

The [Linux inventory](../../applications/tn-app/linux/#release-admission) binds the entire signed package to an installation role. Discovery and selection read the declarations locally. The worker independently checks the exact bytes before compilation. Changing an offer or the state format changes the approved package even if the component stays identical. See the [editor replacement](../applications/portable-guest.md#install-another-editor).

For `navigation`, open with participant-selected shortcuts, each a distinct ID and a single-line label. Use an empty list for other applications. The trial supplies places first and the selected place's sections next. On a place change focus the first section when present. A button can propose `navigate(id)` for a supplied shortcut. The shortcut ID belongs to this instance and context. The button ID belongs to this frame. Acknowledgement carries no destination data. An optional `overview` request requires its own decision. The terminal host can display a simulated count itself. No library rows go to Home. Navigation and active page receive separate state, focus and events. See [ADR 0059](../decisions/0059-desktop-navigation.md).

The terminal trial limits an accepted frame to 16 KiB of state and 64 controls, each with at most 4096 bytes of display text. The host bounds an edit to 4000 bytes. Worker limits apply independently. A worker loss leaves the last validated private state available within this process.

## One turn

The world exports `application.step(state, event)`. The component has no ambient imports. The host may instantiate it afresh for every call. The component must put state needed on the next turn in the returned bytes.

| Event | Host obligation | Allowed response |
| --- | --- | --- |
| `open` | Start a fresh instance with empty or compatible private state, available features and an optional authorized invocation. | Initial frame, no effect. |
| `change(id, value)` | Deliver the whole committed text of a current field. | Updated frame, no effect. |
| `activate(id)` | Deliver one deliberate activation of a current button. | Updated frame and at most one proposed effect. |
| `reply` | Complete the one outstanding request once, for the initiating instance. | Updated frame, no effect. |

Render an ordered sequence of labels, text fields and buttons. The guest supplies distinct control IDs within each frame. The host binds the displayed controls to a private instance and frame generation. Reject input for old generations, unknown IDs and mismatched control kinds. Changing terminal size or rotating a phone lays out the last frame again without activating anything. Only the focused guest receives editing events. The host owns confirmation input, identity selection, emergency exit and recovery.

Bound execution and validate the entire frame before accepting its state or considering an effect. Treat labels and errors as text. Reject malformed frames, duplicate IDs, excessive output and effects on the wrong event. Preserve the last accepted state on a trap, invalid frame or guest error. End that invocation and expire its tokens and approvals. An accepted frame can update private state. It says nothing about the outcome of a service write.

## What can leave the sandbox

A token is a host-local reference scoped to a live instance, context and exact service revision. Check the host's binding and authority on every use, including the schema. Serialized state cannot revive a token. Keep paths, raw credentials, native object references and the identities of unchosen candidates outside the component.

The schema names the desired representation. Use `text/plain` for UTF-8 text. A service adapter maps it to a supported resource schema and preserves the exact revision. The application cannot assign a different type to an existing token.

| Effect | Input and result |
| --- | --- |
| `invoke(pick)` | No input. The host picker returns one chosen item of the requested schema. |
| `invoke(create)` | No input. The chosen handler can return one newly accepted item of that schema. |
| `invoke(edit)` | One existing item of the stated schema. Return one accepted item of the same type. Saving a replacement requires separate approval and the expected previous revision. |
| `invoke(view)` | One existing item of the stated schema. Completion carries no item. |
| `read-text` | Request the contents of one authorized plain-text revision. Return `content` only for this request or a separately negotiated operation with a text result. |
| `save-text` | Request a new plain-text item or a conditional update to `previous`. Only service acceptance permits `completed` with a fresh reference. |
| `finish` | Offer the expected result to the waiting caller and close the handler. A standalone app may finish without an item. No reply goes to the closing instance. |

For an invocation, `scope` requests the callee's maximum access to the input, or the caller's requested access to the chosen or created result when there is no input. A reference identifies an item. Read permits requesting its contents. Revise permits requesting a conditional update in addition to a read. The host may refuse any operation. An edit result returns as a reference for independent authorization. Even a reference can disclose a relationship. Check the intended disclosure before returning it.

The host resolves the [intent](../trust-network-desktop.md#teach-the-system-a-verb) locally. A picker can be host-provided. For a guest handler, suspend the caller, allocate a private invocation ID and issue the handler its own input token if needed. A handler never receives the caller's token. Check the handler's proposed result against the pending action and an accepted service revision. On success issue a fresh reference to the caller under its own policy. Keep [private drafts](../decisions/0034-sandbox-storage.md) in their originating sandbox.

For example, Publisher sends `invoke(create, no input, text/plain, read)`. Notes opens with that request. The author types, activates Save and approves the proposed write. Notes gets token 41 for the accepted revision. The author activates Return and Notes proposes `finish(41)`. The host checks that 41 names the result of this invocation and that Publisher may receive it. Publisher gets its own token, say 86. A later `read-text(86)` still requires Publisher's authority. The numbers illustrate one run and have no meaning on another host.

### Failure and interruption

| Reply | Observable result |
| --- | --- |
| `unavailable` | The host lacks the feature, compatible handler or required service. |
| `denied` | The participant, policy or service declined access. |
| `cancelled` | The chooser or handler closed without a result. |
| `conflict` | The expected revision no longer matches. Preserve the draft. |
| `failed` | The operation is known to have failed. |
| `indeterminate` | A dispatched operation may have succeeded. Reconcile before offering another attempt. |

Suspend input to the waiting caller. On Back or handler loss, end the local invocation and deliver one cancellation or failure if the caller is still live. On caller loss, persona change or context replacement, discard late replies. Record unresolved writes separately before ending a session. Never replay an effect just because the host restarted. Previously accepted writes survive cancellation.

### Optional library and publication operations

A `library` activation can ask for `list-items`. Return only approved labels and references in `entries`. Replacing the list expires references issued for the old list. A host picker returns just one item. The guest cannot enumerate the library through a pick.

The `editions` feature accepts a typed selection of entries, each with named references. Resolve selected tokens against the caller's context. Accept canonical addresses on the selected network. Following drops the revision pin on the reference. An attached signed review retains its exact target. Preview the complete normalized document, network, author, destination, expected revision, audience and digest of the proposed record. Ask separately before linking another subject. Any change invalidates approval. Journal the signed record before submission and compare it with independent IDS evidence after interruption. A stream requires acceptance of the same payload. A signature alone cannot establish acceptance.

Placement lookup and disclosure are distinct decisions. Bind disclosure to the verified assignment. Release or restoration names an exact edition and the prior public sequence. Suspension names the stable address and prior sequence. Seeding sends verified evidence to one chosen Directory. Reviewing signs a statement about one verified target. None of these operations grants access to referenced files. A curator signs a separate selection.

The `reading` feature separates direct access, public lookup, private subscriptions and reading marks, saved copies and extraction. Before refresh, authorize opening the private follow, then show the resolved source and provider or Directory, freshness limit and proposed private update. Preserve checkpoints on a move even if withdrawal leaves no current document. Group open references locally. Opening a selection neither fetches its targets nor launches code. Verify historical evidence locally and require fresh approval to export plaintext to a host-selected destination.

For an individual [work](../decisions/0068-individual-works.md), accept inline text, a selected note or file token, or a request to flatten a selected photograph. The destination, entry ID and reference name identify the work. Check its own expected revision. The optional prior public sequence on inline text requests a second decision after acceptance. Return a `work` reply with the exact address and outcome even when the author declines this second decision. The Linux host accepts `tn-works` on the placement disclosure request to select the participant's work collection.

Reading an edition can return `edition` with text and up to eight named choices. Resolve `open-reference` only against the verified parent and the current page's choice IDs. Replace the IDs when paging. Check the target independently and review the action before delivery. `return-to-list` shows the most recently opened document without refreshing it. Saved work playback checks the historical proof and local blocks. A known public work can also be opened by address. Treat Markdown as passive text, keep media decoding in the restricted worker and allow plaintext export only to a new host-selected file.

For a named Files share, use a host-selected private link independently of the cited address. Match network, item, schema and any exact revision. Verify the share and each original author before returning titles. Require another approval and recheck the exact share and grant before fetching a member. Keep keys and transferable credentials outside the guest. A private library entry or matching filename is insufficient.

Other replies include bounded `content` or a refusal. The Linux host keeps up to eight opened editions per instance and pages the last result. A page request returns only already disclosed text. Closing the instance drops these pages, review and selected tokens. A durable draft may remember field values and expired slots. Reopening the draft cannot restore their authority. See the [agent decision](../decisions/0063-publication-access.md).

### Optional images, prices and orders

With `images` a handler may propose `select`. The host chooses the source and approves disclosure of dimensions and an optional prior recipe to that instance. Keep the original bytes, metadata and file names in the host. `preview` takes a zero-based rectangle. Require positive extents, check both against the remaining space from the origin and render the preview in the host. Approve a preview before accepting a separate save or export request. `save-recipe` additionally requires `recipes`. Reject competing changes. Bind the saved rectangle to the exact original and the current profile. `export-rendition` writes only the selected pixels and dimensions to a new destination. Recheck the original before either write. Discard the selection at close.

With `prices`, a part number can request a price from a selected local publication. Verify the signed catalog, show its publisher, revision and inclusive start and exclusive end and ask before releasing the quote. Require explicit acceptance outside the validity window. The reply contains the part, unit price, dates, revision and digest. Keep an edited manual price distinct from a signed quote.

With `orders`, authorize each stock check, single-unit reservation, cancellation and purchase independently. Resolve supplier, payer, actual terms and outstanding reservation in the host. Show the exact instruction before signing. Reconciliation checks the existing operation without new dispatch. A stock reply carries the part and available count in that order. Never show a count against a different part. A pending or inconclusive operation blocks another order. See the [local journal rules](../decisions/0064-parts-orders.md). Without either feature a guest can still calculate locally.

### Optional sealed files

The `files` feature permits a request to browse accepted private file references or open an approved library, saved downloads or a selected link. The `organize` feature adds setup, import, private saves, retention and share management. A host must check the declared operation, current page, mode, live instance and selected row. The [Linux adapter](../../applications/tn-app/src/desktop/files/mod.rs) supplies at most twelve rows per file page. It replaces the tokens with each page. A `tn/file-row` identifies a temporary selection within that page. A `tn/sealed-file` resolves to an exact accepted IDS description. Only the latter can travel through a file picker or view invocation.

Ask before returning a selection to a caller. A viewer receives a fresh token scoped to the invocation. Independently check the current description against the selected revision and approve the read before using any cached blocks. Offline mode uses an existing private authorization and labels the saved revision. The guest receives labels and opaque references. Paths, supplier choices, approval answers, reader grants, keys, plaintext and decoder inputs stay in trusted services. See [desktop file access](../decisions/0061-desktop-file-access.md).

### Optional presentation and jobs

A guest with `recordings` can request a list of approved recordings. Return `entries` with bounded labels and instance-local `video/webm` tokens after consent. A new list replaces the previous bindings. Resolve each token against the same immutable selection when the guest proposes playback. Inspecting a list must leave the movie data and private membership share unread. For a metered source the host offers play, quote, admission, status and reconciliation after a presentation proposal. Only the participant can choose an operation. The host can return an approved summary as `content`. The guest never receives a supplier list, price-setting authority, membership pass or reconciliation evidence. The [live adapter](../decisions/0062-screening-approval.md) asks for disclosure and spending separately. A new supplier selection invalidates the original approval.

A current `present` request names one chosen item. A successful reply starts a host session dependent on the requesting instance. A surface can leave the screen while its instance lives. Termination stops dependent playback and invalidates outstanding requests. The Linux desktop uses a separate decoder for trusted local films, verified cached editions, live screenings and sealed recordings. The host owns device readiness and playback controls. Seeking closes the old presenter before opening the same revision at a new position. A `start-job` request uses the separately advertised `jobs` feature. Approval lets the test provider accept one time-limited operation. Activity queries the provider under the original context. A closed view has no power to cancel an accepted job. A disconnected provider leaves the outcome unknown. Hosts lacking either feature refuse that proposal without dispatch.

## A small compatibility test

Start with the same inspected editor component, empty state, a test service and identical policy. Give two host authors the WIT, declaration, event trace and expected observations. Compare semantic events, accepted state, exact service revisions and operation counts. Ignore local token values, pixels and key bindings.

1. Open with optional `text` available. The editor returns field 7 and Save button 9. Change field 7 to “Friday at six”. Resize or redraw twice. Expect no write and no activation.
2. Activate 9. The editor proposes `save-text` with no previous item. Decline. Deliver `refused(denied)` once. The field still contains the draft. The service has seen zero writes.
3. Activate the current Save button again and approve. Accept revision 1. Deliver `completed` with a token for that revision. Replay the old activation and late reply. The service still has one write.
4. Repeat without optional `text`. The editor can keep a private draft. An attempted save receives `unavailable`. Mark the feature required instead and verify rejection before any state reaches the guest.
5. Invoke the editor from a composer. Cancel once, then save and finish. Refuse the composer's read. The saved item exists and the composer has no contents. Repeat with a persona change before return. The new persona receives no result.
6. Lose the reply after a service accepts a write. Restart. Reconcile the first write before retrying. Feed an invalid frame and a stale token in separate trials. Neither can cause an additional write.

Report the exact interface version and features that passed. A host claiming only the core must pass core turns and unsupported-feature cases. A host claiming an extension must exercise its successful and refused operations. Compare the [synthetic cases](../../applications/guest-kit/compat/cases.json) on independent hosts. Report the process boundary and engine separately from agreement on results.

### Reproduce the comparison

Use the [two-host commands](../../experiments/local-applications/README.md#compare-two-hosts) and [bundle guide](../../applications/guest-kit/compat/README.md). The terminal and headless implementations exercise creation, return and read with the same two releases. Both give the caller a new reference after an accepted write. Refusing a subsequent read leaves the service with one accepted write and zero content reads. The terminal helper also exercises denial before dispatch, worker loss, expired controls and conditional edits. The headless host is a synthetic policy harness for the caller and editor only. Both use Wasmtime. Only the Linux worker installs a separate OS filter. Neither test claims a browser or phone execution boundary.
