# Implementing a compatible application host

**Portable host specification · tn:host@1.0.0 · pre-release**

[Desktop design](../design/trust-network-desktop.md) · [Host decision](../decisions/0058-portable-host-interface.md) · [WIT source](../../guest-kit/wit-host/host.wit) · [Guest tutorial](../applications/portable-guest.md) · [Compatibility cases](../../guest-kit/compat/cases.json)

Imagine writing Notes once. On the train I open it in an Android host, on my laptop in an Electron host and over a terminal connection in a line interface. I want **Save** to mean the same thing in all three places. If I save an invitation on the train, the laptop can request the accepted revision through my library. My unfinished drafts and the phone's approvals stay on the phone.

A **host** is the program I trust to run components, present their views and enforce the limits of each sandbox. A **guest** is one of those components, including Home. Anyone should be able to implement either end from the contract. A new host can choose its own engine, language, presentation, storage and service adapters. It must earn the participant's trust separately.

The Linux [Application Host](../applications/tn-app.md) supports line, terminal and GTK presentations. The [independent builds](../decisions/0087-application-builds.md) let an operator install the host before selecting any applications. [Player and Screenings](../../applications/shared/player.rs) use the same controls and scoped references as the other portable applications. The interface below is the pre-release contract for portable applications. The [Linux sandbox](../decisions/0060-application-sandbox.md) specifies how the reference installation isolates execution and decoding. The [restricted desktop](../applications/tn-app.md#install-the-restricted-desktop-fixtures) implements core controls and navigation.

## What an implementation agrees to

The [WebAssembly Interface Types definition](../../guest-kit/wit-host/host.wit) specifies the calls and data. This document specifies their meaning. The core supports a text editor and a caller that needs a saved item. The version also defines typed optional proposals for navigation, application management, library access, publications, files, presentation, jobs, image editing, prices and orders. An implementation advertises only operations it can handle.

| Shared contract | Host choice |
| --- | --- |
| Identity of the admitted release, exact interface version, required and optional features, requested operations, state format | Installation, publisher policy, runtime and update mechanism |
| Ordered controls, semantic events, one turn at a time, one pending request per instance | Terminal commands, native widgets, touch, focus and visual layout |
| Action, input revision, requested access, expected result and refusal | Handler ranking, available applications, grant duration and stricter local policy |
| Private state boundaries, cancellation, recovery and the meaning of a successful save | Where to store state, process boundaries, scheduling and local resource ceilings |

### Before opening a document

Use the [signed release protocol](../protocols/application-releases.md) for packaging, recognition, delivery and verification. Identify an application by network and subject GUID, and a release by the digest of the complete signed bundle. Bind the inspection, launch decision and worker input to that release. A display name can match several applications.

1. Apply installation policy. Verify the release and actual component interface before supplying document data. Require the exact `tn:host@1.0.0` package and `sandbox` world. Require no imports and the single export `tn:host/application@1.0.0`. Reject incompatible state and unsupported required features or operations. Review any expansion of access.
2. Every implementation supports the core turn and controls. Define `available` as the intersection of declared features and supported features. `intents` enables requests to choose or invoke another handler. `text` enables reading or saving a plain-text service resource. An editor may offer an action without itself calling another app. Missing optional features leave the core usable. Hosts need no network, credentials or filesystem access for a calculation.
3. Decide authority again at use. Feature support answers “Can this host perform the operation?” Permission answers “May this instance perform it on this item now?” A compatible host can decline. A host unable to enforce a required restriction refuses to launch the component.

Keep the core interface usable when adding features. A new variant in an existing WIT type changes the binding even if a guest never selects that variant. Give an incompatible world its own version. A host that also implements the original world can continue to run the unchanged editor. An application that needs the new world declares that requirement explicitly.

### Local resource decisions

A release in this version needs no resource declaration. The host checks whether it can support the complete required turn before passing private state or document references. Recheck the selected release on update or rollback. A local shortage can prevent launch or lead to an ordinary refusal of an optional operation. Offer only features the host can supply. A small text host can run a core form and decline an incompatible workload.

The guest receives no scheduling event, resource handle or other application's observations. Changing focus, returning capacity and retrying admission cannot supply a service activation. Keep worker fuel, time slices, battery state, queue limits and enforcement behind the host. The [Linux policy](../decisions/0104-desktop-budgets.md) uses the existing turn and refusal outcomes.

### Release declarations and navigation

The [Notes declaration](../../applications/fixtures/notes.json) names the release and state version. Its offers describe which calls the editor can handle. They give no access to any item. Check both the required features and the required operations before offering a handler. Changing an offer or a request changes the release even when the component stays identical. See the [editor replacement](../applications/portable-guest.md#install-another-editor).

For `navigation`, open with participant-selected shortcuts, each a distinct ID and a single-line label. Use an empty list for other applications. The desktop supplies places first and the selected place's sections next. On a place change focus the first section when present. Pair each navigation button with a supplied shortcut using `binding.navigate((button, shortcut))`. Accept `navigate(id)` only when the activated button was bound to that exact live shortcut in the displayed frame. An overview button has no navigation binding. The shortcut ID belongs to this instance and context. The button ID belongs to this frame. Acknowledgement carries no destination data. An optional `overview` request requires its own decision. The terminal host can display a simulated count itself. No library rows go to Home. Navigation and active page receive separate state, focus and events. See [ADR 0059](../decisions/0059-desktop-navigation.md).

### Private channel references

The [channel adapter](../../runtime/tn-app/src/desktop/channels.rs) uses the existing `intents` feature and four signed pairs. Use `list-channels, profile` for a Pick request on `tn/channel/1`. A returned reference can invoke the chooser through View with Reference access. A selected handler's View with Read access requires `view-channel, selected`. The host returns entries with live references. Only `tn/channel-view/1` can request the associated local view actions. A `tn/channel-file/1` reference requires `save-channel-file, selected`.

For `post-channel, selected`, use a SaveText proposal with a host-issued `tn/channel-draft/1` reference or a View request on the host's `tn/channel-write/1` retry, retirement or withdrawal reference. An ordinary text or public feed permission cannot satisfy any of these operations. A participant-selected photo gives the host a separate one-use draft action for a new post. The guest can supply the caption. The host selects and rechecks the file, keeping its path and bytes private from the guest. Refreshing replaces the action set. Each host approval is bound to that invocation. See [the walkthrough](../applications/channels.md).

### Signed text permissions

A release declaring `text`, `library` or [`applications`](#application-management), even as an optional feature, must include `permissions`. The [read-only editor](../../applications/fixtures/notes-readonly.json) has the same code and offers as Notes. Its signed request is smaller.

```json
{
  "permissions": {
    "profile": "application-runtime/1",
    "required": [],
    "optional": [["read-text", "selected"]]
  }
}
```

Each pair names one operation and its only supported scope. The [profile registry](../../crates/trust-protocol/src/profiles.rs) calls the selected revision a `Selection`. Only the host can supply the concrete binding. The [Linux notes adapter](../../runtime/tn-app/src/desktop/work.rs) uses the current persona's `notes` collection and inline `personal/note/1` records.

| Signed pair | Runtime operation and proposal | Host binding and result | Live adapter dependencies |
| --- | --- | --- | --- |
| `read-snapshot`, `snapshot` | Query `ReadSnapshot` from `read-text` on a local snapshot | Supply only the authorized text projection. | None. The offline fixture uses one host-issued token. |
| `read-text`, `selected` | Query `ReadText` from `read-text` | One live text token. Verify its exact revision before delivering UTF-8. | IDS `Read` on that item. |
| `create-text`, `collection` | Command `CreateText` from `save-text` without a predecessor | Host chooses a fresh item in the authorized collection. Return its accepted revision. | Validate the new inline record, sign it and request IDS `Submit` on that item. |
| `revise-text`, `selected` | Command `ReviseText` from `save-text` with a predecessor | Match the invocation's original or last accepted revision. A standalone library editor can also revise the last revision it successfully read. Return the next accepted revision. | Use IDS `Read` to verify the predecessor. Sign the next record and request IDS `Submit`. This internal read confers no right to deliver the original to the editor. |
| `list-items`, `collection` | Query `ListItems` from `list-items` | One approved collection. Deliver labels and fresh references. | IDS `List`, possibly in pages. The host verifies the records before constructing the list. |
| `return-reference`, `result` | Command `ReturnReference` from `finish` with a text item | One accepted result matching the waiting invocation. Issue a fresh token for its caller. | Local check and handoff. No introduction or record signature. |

Use the `library` feature for `list-items` and `text` for the other five operations in this table. A release can declare only one of `read-text` and `read-snapshot` because both use the same WIT binding. Reject a missing feature declaration, repeated feature or operation across either list, unsupported profile version, unknown field, unknown operation or mismatched scope at inspection. An unrecognized operation is invalid even in `optional`. Empty operation lists request no authority under this profile.

Before opening the guest, check that the host implements every required operation and its feature. Required support still leaves the participant free to refuse a particular save. A known optional operation that the installation lacks gives `unavailable` on use. The WIT `available` field still reports features. A well-formed proposal outside the signed request gives `denied` before a prompt, signature or service call. Deliver the refusal once so the editor can keep its draft. The [runtime](../../crates/trust-app-runtime/src/lib.rs) checks the validated proposal against the admitted package and the live token table. The trusted host must still resolve the resource and check current policy, context and intended recipient.

For a live operation involving the IDS, account for the [agent task](../../src/agent/task.rs) and the [lookup and introductions](../../crates/trust-client/src/routing.rs). The host requests `StartReadTask` for a read or list, or `StartEditTask` bound to the proposed record for a save. It activates the task with `ActivateTask` and uses `CheckPersona` to check that the context still holds. Each `OpenCircuit` needs `SignIntroduction`. Resolve just the selected collection at the identity resolution service (IRS) with `ResolveCollection`, verify its assignment, then open the assigned IDS with the operations in the table. These [adapter limits](../../runtime/tn-app/src/desktop/permissions.rs) keep the addresses, channels and credentials in the host.

Only a write needs `SignRecord`. Journal the signed instruction before submission. The host's separate recovery action repeats discovery, checks the original destination and reads the target to verify acceptance. Ordinary reads and writes follow the current verified assignment. The synthetic adapters use local test data.

The [Linux host rules](../decisions/0079-participant-rules.md) can answer a routine read or revision request for a specific item and provider. The participant can also [remember access to the notes collection](../decisions/0101-notes-access.md) for one editor release, network, persona and IDS credential. The read rule covers listing and reading. The write rule covers creation and revision. Record the decision separately from the verified service result. A block takes precedence over asking and allowing. Recheck the live decision before delivery. Clearing a local rule, closing a guest and withdrawing a service grant have different effects. A response that the host withheld might still have disclosed a target to the service.

The table covers direct text and library proposals. Other features, including handler invocation, remain coarse. For example, a host picker can list notes while choosing one result. The caller receives only its selection. Check the picker and any invoked editor independently. A guest cannot use the declaration above to open a connection or sign an arbitrary record.

### Application management

The optional `applications` feature adds the `manage(application-request)` effect. The [inventory consent fixture](../../tests/fixtures/applications/inventory.rs) exercises it separately from the host workspace. Only an activation can propose a request.

| Signed pair | WIT proposal | Host decision and reply |
| --- | --- | --- |
| `list-applications`, `profile` | `manage(show(view))` for `installed`, `updates`, `permissions` or `storage` | Ask before disclosing each list for this profile and persona. Return `entries` with labels and temporary items. The updates view reads stored results. |
| `review-application`, `selected` | `manage(inspect(item))` | Match the item against the current instance's last list. For a continuation return `entries` for the next page of the same approved snapshot. For a release acknowledge with `completed(none)` and present the host's own controls. A stale selection gives `conflict`. |
| `review-application`, `selected` | `manage(open-link(string))` | Check the selected network and address. Ask before an online release lookup or a local publication subscription. Return `completed(none)` on successful handoff. |

An inventory can reveal private interests. Keep the underlying report, approval token and actions in the host. Give the guest only the approved labels and fresh opaque tokens with schema `tn/application-release/1`. Never send private drafts or another persona's rules. Expire the entire list on the next request, closure or context change. Denial gives `denied`. A handoff permits no installation, launch or permission change by itself.

The [Linux adapter](../../runtime/tn-app/src/desktop/management/controls.rs) sends at most ten rows with a combined 1,152 label bytes, plus a More continuation. The host retains the remaining rows until the next selection or replacement. System Manager uses the same trusted reviews directly. Opening its Installed list discloses nothing to a guest. The independent comparison host exercises a smaller feature set without application management.

### Private management views

An application with `applications` can request a trusted view through `invoke`. This use of the intent record is separate from the `intents` feature for invoking another handler. A guest with an empty operation list can request System Manager without gaining inventory or release access. Use View, no input, Reference scope and one exact schema from the table. A host can return `refused(unavailable)`. The [Linux desktop](../../runtime/tn-app/src/desktop/managers.rs) reserves the `tn/desktop/` prefix. It refuses unexpected input or access and never consults a handler preference for these schemas. A fresh activation is required.

| Schema | Host destination |
| --- | --- |
| `tn/desktop/running/1` | System Manager → Applications → Running |
| `tn/desktop/limits/1` | System Manager → Applications → App limits |
| `tn/desktop/usage/1` | Service activity attributed to application releases in this session |
| `tn/desktop/connection/1` | Selected attachment |
| `tn/desktop/providers/1` | Network → Providers |
| `tn/desktop/activity/1` | Observed application traffic |
| `tn/desktop/compute/1` | Network → Compute |
| `tn/desktop/networks/1` | Trusted network chooser |

The host filters Service usage by network and persona, excluding host operations and events without an identified app release. The participant can narrow the view to a release or page. Network → Traffic includes unassigned calls separately. The network views retain connection settings, service choices and delivery terms.

The result `completed(none)` acknowledges navigation. The host supplies all subsequent controls, keeps private observations out of replies and checks page identity, context, generation and release before acting. The guest cannot name a worker, select another attachment or supply approval. [ADR 0105](../decisions/0105-manager-views.md) defines the disclosure boundary. [ADR 0108](../decisions/0108-system-manager.md) assigns the workspace to the host.

### Admission and offline launch on Linux

The [operator inventory](../../runtime/tn-app/linux/#release-admission) binds each locally supplied package to a role in `admissions.json`. Participant releases have a separate reviewed-input policy. The operator uses `tn-app releases review FILE SHA256` and `tn-app releases unreview SHA256` to maintain `participant-reviews.json`. Multiple versions and signers can share a title. Approval applies to one complete digest. These commands neither install the release for a participant nor waive the [third-party review criteria](../../plans/local-applications.md#safety-criteria-before-running-third-party-bundles).

The [worker](../../runtime/tn-app/linux/worker/src/main.rs) reads its own policy file beside the executable, rejects a symbolic link, a writable file, a different owner or more than 32 KiB, then closes the file. Under confinement it independently checks the inventory and package before compilation. The host cannot supply a replacement policy over the worker channel.

1. **Inspect.** Show the verified identity, signer, record publisher, version, digest, compatibility, requested permissions and any changes in trusted controls. Render author Markdown passively. Inspection starts no worker. A [pending decision](../../runtime/tn-app/src/desktop/management.rs) lasts at most 300 seconds and binds the context, supplier selection, exact public revision, bundle digest and local selection. Consume it once. Recheck the online proof, delivery, policy and context before use.
2. **Run once.** Use fresh temporary state and one live instance. Discard the draft, references and temporary approvals on close. A service write approved during the run can outlive it.
3. **Install.** Check the actual interface in a restricted worker without sending a guest turn. Pin the complete verified package, historical evidence and delivery material locally before changing the profile selection. A local pin gives no supplier permission. Opening offline rechecks the saved evidence, package and current operator policy, even after ordinary cache eviction.
4. **Update.** Switch between sessions. Keep one previous selection and its drafts. Transfer state only across verified continuity with a matching format and approval. A separate automatic activation rule can cover compatible successors within its original context and supplier. New offers, expanded requests or newly required features need review. Keep remembered access and blocks within their original scope. Rollback swaps the retained selections and disables automatic activation.
5. **Offload or delete.** Offloading releases both local package pins and disables automatic activation. Retain the selected digest and drafts for restoration. Deletion covers the profile's personas, including drafts, local application rules and defaults. Independent subscriptions, accepted service documents and evidence for pending service writes have their own lifetimes.

The [installation store](../../runtime/tn-app/src/desktop/installed.rs) separates each application's drafts by profile, network and persona. Each active copy allows up to 256 drafts per context and 16 KiB per draft. Only the selected copy can supply active state. Never restore a saved reference as live authority.

### Offline snapshot fixture

The [Observe package](../../applications/fixtures/observe.json) reuses the Notes component and requires only `read-snapshot`. After separate approval, `tn-app releases preview-snapshot FILE NETWORK SUBJECT REPORT` reads a [private local report](../applications/tn-app.md#review-a-saved-desktop-session). The [preview adapter](../../runtime/tn-app/src/desktop/sandbox/snapshot.rs) selects desktop Notes save outcomes for that network and subject. Omitting all three report arguments uses synthetic activity.

The guest receives one local text reference. The host answers its first read with lines such as `Notes Save Acknowledged`, expires the token and checks the rendered field. An empty selection or more than 1,024 bytes of outcome text stops the preview. A repeated read and a save both receive `denied`. No log, inventory, query interface, signing handle, service channel, persistent output or application call is available to the guest. Ordinary text adapters and the independent comparison host lack snapshot support.

The [installation exercise](../../tests/application-runtime/releases.py) uses the synthetic input. The [Notes exercise](../../tests/application-runtime/notes.py) stops the operator and agent and reads a saved session. Both approve the package only in a disposable installation. Run `apps releases notes` through the [IPC launcher](../../tests/sandbox/README.md#check-local-applications).

## One turn

The world exports `application.step(state, event)`. The component has no ambient imports. The host may instantiate it afresh for every call. The component must put state needed on the next turn in the returned bytes.

| Event | Host obligation | Allowed response |
| --- | --- | --- |
| `open` | Start a fresh instance with empty or compatible private state, available features and an optional authorized invocation. | Initial frame, no effect. |
| `change(id, value)` | Deliver the whole committed value of a current `text-field` or `multiline` control. | Updated frame, no effect. |
| `activate(id)` | Deliver one deliberate activation of a current button. | Updated frame and at most one proposed effect. |
| `reply` | Complete the one outstanding request once, for the initiating instance. | Updated frame, no effect. |

An optional signed `list_on_open` names a button by its unsigned 32-bit ID and requires an explicit collection `list-items` declaration. After a direct launch the host may issue one activation of that visible button under a [remembered grant](../decisions/0103-list-on-open.md). Require empty editable fields and refuse any proposal except `list-items`. Skip this step for temporary runs, previews, invocations and imported forms. A host that omits it can still display the button.

Bind the displayed controls to a private instance and frame generation. Reject input for old generations, unknown IDs and mismatched control kinds. While a proposal is pending, deliver only its reply. Changing terminal size, theme or orientation lays out the last frame again without activating anything. Only the focused guest receives editing events. The host owns confirmation input, identity selection, emergency exit and recovery.

Bound execution and validate the entire frame before accepting its state or considering an effect. Treat labels and errors as text. Reject malformed frames, duplicate IDs, excessive output and effects on the wrong event. Preserve the last accepted state on a trap, invalid frame or guest error. End that invocation and expire its tokens and approvals. An accepted frame can update private state. It says nothing about the outcome of a service write.

### Views and limits

The guest supplies a flat list in reading order. The host chooses the layout, widgets, styling and accessible presentation. Keep the guest's text separate from the host's verified facts and protected review controls. See [ADR 0082](../decisions/0082-application-views.md).

| Control | Meaning and input |
| --- | --- |
| `label`, `heading`, `status` | Explanatory text, a title or an application message. No control ID. |
| `group` | A labeled section, list, set of details or public feed composer. No control ID. |
| `text-field`, `multiline` | An editable field with an ID, label and value. Preserve line breaks in multiline content. |
| `button` | An action with an ID and caption. Only this kind accepts `activate`. |
| `address` | A read-only field with an ID, label and one intact value. Its value must contain one or more ASCII bytes from 0x21 through 0x7e. Neither `activate` nor `change` is valid for this ID. |

A group covers the next `count` records, including nested group headers and their contents. Require a positive count and at most eight levels of groups. Each range must fit in its parent and the frame. For example, [Publisher](../../applications/publisher/src/editions.rs) groups its audience label, draft and publish button with count 3. The button to show the feed link follows that group. Layout rows and wrapping never count as controls.

The frame also carries a list of [bindings](../decisions/0084-presentation-bindings.md), at most one per button. Verify each button and its target against the displayed controls. A binding can describe navigation or a public post. A bound activation can return no proposal. If it proposes an effect, check it against the binding from the previous frame before installing the new state. Reject an unrelated effect, an unsupported binding or an unbound navigation request. The independent comparison host supports public posts with synthetic replies and declines navigation.

Both reference hosts allow at most 16 KiB of state, 64 control records and 32 KiB of display text per frame. Count UTF-8 bytes, up to 4,096 per string. For each field, including an address, check the label and value separately. Count both plus two separator bytes against the frame limit. For a group count its label. Require distinct IDs across all fields and buttons. A `change` value can contain at most 4,000 bytes. The [runtime validator](../../crates/trust-app-runtime/src/view.rs) and [independent host](../../tests/architecture/compat/src/presentation.rs) check the whole view. The Linux worker also bounds [result lifting](../../runtime/tn-app/linux/worker/src/component.rs) and [encoded messages](../../runtime/tn-app/linux/worker/src/main.rs) independently.

The host may wrap an address for display. An explicit copy takes the original value from the current view. It sends no event to the guest. Pasting into an editable field is a separate change. Neither step should open a connection or authorize a lookup. A guest-supplied address establishes no identity or permission.

### Application messages

The frame carries caption references in `messages`. Specify one zero-based control index, stable application key and a list of named values per reference. Each index may occur once. Replace only that record's caption. Keep the field value, group kind, ID and action intact. Never target the protected public group or its children. Both hosts check the raw frame, install and check protected wording, then resolve the signed defaults and check the complete view again. Include direction isolates in the byte counts. Reject invalid references. On local translation failure keep the validated default. Examples and the [translation procedure](../applications/languages.md) cover the Linux implementation.

The signed version 1 inventory has English defaults, 1–64 entries, required flags and context of 1–512 UTF-8 bytes. Keys and argument names match `[a-z][a-z0-9._-]{0,63}`. Reserve the first key segments `host` and `agent`. Examples define up to eight named types per entry, with at most one unsigned integer. Other values are literal text and unsigned Unix seconds through 9999-12-31 UTC. Each template uses every argument exactly once in braces. The optional singular form requires an integer and applies to 1. No nesting, markup or recursive expansion. See the [validator](../../crates/trust-app-runtime/src/messages.rs) for control character and size checks. The [comparison host](../../tests/architecture/compat/src/messages.rs) accepts only default constants or a single text argument. It refuses unsupported inventories before opening a document.

Linux stores up to sixteen signed selections in a bounded 1 MiB file. A pack of at most 64 KiB starts with a 64-byte Ed25519 signature over the ASCII domain `tn-language-pack-v1`, a zero byte and the remaining UTF-8 JSON bytes. The [producer](../../guest-kit/translate.py) includes app, publisher, inventory, translator, language, revision and entries. Use the inventory digest from the host export, SHA-256 of the typed compact JSON in [declaration order](../../crates/trust-app-runtime/src/messages.rs). Entry keys and forms together may occupy 32 KiB. A pack is local data. The guest receives no language event and no new handle.

### Local A2UI interchange

The [versioned form profile](../../guest-kit/compat/a2ui/README.md) specifies a closed A2UI 1.0 subset and an extended catalog for guest roles. Resolve the [capabilities](../../guest-kit/compat/a2ui/profile.json) locally before preparing private values. Keep the service contract, guest world and signed release independent. The [typed adapter](../../crates/trust-app-runtime/src/a2ui.rs) uses the same ordered controls for imported forms and guest presentation. Reconstruct each group span from its ordered descendants and retain external IDs separately from native handles.

The [Linux local producer example](../../runtime/tn-app/linux/README.md#exchange-a-local-form) supplies an isolated form to the line, terminal or GTK display. Each button emits only its declared event and bound context. A reply replaces components or values atomically. The display keeps unrelated local edits. If a producer replaces a dirty value or changes its field identity, receiving action, shortcut target, audience or feed destination, the adapter sets the draft aside privately. The embedding host can read it by key with `Form::recovered` while the local model lives. The standalone display does not persist these values or offer a restore command. An old callback cannot apply it to the replacement. The producer has no application instance or service adapter.

For signed guests, the `test-interrupt` build accepts `--a2ui-stream` in place of `--view-stream` on the **trusted** window channel. This gives the local test display access to private values and host prompts. Keep it inside a disposable installation. A guest form adds an `a2ui` member containing a complete creation message for that snapshot. Treat each snapshot as a fresh projection. Only the nested message goes to the [independent consumer](../../guest-kit/compat/a2ui/consumer.py). A returned action travels as a JSON string in `value` with outer action `a2ui` and the current ticket. Allow up to 524,288 bytes including the newline for these test form replies. Reviews and Files questions retain their own messages and limits.

Check the source, surface, event name and exact field set against the displayed projection. Deliver changed fields one at a time in reading order. Compare the new translated controls, all bindings, public explanation, instance and generation after each change. If any value differs beyond that edit, display the accepted frame and require a new choice. In [Notes](../../guest-kit/compat/a2ui/notes/README.md), the first edit adds a status. A new Save click on that frame can propose a write. Only the normal host review and service outcome determine whether it succeeds.

### Linux window channel

The test build and the [three-window lab](../../tests/netlab/README.md#open-three-gtk-windows) provide a private line-delimited JSON stream with `--view-stream`. The lab enables only this display port through `lab-window`. The installed graphical host uses dedicated pipes to its own trusted display. Keep one outstanding host frame and one reply. Treat `ticket` as an opaque unsigned 64-bit integer. Echo it exactly. Use a lossless parser. Each redraw replaces the previous ticket and all callbacks. Replies including the newline must fit in 32 KiB. If disconnected, close without approving or replaying a click.

Every ordinary view supplies `kind` (form, list or review), `mode` (Simulation, Network, Private or Offline), `context`, `instance`, `title`, `notice`, `navigating`, `theme`, `preview`, `focus`, `rows` and `controls`. Context is a string, rows a list of strings, theme a [resolved object](../applications/themes.md#make-a-local-theme) and preview a Boolean. Keep the context, host actions and reviews distinct from guest content. Show `translation_source` when present. Use `language` and `direction` for application text, `host_language` for host terms. Never interpret text as markup, code or a resource locator. Do not send anything on layout. User commands include `back`, `host`, `quit`, `language`, `theme`, `theme-save`, `theme-cancel` and `theme-reset`.

When Home and an open page can appear together, the host includes the other surface in `companion`. The outer surface has focus. The surface with `navigating` set is Home. The two surfaces share one ticket and have separate control IDs, focus positions and release identities. A replacement of either invalidates the ticket. Both surfaces belong to the trusted display. Each guest still receives only its own inputs, and only the focused form contributes to an A2UI export.

When `can_inspect` is true, send `inspect` without arguments to toggle the private [Application Inspector](../applications/managers.md#inspect-a-save). Render the optional `inspector` panel independently of the form. It supplies a title, status, tabs, active tab, tools, column labels, rows, selected key, follow flag and detail lines. Bind each tab, tool and row to its own `id`. Send `inspect-choose` with that ID and the displayed ticket. Keep the row key stable through sorting and filtering. A missing selection can mean that a bounded history dropped an event. Discard retired controls and hide the panel during protected reviews. The [inspector](../decisions/0107-application-inspector.md) carries private host data. Keep it out of guest replies and A2UI exports.

For Desktop budget, show the `budget` summary above the profiles. Only the first `action_count` rows are choices. The remaining rows are measurements and explanations.

When `workspace` is true, present System Manager in the main area. Render `sections` with the current `section`, then `destinations` and any object tabs. Their IDs use the same `inspect-choose` command. The investigated page can differ from the foreground page. Promotion carries the selected event and filters and retires any armed or visible Notes preview. Keep the preview out of navigation history.

The temporary GTK desktop includes System Manager in the trusted window’s `running` list while the workspace is open. Its `page` is null. Worker entries have numeric page IDs. Use the displayed index and ticket for `switch-page` and `close-page`. Switching to a worker hides the workspace. Returning rebuilds the controls for the saved selection. Closing the workspace leaves the worker stack intact. See [ADR 0110](../decisions/0110-system-manager-switching.md).

For a visible `live` panel GTK sends `sample` after 1.1 seconds if the ticket is still current. The host samples local workers. Explicit Refresh can also reconcile local storage. Neither command contacts a provider. Only when `link` is true, accept an application or catalog address with `application-link` in `value` (up to 4,000 UTF-8 bytes). The address opens a separate host review.

Use `selection_id` for the current position in the host's history and `parent_id` for its predecessor. Restore filters, sort and the visible row by key on Back. When `preview_ms` is present, retire temporary details after that many milliseconds or on replacement, whichever comes first. Ask for a new view with `refresh` only if the same ticket is still live.

A window that can process interim frames sets `watch` to true on ordinary responses. During slow text, publication, channel or order work with Inspect open, handle `progress` as an exclusive inspector view. Retire the previous controls. Use the new private ticket for one selection, Back, Close or an automatic refresh after 100 ms. A progress response cannot dispatch guest input or approve work. Closing the panel does not cancel the operation. File question replies keep their separate format.

A trusted window may include an unsigned `render_ns` count for the construction of widgets on its preceding foreground form. Match the current ticket before attributing that duration to a page. Keep the measurement separate from host frame preparation, service waits and worker CPU. Exclude it from guest fields and exported reports.

At `split_columns` (72 text columns) or wider, place Home beside the open page. The host suggests `home_columns` (22 columns) for Home. GTK estimates ten logical pixels per column at normal zoom. Below the threshold show only the focused surface. A resize never sends a reply. Send `nav` to switch focus. A shortcut in the adjacent Home uses `home-activate` with its button ID or `home-choose` with its zero-based row index. The host validates the selection and applies the ordinary navigation and opening sequence in one turn. A review or file question excludes both surfaces.

| Kind | Presentation and user input |
| --- | --- |
| `list` | Show ordered `rows`. Send `choose` with the zero-based row index in `id`. |
| `form` | Show `release_digest` and controls in order. Each object has a single variant key. Label, Heading and Status carry text. Group carries label, kind and count. TextField, Multiline and Address carry id, label and value. Button carries a pair of ID and text. Focus is a record index. Send `change` with field `id` and the whole committed `value` within `max_edit_bytes`. Wait for the resulting frame before allowing `activate` with a button ID. Attach `public_description` to the matching `public_draft` and highlight `public_action`. An address supports `copy` with its ID. Use the returned `copied` bytes. `paste-address` names an empty editable field. `nav` switches navigation focus. |
| `review` | Replace the guest. Present every row, starting at the beginning after reflow. Focus cancellation first. Send `deny` for `deny_label`. Enable `allow` only on a complete review with a host `allow_label`, after the participant has reached its end and had time to release the opening key. When present, `notes_choices` supplies pairs of action and caption. Apply the same review checks to those actions. Never infer a choice from wording. |
| `file` | Synchronous Files question with its own ticket and [typed choices](../../runtime/tn-app/src/desktop/files/question.rs). Reply with `answer` and the matching typed value or close. A display without this extension must decline the interaction. |

For example, a click on a button carrying ID 37 may produce `{"ticket":12,"action":"activate","id":37}`. Submission of an older ticket causes a redraw. The host validates the target and proposal and owns the service conversation. A display requires no application source, signing capability or service client.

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

The host resolves the [intent](../design/trust-network-desktop.md#teach-the-system-a-verb) locally. A picker can be host-provided. For a guest handler, suspend the caller, allocate a private invocation ID and issue the handler its own input token if needed. A handler never receives the caller's token. Check the handler's proposed result against the pending action and an accepted service revision. On success issue a fresh reference to the caller under its own policy. Keep [private drafts](../decisions/0034-sandbox-storage.md) in their originating sandbox.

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

The Linux host can display Applications, Permissions or System Manager over a live handler. These host views receive no guest input token and cannot return a result. Back from a review restores the same instance. [Opening a different guest or losing a worker](../../tests/application-runtime/notes.py) still ends the invocation.

Suspend input to the waiting caller. On Back from the handler or handler loss, end the local invocation and deliver one cancellation or failure if the caller is still live. On caller loss, persona change or context replacement, discard late replies. Record unresolved writes separately before ending a session. Never replay an effect just because the host restarted. Previously accepted writes survive cancellation.

### Optional library and publication operations

A `library` activation can ask for `list-items`. Return only approved labels and references in `entries`. The Linux text adapter can include a local first-line label for revisions this release already read or saved. It checks the exact revision digest and makes no extra reads for labels. Replacing the list expires references issued for the old list. A host picker returns just one item. The guest cannot enumerate the library through a pick.

The `editions` feature accepts a typed selection of entries, each with named references. Resolve selected tokens against the caller's context. Accept canonical addresses on the selected network. Following drops the revision pin on the reference. An attached signed review retains its exact target. Preview the complete normalized document, network, author, destination, expected revision, audience and digest of the proposed record. Ask separately before linking another subject. Any change invalidates approval. Journal the signed record before submission and compare it with independent IDS evidence after interruption. A stream requires acceptance of the same payload. A signature alone cannot establish acceptance.

Placement lookup and disclosure are distinct decisions. Bind disclosure to the verified assignment. Release or restoration names an exact edition and the prior public sequence. Suspension names the stable address and prior sequence. Seeding sends verified evidence to one chosen Directory. Reviewing signs a statement about one verified target. None of these operations grants access to referenced files. A curator signs a separate selection.

The `reading` feature separates direct access, public lookup, private follows and reading marks, saved copies and extraction. A saved follow requires manual refresh. Before refresh, authorize opening the private follow, then show the resolved source and provider or Directory, freshness limit and proposed private update. Preserve checkpoints on a move even if withdrawal leaves no current document. Group open references locally. Opening a selection neither fetches its targets nor launches code. Verify historical evidence locally and require fresh approval to export plaintext to a host-selected destination.

For an individual [work](../decisions/0068-individual-works.md), accept inline text, a selected note or file token, or a request to flatten a selected photograph. The destination, entry ID and reference name identify the work. Check its own expected revision. The optional prior public sequence on inline text requests a second decision after acceptance. Return a `work` reply with the exact address and outcome even when the author declines this second decision. The Linux host accepts `tn-works` on the placement disclosure request to select the participant's work collection.

The [Linux composer](../decisions/0083-feed-setup.md) begins with `editions.setup-feed`. Use `home` for **Personal feed** or `feed:NAME` for a named public feed. Trim a new name and allow 1–40 ASCII letters, digits, spaces, periods, hyphens and underscores, starting with a letter or digit. Reserve Personal feed in any case. The other names are case-sensitive. A matching `completed(none)` after host setup opens the draft. A refusal leaves the chooser. Switching locally needs no proposal.

At most one top-level `public-feed` group can appear anywhere in the view. It contains one label, one multiline draft and one button in any order. Pair it with one `binding.public-post` naming its action ID, draft ID and destination. In the [example](../../tests/application-runtime/publisher-composer.json) they are 20, 116 and `home`. Verify the IDs belong to these children and check the destination syntax. The [host](../../runtime/tn-app/src/desktop/publications/composer.rs) supplies the heading, audience, field label and action caption. Check the bounds again with the host wording. Associate the audience and destination with the draft for accessible output. Only activation of this button can propose posting the exact displayed text to this destination. A matching `editions.work` uses an empty entry ID, reference name `post`, expected revision zero and requested public sequence zero. The host chooses the entry ID. Reject an unsupported public action before dispatch.

Recheck the selected feed and providers. One explicit post covers saving and releasing that work and adding its exact reference to the front of the agreed public feed. Only the matching accepted revision can be released. Changed terms require a fresh review. A `work` reply completes the post. A stop can return `content` describing the remaining step so the composer keeps the text. Use `disclose("home-link")` or `disclose("feed-link:NAME")` for a separate request to show the stable address in the application.

For `editions.disclose("home-link")`, ask whether Publisher may learn the permanent address identifying this persona. On approval deliver the stable address in an `address` reply. The guest can then render an `address` control. Returning the link performs no public disclosure and grants no reader access.

Reading an edition can return `edition` with text and up to eight named choices. Resolve `open-reference` only against the verified parent and the current page's choice IDs. Replace the IDs when paging. Check the target independently and review the action before delivery. `return-to-list` shows the most recently opened document without refreshing it. Saved work playback checks the historical proof and local blocks. A known public work can also be opened by address. Treat Markdown as passive text, keep media decoding in the restricted worker and allow plaintext export only to a new host-selected file.

For a named Files share, use a host-selected private link independently of the cited address. Match network, item, schema and any exact revision. Verify the share and each original author before returning titles. Require another approval and recheck the exact share and grant before fetching a member. Keep keys and transferable credentials outside the guest. A private library entry or matching filename is insufficient.

Other replies include bounded `content` or a refusal. The Linux host keeps up to eight opened editions per instance and pages the last result. A page request returns only already disclosed text. Closing the instance drops these pages, review and selected tokens. A durable draft may remember field values and expired slots. Reopening the draft cannot restore their authority. See the [agent decision](../decisions/0063-publication-access.md).

### Optional images, prices and orders

With `images` a handler may propose `select`. The host chooses the source and approves disclosure of dimensions and an optional prior recipe to that instance. Keep the original bytes, metadata and file names in the host. `preview` takes a zero-based rectangle. Require positive extents, check both against the remaining space from the origin and render the preview in the host. Approve a preview before accepting a separate save or export request. `save-recipe` additionally requires `recipes`. Reject competing changes. Bind the saved rectangle to the exact original and the current profile. `export-rendition` writes only the selected pixels and dimensions to a new destination. Recheck the original before either write. Discard the selection at close.

With `prices`, a part number can request a price from a selected local publication. Verify the signed catalog, show its publisher, revision and inclusive start and exclusive end and ask before releasing the quote. Require explicit acceptance outside the validity window. The reply contains the part, unit price, dates, revision and digest. Keep an edited manual price distinct from a signed quote.

With `orders`, authorize each stock check, single-unit reservation, cancellation and purchase independently. Resolve supplier, payer, actual terms and outstanding reservation in the host. Show the exact instruction before signing. Reconciliation checks the existing operation without new dispatch. A stock reply carries the part and available count in that order. Never show a count against a different part. A pending or inconclusive operation blocks another order. See the [local journal rules](../decisions/0064-parts-orders.md). Without either feature a guest can still calculate locally.

### Optional sealed files

The `files` feature permits a request to browse accepted private file references or open an approved library, saved downloads or a selected link. The `organize` feature adds setup, import, private saves, retention and share management. A host must check the declared operation, current page, mode, live instance and selected row. The [Linux adapter](../../runtime/tn-app/src/desktop/files/mod.rs) supplies at most twelve rows per file page. It replaces the tokens with each page. A `tn/file-row` identifies a temporary selection within that page. A `tn/sealed-file` resolves to an exact accepted IDS description. Only the latter can travel through a file picker or view invocation.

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
7. Open the same editor component under its read-only declaration with all features available. Type a draft and activate Save. Expect `denied`, the intact draft, zero prompts and zero writes.
8. Open Resources with the `library` feature and empty permission lists. Activate List. Verify that a visible refusal precedes any prompt or query.

Report the exact interface version and features that passed. A host claiming only the core must pass core turns and unsupported-feature cases. A host claiming an extension must exercise its successful and refused operations. Compare the [synthetic cases](../../guest-kit/compat/cases.json) on independent hosts. Report the process boundary and engine separately from agreement on results.

### Reproduce the comparison

The [feed address exercise](../../guest-kit/compat/README.md#transfer-a-feed-address) runs in the headless host with signed Publisher and Reader packages. It checks that cancelling disclosure keeps the draft, that a later approval returns a copyable value and that an explicit lookup uses the exact pasted bytes. It stops at the proposal. The [desktop lab](../../tests/netlab/README.md#send-your-first-post) exercises publication and lookup against services.

Use the [two-host commands](../../tests/architecture/compat/README.md#compare-two-hosts) and [bundle guide](../../guest-kit/compat/README.md). The terminal and headless implementations exercise creation, return and read with the same Notes and Caller packages. They also exercise a read-only declaration over Notes and [Resources without listing authority](../../applications/fixtures/resources-nolist.json). Both give the caller a new reference after an accepted write. Refusing a subsequent read leaves the service with one accepted write and zero content reads. The terminal helper also exercises denial before dispatch, worker loss, expired controls and conditional edits. The headless host uses synthetic policy and service replies. It supports text creation, reference return and reading. It can refuse listing or revision without implementing those service operations. Both use Wasmtime. Only the Linux worker installs a separate OS filter. Neither test claims a browser or phone execution boundary.
