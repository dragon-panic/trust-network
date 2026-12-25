# A2UI compatibility with native desktop rendering

**Proposed implementation plan · 24 December 2026** · [Desktop design](../docs/design/trust-network-desktop.md#choose-your-own-host) · [Application permissions](../docs/design/trust-network-permissions.md) · [Proposed ADR 0102](../docs/decisions/0102-a2ui-compatibility.md)

Mira opens an editor written by someone who has never seen our terminal. The author supplied an A2UI form. Mira recognizes the controls, chooses Compact and writes a note. The same form works in GTK with Journal. The author can understand the edit and Save event without knowing which display she used. Whether the editor may write to Mira’s collection remains a separate question.

Make that work in both directions. An independent author can supply a supported A2UI surface to our native displays. An independent implementation can consume the presentation of a Trust Network application and return the expected events. A Rust author can continue to write typed code. Ordinary builds, applications and displays need no A2UI renderer, browser or JavaScript engine for this.

## Start here

**Status on 24 December 2026** — Planning only. [ADR 0082](../docs/decisions/0082-application-views.md) governs the current desktop. ADR 0102 is proposed. The [earlier comparison](../docs/experiments/application-presentation.md#one-composer-through-two-renderers) demonstrates a limited export. The bidirectional profile, native import path and application migration are still open.

1. Read [the checkout instructions](../AGENTS.md), [contribution guide](../CONTRIBUTING.md) and [host turn rules](../docs/architecture/host-interface.md#one-turn). Start with section 1 and the fixtures below.
2. Create `guest-kit/compat/a2ui/`. Pair a hand-written Basic shopping list with a captured [Notes](../applications/notes/src/lib.rs) form from a disposable profile. Include initial messages, expected reading order, an edit, its action, a producer update, cancellation and a stale action. Make one button disappear after an edit. Record expected results independently of the converter.
3. Deliver the draft support table, pinned schema references, fixtures and a repeatable offline check. Include the [graphics capability cases](#leave-room-for-graphics) using test data only. Keep the current WIT and signed packages unchanged for this first step.
4. Prove interchange and safe event handling in sections 2 and 3 before migrating Notes, Quill and Caller. Record completed checks, remaining gaps and the next task here after each stage. Ship the cases and versioned profile with the standalone kit.

## What would prove it?

Freeze the catalog, schemas, guest kit and displays before the last test. Publish fixtures with invented data that another implementer can run offline.

| Test | Passing result |
| --- | --- |
| Import | A separately authored form with unfamiliar IDs, two fields, a list and an action works in line mode, the terminal and GTK. The author’s consumer accepts the returned A2UI event and updates the form. |
| Export | An independent consumer validates complete Notes and Publisher views, edits a draft and returns an action. The signed guests produce the same proposed operations as the native path. |
| Replace the application | A new signed guest built from the standalone kit works on the frozen displays. No application names, captions or well-known button numbers enter the renderer. |
| Migrate the desktop | Every reference application passes a recorded interaction through the common view model and a bidirectional compatibility test. Trusted reviews stay recognizable and independently controlled. |

The [original comparison](../docs/experiments/application-presentation.md#one-composer-through-two-renderers) exported the first four Publisher controls, assumed draft 116 and action 20, and supplied a synthetic status. Its [adapter](../experiments/local-applications/presentation/adapter.mjs) accepts no incoming surfaces. Keep it as a comparison. Start production work from the [current WIT](../guest-kit/wit-host/host.wit), [view validator](../crates/trust-app-runtime/src/view.rs) and [host contract](../docs/architecture/host-interface.md).

## 1. Specify the supported language

- [ ] Pin [A2UI 1.0](https://a2ui.org/specification/v1.0-a2ui/), its [schemas](https://a2ui.org/specification/v1.0/schemas/) and the [Basic Catalog](https://a2ui.org/specification/v1.0-basic-catalog-implementation-guide/) by revision and digest. Check redistribution terms. Publish a versioned support table with property, value, binding, action, update and error behavior. Keep the A2UI version, catalog ID, WIT version and signed application release independent.
- [ ] Define the interoperable subset of Basic and a separately identified [Trust Network catalog](https://a2ui.org/concepts/catalogs/) for missing semantics. Resolve both locally. Document how a producer discovers supported combinations before sending private values. Never advertise the full Basic catalog on the strength of a subset.
- [ ] Start with creation, component updates, data updates, deletion and returned actions. Specify supported paths, child ordering, local input bindings, accessibility attributes, action context and the allowed message sequences. Include complete examples in both directions. Document valid A2UI outside this profile and how a peer learns that it needs another view.

| Current presentation | First mapping to prove | Meaning to preserve |
| --- | --- | --- |
| Label, button | Basic Text and Button with a text child | Literal text, stable action identity, accessible name |
| Single-line and multiline fields | Basic TextField with a bound local value | Label, initial value, Unicode, newlines and edit limits |
| Groups and lists | Column and List with ordered children | Reading order, nesting, section labels and list membership |
| Heading, status and details | Test Basic accessibility behavior, add catalog roles where needed | Heading navigation, announced changes and details semantics |
| Read-only address | Dedicated catalog component | One intact value and an explicit local copy gesture |
| Home shortcut and public composer | Typed relationships in the extended catalog | Action and field relationships. Only the host can verify the live target and audience. |

Define losslessness over the **supported presentation**. Preserve values, roles, identities, bindings, reading order, updates and event meaning. JSON whitespace, chosen widgets and terminal wrapping may differ. Preserve external string IDs across updates, including IDs that look numeric. Specify how generated nodes such as a button’s label compare. Keep signed translation keys, private state, proposals and live authority outside the exported view. Never flatten a required role into ordinary text silently.

**Exit** — Review a positive and a rejected example for each row. Record the catalog IDs, version rules, limits and remaining gaps before changing a signed interface.

### Leave room for graphics

An A2UI surface describes a view. A future **drawing area** is one component in that view. For example, a map and an accessible list can both select the same mill. The surrounding toolbar, list and details remain ordinary declarative controls.

- [ ] Specify how a separately versioned catalog component declares a drawing area, logical size, scaling policy, accessible name and companion actions. Distinguish its component ID from the containing A2UI surface ID. The host owns placement, clipping, focus and the lifetime of any local drawing session. Importing a description creates no device access or live handle.
- [ ] Negotiate capabilities before supplying private values. For optional graphics the producer can supply an equivalent ordinary view, such as the mill list. For required graphics, explain missing support before launch. Keep the fallback usable without loading graphics libraries.
- [ ] Add offline cases with a simulated graphics capability, a text-only display and a missing required capability. Round-trip the descriptor, compare selection via the list and a simulated map event, and reject stale input after removal or a host review. Verify that a drawing update cannot trigger an application effect or answer an approval.

| Display | Evidence for this migration | Future graphics trial |
| --- | --- | --- |
| Line and terminal | Render forms and the text alternative, test keyboard selection and explicit refusal. | Try a text map or a host-owned companion window. |
| GTK | Exercise native widgets, focus, reflow and protected reviews. | Compare an embedded drawing area with a separate presenter. |
| Browser | Run the same form and event cases through the [JavaScript display model](../docs/experiments/presentation-chromium.md). Live Chromium remains unverified in the sandbox. | Test Canvas in a real sandboxed browser and compare the same input trace with a native presenter. |

The [graphics plan](graphical-applications.md) owns drawing commands, asset handles, timing, input, optional persistent workers and acceleration. Keep high-rate drawing traffic separate from A2UI messages and ordinary guest turns. A map redraw should neither rebuild the toolbar nor interrupt an edit. The forms migration needs the capability tests above. It can finish before any graphics backend ships. Record separate evidence for live browser rendering and for actual graphics support.

## 2. Build one typed implementation and two independent tests

- [ ] Normalize validated guest controls and supported A2UI input into one typed Rust presentation model. Use the same model for native rendering and serialization. Keep JSON at the interchange boundary. Expose typed constructors and examples through the [portable kit](../guest-kit/). Start with `tn:host@1.0.0` and record gaps that actually require new WIT.
- [ ] Connect the model to the Linux [display surface](../runtime/tn-app/src/desktop/console/surface.rs) and [input handling](../runtime/tn-app/src/desktop/console/turn.rs). Provide a bounded, local message harness for an independent producer and consumer. Keep live views inside the trusted installation. Even a label can contain the first line of a private note. Use synthetic values in published traces and never export a participant’s screen to a third party by default.
- [ ] Convert flat group spans to ordered children and back. Map external IDs to local handles without collisions between fields, action labels, anonymous groups, the root and legal control ID zero. Keep host-only metadata in a private table scoped to the source, instance, surface and current generation. A fresh import must stand on its own for all advertised presentation semantics.
- [ ] Validate before display and after translation. Bound wire bytes, live surfaces, update work, paths, nodes and nesting before allocation. Check the [existing view limits](../docs/architecture/host-interface.md#views-and-limits) after conversion. Account for synthetic nodes and escaping so a legal full guest frame still fits. Exercise exact limits and one beyond each.
- [ ] Test both directions with hand-authored examples as well as generated cases. Compare a typed view after export and reimport, and an independently supplied stream after import and re-export. Compare the resulting view and events after **each** update. Use an independent schema validator and a separately implemented consumer in the [compatibility exercise](../tests/architecture/compat/). Keep normal checks [independent of experiments](../docs/decisions/0071-ordinary-checks.md).

Reject duplicate identities, cycles, dangling references, invalid paths, wrong value types, cross-surface writes and unsupported required behavior. Test multiple catalogs and version mismatches. Reject requests for full model export, external resource loading, executable content or arbitrary function calls. A rejected update leaves no partially updated controls or actionable stale callback.

**Exit** — Run an independently written form through our terminal and GTK, edit it, return the action to its producer and apply the producer’s response. Repeat with no network and no access to the original Rust object. This test must pass before migrating applications.

## 3. Make edits, updates and approvals unambiguous

| Owner | State and transitions |
| --- | --- |
| Display | Own focus, selection, input composition and uncommitted edits. Update other controls bound to the same local value immediately. Redraws cause no service calls. |
| Surface producer | For imported A2UI, receive only declared values on an explicit action. For a local signed guest, keep its existing committed `change` turns and private draft. The guest owns accepted application state. |
| Trusted host | Validate each turn, retain the exact displayed bindings, issue fresh input tickets and check any proposed effect against current authority. Only verified results establish service outcomes. |

- [ ] Specify update ordering, atomic validation and deletion. Preserve unrelated in-progress edits across updates. If the producer replaces a dirty field or its target, retain the draft privately for recovery and require a fresh choice before submitting. Test cancellation, restart, simultaneous edits to two fields and a deleted surface ID used again.
- [ ] For an incoming action on an exported guest view, check its source and declared context. Deliver changed fields one at a time in reading order. Wait for each accepted frame. Recheck field identities and accepted values, button binding, intended target and relevant terms after every edit. If anything beyond the expected edit invalidates the action, stop and show the new view. Require a fresh activation whenever continuity cannot be established. Never replay the original click against a replacement control.
- [ ] Bind callbacks to the current display session and one-use ticket outside untrusted payloads. Preserve 64-bit tickets exactly. Test late replies, repeated clicks, disconnect, worker loss, language and theme changes, and switching persona or network. A pending proposal accepts only its matching reply.
- [ ] Keep host identity, approval, permission menus, Files questions, clipboard access and recovery separate. Imported surfaces initially run locally against an event sink with no service rights. A live effect still requires an admitted application, its typed proposal and normal host checks. Verify that a button labeled **Allow** cannot answer a review or grant an application access.

**Exit** — Compare actions, proposals, approvals and actual writes against the native path. A redraw, failed import or replay causes zero additional writes. A refusal keeps the draft. Recovery after an accepted write never resubmits it.

## 4. Migrate the applications in working groups

Capture current frames, keyboard order, permission prompts and results first. Move shared controls into the typed kit where useful. For each group, migrate the actual forms, including empty, pending, denied and recovered views. Exercise native rendering and interchange before removing the previous construction path. An application already expressible through the common model can keep its signed bytes if its full interaction passes unchanged.

| Order | Targets from the [application workspace](../applications/Cargo.toml) | Exercise before moving on |
| --- | --- | --- |
| 1 | `notes`, `quill`, `caller` | Group the note list, editor, actions and save status. Save two notes, restart, select one, revise it and verify the other is unchanged. Revoke write access while retaining reads. Repeat Create, Edit and return with the other editor. Refuse the caller’s read. |
| 2 | `sidebar`, `shortcuts`, `resources`, `applications` | Reorder and translate duplicate captions. Change Home and persona. Verify the selected item, cancel an installation review and recover with both Homes removed. |
| 3 | `publisher`, `reader`, `gazette`, `chat` | Exercise the whole composer, verified public destination, private channel reply and shared reading position. Copy the exact address without a lookup. Change language mid-draft. Check the service records. |
| 4 | `files`, `viewer`, `wave` | Browse, choose, cancel a handoff and open an authorized selection. Keep paths, private references and host file questions out of the surface. |
| 5 | `player`, `screenings`, `sessions` | Select, play, pause, resume and leave a job running. Decline a charge. Keep media decoding and job lifetime in their existing owners. |
| 6 | `crop`, `square`, `panels` | Edit a selection, save a recipe and export separately. Change a quoted price during review and reject the stale purchase. |

Track coverage against workspace membership in CI. Test all 20 targets including the optional Applications manager. The [starter inventory](../runtime/tn-app/linux/reviewed.json) and [network lab](../tests/netlab/supervisor.py) cover smaller sets. Recheck every consumer of a changed [shared module](../applications/shared/), including Caller and Publisher for invitations and all three channel clients.

**Exit** — Publish one result per target with the release digest, exercised controls, required catalog, native and interchange outcomes, and any refusal. Require an explicit supported mapping for every reachable guest control. Remove application-specific renderer assumptions uncovered by the exercise.

## 5. Ship a reproducible kit and desktop

- [ ] Keep the [native installation independent of guest builds](../docs/decisions/0087-application-builds.md). For an incompatible WIT change, version the world and switch the kit, packer, worker, admission logic, both hosts, all guest producers and fixtures together under [ADR 0006](../docs/decisions/0006-pre-release-compatibility.md). Stage migration examples before that switch so each main revision runs.
- [ ] Rebuild changed packages with the [pinned toolchain](../applications/releases.md). Update release sequences, declarations, translation inventories, reviewed digests, independent vectors and compatibility bundles together. Compare permissions before admission. Test [release updates](../docs/decisions/0086-application-releases.md), rollback, draft recovery and [release-specific Notes permissions](../docs/decisions/0101-notes-access.md). Never widen a permission during conversion.
- [ ] Reproduce [alternate packages](../tests/fixtures/applications/desktop_packages.py), [Letter](../tests/application-runtime/editor.py), [Launcher](../tests/application-runtime/launcher.py), [Seeds](../tests/application-runtime/seeds/), [Hello](../guest-kit/example/) and the [standalone photo export](../applications/export-photo.py). Exercise the empty installation and the independent host. Check the [print display](../tests/application-runtime/print_display.py) and [JavaScript model](../tests/application-runtime/chromium-model.js) as additional consumers.
- [ ] Repeat the tasks with Journal and Compact, narrow terminals, zoom, keyboard only, a screen reader, translated and right-to-left text. Verify focus, heading navigation, status announcements, intact copy and protected terms. Give a participant Notes with no tour and ask where the note went and what they just authorized. Record missteps separately from automated results.
- [ ] Measure dependencies, package size, wire bytes, peak memory and edit latency against the original forms on the same hardware. Publish compatibility limits, offline vectors, an author tutorial and renderer instructions alongside the shipped contract. Keep the [browser experiment](../docs/experiments/presentation-chromium.md) optional and report its results separately.

### Verification

Add the new offline vectors to ordinary runtime and compatibility checks. Begin with the affected targets. Follow the [application check selection](../tests/sandbox/README.md#check-local-applications) and [network lab instructions](../tests/netlab/README.md#check-the-desktop-lab) for prerequisites and rebuilds.

```sh
cargo test --locked --offline -p trust-app-runtime --lib
cargo test --locked --offline -p tn-app --bin tn-app desktop::console
python3 -B tests/sandbox/build_spec.py --apps
"$HOME/.local/bin/tn-ipc-test" apps compat notes presentation localization
"$HOME/.local/bin/tn-ipc-test" apps contracts installed integration channels files distribution
"$HOME/.local/bin/tn-ipc-test" apps frozen print renderer graphical isolation
"$HOME/.local/bin/tn-ipc-test" architecture
"$HOME/.local/bin/tn-net-test" desktops-check veth
```

Close the plan when the independent import and export tests pass, every application has evidence, and a new author can reproduce the exchange using the published kit alone. Remote agent connections, new service permissions and new publishing workflows are separate decisions.
