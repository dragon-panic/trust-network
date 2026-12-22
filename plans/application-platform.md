# Portable application platform

**Implementation plan · 20 December 2026** · [Desktop design](../docs/trust-network-desktop.md) · [Host contract](../docs/architecture/host-interface.md) · [Browser walkthroughs](desktop.md)

The trial is complete. See the [application consolidation handoff](application-consolidation.md#verification-and-handoff) for the installed desktop.

## Implementation instructions

Implement and verify all [four deliverables](#four-deliverables). Keep the [browser prototype](../site/desktop/index.html) usable as the experience reference while building the platform separately.

1. Read [AGENTS.md](../AGENTS.md) and this plan in full. Inspect the checkout, preserve existing work and resume at the first unverified step in the [build sequence](#build-sequence).
2. Complete each stage and run its exit test. Record the evidence and next unfinished task here. Update the developer and operator guides as behavior changes and record lasting decisions in [ADRs](../docs/decisions/).
3. Demonstrate the same editor and caller on two independent hosts. Publish Friday's invitation as Nightingale through real local services, verify it independently, then swap Home and the editor and repeat.
4. Complete the [verification checklist](#verification-and-handoff). Report which results came from real services, which used fixtures and what remains unverified.

## Where to start

The [offline prototype](../site/desktop/index.html) is available for design review. Its [separate plan](desktop.md) covers the click-through and usability exercises. For the implemented trial, [install the terminal host](../docs/applications/tn-app.md#install-the-restricted-desktop-fixtures), inspect the [current WIT](../applications/guest-kit/wit-host/host.wit) or read the [verification record](#verification-and-handoff).

Read the [documentation map](../docs/README.md) and [contributor guide](../CONTRIBUTING.md). Ground the work in the [network design](../docs/trust-network-design.md), [desktop companion](../docs/trust-network-desktop.md) and the following decisions.

- Apply the existing rules for [action discovery](../docs/decisions/0012-action-execution.md), [personas](../docs/decisions/0014-personas.md), [preferences](../docs/decisions/0016-context-preferences.md), [host authority](../docs/decisions/0030-local-application-authority.md), [sandbox storage](../docs/decisions/0034-sandbox-storage.md), [file resources](../docs/decisions/0036-local-file-resources.md) and [publications](../docs/decisions/0046-publications.md).
- Test the proposals for [replaceable desktops](../docs/decisions/0057-desktop-intents.md) and [independent hosts](../docs/decisions/0058-portable-host-interface.md). Resolve gaps in the draft contract, document the decision and rerun the affected checks on both hosts.

## Four deliverables

| Deliverable | What demonstrates it works |
| --- | --- |
| Portable application contract | An implementer can use the versioned WebAssembly Interface Types (WIT), release declarations, behavior rules and examples to run an unchanged guest. |
| Reference host | The terminal UI and deterministic line mode share one event loop. The host enforces isolation, owns trusted prompts and stays usable if Home fails. |
| Reference desktop and applications | The sidebar, resource browser, Notes and Publisher run as ordinary Wasm packages. Another Home and editor can take their places without private host calls. |
| Compatibility suite | An independent second host runs the same editor and caller. Reproducible cases cover successful operations, refusals, interruption and recovery. |

## The test that matters

Write the invitation to Friday's screening as Nightingale, add the trio's recording and a photograph of the hall, then publish the invitation under Nightingale's identity for the club to consider. Read the signed result with a separate client. Replace Notes with another editor. Replace the sidebar with another Home. Repeat without changing Publisher, the host's dispatch code or the service.

The reference experience consists of a Home application, a resource browser, Notes and Publisher. A desktop author can supply any subset. The host must still work when none of our packages is selected. Keep the [existing Files and Viewer exercise](../docs/applications/files.md) runnable throughout.

Then replace the host. Hand an independent implementer the [draft contract](../docs/architecture/host-interface.md), WIT, release declaration, same editor and caller components, fixtures and expected observations. They should be able to reproduce the editor interaction without importing our runner. Test this early enough to change the contract before building service integrations.

## Reference terminal experience

Target for a wide terminal. The first and last lines belong to the host. Home supplies the left column. Publisher supplies the active page. The host lays out both and routes events independently.

```text
 TN    Jazz Club / Nightingale       Publisher · test release     F10 Host
 ────────────────────────────────────────────────────────────────────────
   Personal         │  Friday at the Village Hall
   Networks         │
   > Jazz Club      │  Invitation    [ Write invitation… ]
     Workshop       │  Recording     [ Choose recording… ]
 ─────────────────  │  Photograph    [ Choose picture… ]
   JAZZ CLUB        │
   Resources        │  Audience      Readers of Nightingale's edition
   Applications     │  Program       Separate submission to curator
   Services         │
   People           │  [ Preview edition ]   [ Keep draft ]
 > Publications     │
   Membership       │
   Activity         │
 ────────────────────────────────────────────────────────────────────────
 F2 Navigation    Tab Focus    Enter Select    Esc Back    / Search
```

In the proposed desktop mode, F2 collapses or recalls navigation. On narrow terminals show one surface and open navigation on demand. Reserve F10 for the host menu with persona selection, default applications, permissions, stop, switch Home and exit. Keep existing runner modes and their keys intact. Give approvals the whole screen, clear queued input and require a fresh choice. If the terminal cannot show the relevant details, allow scrolling or cancellation before approval.

## Existing code to reuse

- The [terminal loop](../applications/tn-app/src/terminal.rs), [console](../applications/tn-app/src/desktop/console.rs) and [host](../applications/tn-app/src/desktop.rs) exercise focused selection, redraw, line input and expiring approvals. The [session owner](../applications/tn-app/src/desktop/activity.rs) stops playback on worker loss.
- The [restricted worker](../applications/tn-app/linux/worker/) accepts known developer fixtures. The [resource host](../applications/tn-app/src/desktop/files/) and [photo experiment](../applications/tn-app/src/studio.rs) supply examples of opaque references, action proposals and handler selection. They have different private interfaces.
- The [participant client](../applications/tn/src/actions.rs) matches known actions. Its [preferences](../applications/tn/src/preferences.rs) and [publication commands](../applications/tn/src/publication.rs) exercise existing service operations. Respect the [workspace dependency checks](../tests/architecture/check.py). Use the SDK from trusted adapters. Keep CLI internals, operator setup and provider implementations out of guests and the runner.

Start in `applications/tn-app` behind an optional desktop mode with TUI and repeatable line input. Share the [published trial interface](../applications/guest-kit/wit-host/host.wit) with other hosts. Keep terminal commands, worker framing and engine configuration private to each implementation. Preserve the current trust assumptions for installed binaries, test publishers and exact component admission. A signature by itself never admits new code.

## Build sequence

Follow the stages in order. At each exit test, record the exact checks and results here and update the next task. If the implementation exposes a usability problem, revisit the corresponding [browser walkthrough](desktop.md#walkthroughs-and-acceptance) and update the design and prototype together. Keep the prototype's simulated data separate from all host compatibility evidence.

### 1. Prove navigation without credentials

- [x] Define a host event loop with one active page, an optional navigation view, a back stack and an exclusive host prompt. Model each page by application release, instance, context, private state and focused control. Begin with deterministic native test doubles and invented rows. Use the same event path for keyboard and line tests.
- [x] Let Home request participant-selected shortcuts. Put Personal first, followed by Networks, Jazz Club and Workshop, then the chosen place's sections. Include Resources, Applications, Services, People, Publications, Access or Membership, and Activity. Start with read-only service and membership examples. Label simulated data. A denied overview leaves Home usable.
- [x] Exercise a narrow terminal, a wide terminal, resizing during confirmation, keyboard-only navigation and restoration of terminal settings on exit. Verify Back restores the previous selection, changing personas clears the visible stack and hidden views receive no text input.

**Exit test.** With no Home installed, reach host settings. With a failing Home, stop it and choose another. The host can always decline a request and exit.

**Exit evidence · 20 December 2026.** Native simulation only. `cargo test --locked --offline -p tn-app` passed 10 checks. Adding `--features desktop` passed 13, including [terminal recovery](../applications/tn-app/tests/desktop.py), queued input, resizing, history and context isolation. The [line transcript](../docs/applications/tn-app.md#try-the-desktop) ran in an empty directory. With no Home the host reached settings and exited. With a failed Home it stopped the fixture, selected Shortcuts, denied the overview and opened Resources. No service or worker participated in that interaction.

```sh
python3 -B tests/sandbox/build_spec.py
/home/dragon/.local/bin/tn-ipc-test spec features/applications/desktop.feature features/applications/local_applications.feature features/applications/personal_files.feature features/applications/personas.feature features/applications/publications.feature
```

Build `56e5244df7e4bcf9` passed all 15 scenarios.

The next step was to run Home and Notes in restricted workers.

### 2. Run ordinary applications under one contract

- [x] Generate bindings for the [sandbox world](../applications/guest-kit/wit-host/host.wit). Implement the [turn rules](../docs/architecture/host-interface.md#one-turn) against labels, text fields and buttons. Map guest control IDs to host-owned frame generations. Validate activation against the last accepted view. Escape terminal control characters. Replay one editor trace through line mode and TUI.
- [x] Define a declaration for the inspected release, interface and state versions, actions offered, accepted types, result types and capabilities requested. Keep admission separate from authority. Apply the same worker policy, import restrictions, time, memory, output and storage limits to Home and other components.
- [x] Specify a versioned navigation extension for shortcuts, section selection and focus before building the sidebar and a shortcut list as two signed test components. Apply the same selection rules to both. The host owns composition. Neither guest sees the other application's state, rendered contents or input. Keep a host fallback for missing or incompatible packages.

**Exit test.** Switch Home in settings. Repeat with the reference package absent from the installation. Reject an unsupported import, malformed view or expired control. Stop a stalled component without losing the last committed work or giving a replacement its handles.

**Exit evidence · 20 December 2026.** [Trial 0.2.0](../docs/architecture/host-interface.md#release-declarations-and-navigation) adds typed shortcuts and reserves optional effects. `experiments/local-applications/rebuild-desktop.sh` under Rust 1.89.0 matched the three pinned 1.0.0 components and signatures. The packer reported zero imports. `experiments/local-applications/build-desktop.sh` followed by `python3 -B experiments/local-applications/desktop_check.py target/tn-desktop/release` passed. Both Homes reached Notes. Removing Sidebar and changing the signature, declaration or component each left the host usable. The line and pseudo-terminal traces kept “Friday at six” on an unavailable save. A stopped Notes worker timed out and a new process recovered the draft. Killing Home left Notes open. No service calls or service handles were involved.

`cargo test --locked --offline -p tn-app --features desktop` passed 16 checks including invalid frames. `cargo test --manifest-path applications/tn-app/linux/worker/Cargo.toml --target-dir target/tn-files --release --locked --offline -p tn-worker --features restricted` passed four runtime checks including import refusal.

The next step was to check that choosing a handler confers no permission.

### 3. Resolve intents and separate preferences from permissions

Use these examples to drive the matcher. The names describe local trial operations. They introduce no new wire records.

| Request | Input | Result the caller expects |
| --- | --- | --- |
| Home asks to open Resources | Selected place | A browser view owned by the chosen application. Home receives no rows. |
| Publisher asks to create text | No existing item | A reference to one accepted text revision, or cancellation. |
| Resources asks to edit text | One exact revision | A proposed change followed by a separately approved save. Return the accepted reference. |
| Publisher asks to pick a recording | One audio item wanted | A selected reference. Previewing the audio requires a read. |

- [x] Start with Pick, View, Create and Edit for one representation and at most one input item per request. Map Open to View. The verb determines the expected result. Use a separate binding for a service action against its pinned profile and operation. A declaration describes a candidate. Local discovery must cause zero launches, reads of selected content, provider queries or charges.
- [x] Build the host chooser in both directions. Resources → Edit starts with an item. Publisher → Choose text starts with a requested type. Show publisher, exact release, requested access and unavailable features. Handle no matches, cancellation and a changed selection. Ask separately before disclosing data to a remote provider.
- [x] Store Home locally. Key handler preferences by pinned network, subject GUID, action, input type and expected result. Include publisher and exact release in the selected value. Offer Just once, Remember, Open with and Always ask. Recheck the item's compatibility and the current policy every time. Show missing or changed handlers and require reselection. Never install an alternative automatically.
- [x] In a separate host permissions view show the requesting package, subject, resource or collection, operation, duration and enforcement point. Begin with one-use grants. A grant ending must invalidate outstanding local authority. Explain which remote decisions require separate withdrawal. Leave private policy and approvals out of exported preferences.

**Exit test.** Remember Notes for editing text. Deny a read, then grant a single read. A different note still needs permission. Clear the preference and confirm that saved resources survive. Change persona and network independently. Neither inherits a default. Updating an editor, even under the same name, returns to the chooser.

**Exit evidence · 20 December 2026.** `cargo test --locked --offline -p tn-app --features desktop desktop::` passed six focused tests. After rebuilding both binaries, `python3 -B experiments/local-applications/preferences_check.py target/tn-desktop/release` passed the [profile exercise](../docs/applications/tn-app.md#remember-an-editor). It changed the saved digest to represent an earlier release, restarted, overrode and cleared a preference, changed network and persona independently and restored the chosen Home. The simulated library test counted zero reads for denial, a changed item, worker or release and one for an exact approval. The restricted editor and both Homes passed `desktop_check.py` again. No remote provider or paid binding is offered. The local matcher rejects service verbs.

The next step was to return an accepted revision to a waiting Publisher.

### 4. Complete a round trip with disposable resources

- [x] Implement a resource browser, Notes, another plain-text editor and Publisher as sandboxed fixtures. Begin with a deterministic test service supporting revisions and explicit reads and writes. Keep personal drafts in each application's own storage. Give the host picker and the resource browser separate roles. The browser can only list items it has authority to see.
- [x] Suspend Publisher at **Write invitation**. Record an invocation ID, caller instance, active context, selected handler instance, input revisions and expected result in the host. Give only the chosen editor fresh scoped references. Bound nested calls. Save a new item or a revision conditional on the original version. A failed save leaves a draft.
- [x] Bind a successful return to one waiting caller. Verify type, context and accepted revision, then check Publisher's own authority to open the resource. Issue a new reference. Never transfer the editor's handle or its private files. Restore focus to the initiating control on cancellation. Distinguish cancellation, refusal, conflict, worker loss and a save with unknown outcome.

**Exit test.** Run the same script with both editors and both Homes. Compare the resulting invitation and service requests. Cancel at each chooser. Replace the caller, switch persona or stop the editor before a reply. Discard stale and duplicate replies. An accepted save remains discoverable to its authorized owner. Refuse Home access to the library and verify that Publisher can still invoke Notes. Neither Home receives the invitation, its title or the editor's events.

**Exit evidence · 20 December 2026.** [Invitation exercise](../docs/applications/tn-app.md#return-an-invitation-to-publisher) with signed 1.0.0 fixtures and a simulated service. After rebuilding the seven fixtures and installed pair, ran `python3 -B experiments/local-applications/roundtrip.py target/tn-desktop/release` and repeated `desktop_check.py` and `preferences_check.py`. Sidebar and Shortcuts each ran Notes and Quill. Every combination produced “Friday at six” at item 3 revision 1 with one write, one independent read and two picked media references. Denial, cancellation, caller and editor loss during approval, conflicting revision, persona switch, owner rediscovery and reconciliation after a dropped reply passed. The picker lists available notes before cancellation. No signing or remote service participated.

The next step was to repeat the editor trace on an independent host.

### 5. Verify an independent host before service integration

- [x] Publish a reproducible test bundle with the exact WIT, inspected declarations, pinned guest components, synthetic service responses, input events and expected observations. Include a small caller that only requests text creation so the second host needs neither Home nor publication support.
- [x] Build a minimal second host, preferably a browser implementation to exercise a different input model. Keep it separate from the HTML prototype in `site/desktop/`. Use generated bindings or an independently checked adapter. Implement admission, input validation, permission decisions, result routing and recovery independently of the Rust host. Record any transformation from the original guest bytes. Give it synthetic data only.
- [x] Run the [compatibility cases](../docs/architecture/host-interface.md#a-small-compatibility-test) on both implementations. Compare accepted text, revision, disclosures, refusal outcomes and service call counts. Exercise missing optional and required features, stale references and suspension during a save. Resolve differences in the shared contract and rerun both hosts.

**Exit test.** The same caller and editor complete the same authorized round trip on two hosts. No guest branches on host identity. Report feature coverage and isolation evidence separately. Two renderers of one host count as one implementation. Electron, iOS and Android authors should be able to run the same bundle without adopting a terminal UI.

**Exit evidence · 20 December 2026.** Ran the [two-host sequence](../experiments/local-applications/README.md#compare-two-hosts). Ten cases agreed on the final observation, writes, reads and returned references. Both used original component bytes, Caller SHA-256 `2de630b1dbdb4111f7d70bc1fadfdb279af5e4db8f0f656b9c60c36cfdcc7f43`, Notes `7d4776a14652adf7b4d9c439e9ff739e64b485624911908b764e79ee73e8b801`. The [second host](../experiments/local-applications/compat/src/main.rs) is a headless synthetic implementation with independent dispatch. It shares the Wasmtime engine, runs in-process and has no OS sandbox. The reference host uses the restricted worker. A suspended write reconciled against simulated service state in the same process. Browser and mobile execution remain untested.

The next step was to publish with Nightingale’s agent and verify the result independently.

### 6. Exercise real services and signatures

- [x] Describe publication preview and submission as an optional typed extension. Keep it out of the editor's required features. A compatible editor must still work on a host that cannot sign a publication.
- [x] Replace the test service with trusted adapters for a disposable personal network, agent, Identity Data Service (IDS) and existing signed publication format. Reuse [file descriptions](../docs/applications/files.md#open-the-same-resource-from-another-application) where compatible. Keep the recording and picture as exact references. The trial can run without a media decoder.
- [x] Distinguish each guest behind the host executable. Verify the [agent's selected credential](../docs/decisions/0014-personas.md) for the chosen context. Invalidate local handles on a switch and refuse unsupported signing operations. Use one active signing context at a time. Keep keys, raw client objects and agent connections outside the worker.
- [x] Prepare the [edition](../docs/applications/publications.md) as Nightingale. Let the host derive the preview from the exact proposed write, including publisher, network, target, audience, current revision and disclosed references. Changing any input invalidates approval. Require a separate decision to disclose Dragon's private material. Exercise refusal using an alternative picture already available to Nightingale.
- [x] Read back the accepted edition independently. As Jo, verify that seeing a reference confers no grant to its target. Keep club curation separate. Simulate a lost reply after dispatch and reconcile the accepted revision before offering another write.

**Exit test.** Shut down the original desktop and editor. Open the signed edition and the saved text with independent clients. Verify the approved title, author, references and revisions. Repeat with each Home and each editor in all four combinations. Compare the accepted editions and authority checks without changing Publisher, the dispatcher or the service. No package needs access to another sandbox or the club's signing key.

**Exit evidence · 20 December 2026.** `/home/dragon/.local/bin/tn-ipc-test experiment experiments/local-applications/desktop_services.py` passed with real local operator, agent, IDS, restricted workers and independent participant processes. [Repeat the exercise](../docs/applications/tn-app.md#verify-the-signed-invitation). Sidebar with Notes and Quill produced editions 1 and 2. Shortcuts with Notes and Quill produced 3 and 4. Each used a new text item at revision 1, the same recording and Nightingale photograph, refused Dragon's private reference, denied a preview and then approved. The final submission reply was discarded and the exact signature checked against IDS. Jo read each separately released edition and could read neither restricted target. Audio and image data were generated fixtures. The agent used the existing trusted executable policy. In-process reconciliation did not test power loss.

The next step was to check session and job lifetimes across navigation.

### 7. Check what keeps running

- [x] Define separate optional features for presentation and job status. Check that a host lacking either can still open text and refuse the unsupported action without dispatching it.
- [x] Use an explicit host-owned playback session for a trusted local fixture. Distinguish leaving a page from terminating the responsible instance. Keep the original persona visible on the player controls. Stop dependent sessions on worker loss as required by [ADR 0030](../docs/decisions/0030-local-application-authority.md). Keep the simulation's existing switch behavior.
- [x] Show one separately approved job in Activity using a test provider. Closing Activity leaves that job running. Reopening it queries status. A request to cancel reports the provider's answer. Test expiry, a disconnected provider and a persona switch. A new persona cannot take over the job.

**Exit test.** Navigate away, return and stop playback. Lose a worker during a pending approval. Confirm that the old answer cannot restart work. A previously accepted provider operation stays visible to the authorized participant until reconciled.

**Exit evidence · 20 December 2026.** [Activity instructions](../docs/applications/tn-app.md#check-what-keeps-running). The eighth signed fixture, Sessions 1.0.0, uses optional presentation and job features. The headless media build and `python3 -B experiments/local-applications/activity_check.py target/tn-desktop/release` passed with a four-second WebM fixture, restricted decoder and virtual audio and video. Navigation preserved playback. F6, worker loss and loss during approval stopped or prevented it. The in-memory provider retained a job across navigation, refused another persona, reported disconnection, cancellation and expiry. Missing features never dispatched. `cargo test --locked --offline -p tn-app --features desktop` passed 19 tests. The default command passed 10.

The next step was to repeat installation and check the existing exercises.

## Verification and handoff

- [x] Record one clean installation and terminal session with links to repeatable build and launch instructions.
- [x] Show the four Home and editor combinations completing the service-backed invitation. Verify Jo can see the announcement while a restricted target stays restricted.
- [x] Supply the two-host test bundle and a comparison of the same guest releases under the same policy. Record limitations of each isolation environment.
- [x] Demonstrate cancellation, refusal, persona switching, worker loss, ambiguous writes and activity recovery. Identify the service or test provider used in each case.
- [x] Check the existing runner, Files and Viewer exercises, browser walkthroughs, documentation links and source package from a clean checkout.

Use focused Rust tests for state transitions and matching. Add deterministic line transcripts and interactive terminal checks for focus, escape handling, resizing and recovery. Test the restricted components separately from native doubles. Record the exact fixture versions, prompts, service calls, worker starts and outcomes with synthetic data.

Follow the [checkout test instructions](../AGENTS.md). Start the host tests with `cargo test --locked --offline -p tn-app` and exercise the proposed optional mode with its feature enabled once it exists. Add a desktop feature beside [local applications](../features/applications/local_applications.feature). Rebuild acceptance programs after code or fixture changes. Run the new scenarios with [personal files](../features/applications/personal_files.feature), [personas](../features/applications/personas.feature) and [publications](../features/applications/publications.feature) through the installed IPC launcher. Check architecture and the integration tier before handoff.

Ship the trial with reproducible guest builds, a guide starting from an empty home, a second Home and editor built from the written contract, the independent host check and a report distinguishing simulated, restricted-worker and service-backed cases. Update the desktop companion with findings. Keep arbitrary downloaded code, an open package market, a stable public ABI, paid background work and complete graphical desktops outside this trial.

### Handoff evidence · 20 December 2026

All seven exits and the handoff checks passed. No implementation step remains in this trial.

**Clean installation.** Packaged a clean Git snapshot of the checkout with `python3 -B site/package.py` and extracted the archive into a new directory. With cached dependencies and an empty target, [rebuilt all eight 1.0.0 guests](../experiments/local-applications/README.md#reproduce-the-portable-guests) using Rust 1.89.0. Each component and signed package matched byte for byte. Built the host, restricted worker, headless presenter and independent host. The default and desktop Rust suites passed again, including keyboard, resize, recovery and terminal restoration.

**Recorded session.** From an empty working directory the [line transcript](../docs/applications/tn-app.md#return-an-invitation-to-publisher) ran Sidebar, Publisher and Notes in separate workers. Selected Just once, typed “Friday at six” and approved three questions in order.

```text
Create text once?
Return text 3 revision 1 as reference?
Read text item 3 revision 1 once?
Simulation calls  list=0 read=1 write=1 pending=false
```

The [trial report](../docs/experiments/local-applications.md#portable-desktop-trial) separates the synthetic provider, restricted workers and [four signed editions](../docs/experiments/local-applications.md#signed-friday-editions). Repeated `desktop_check.py`, `preferences_check.py`, `roundtrip.py`, `compat/compare.py` and `activity_check.py` from the archive. Both builds of the [ten-case compatibility bundle](../experiments/local-applications/README.md#compare-two-hosts) gave SHA-256 `b48d455c67816827a1d4069d2a1cad55d7734a9f000dff378e933e818385553a`.

**Regression checks.** Rebuilt acceptance programs as `e8dbe4233977ba31` and repeated the five feature paths from stage 1. All 15 scenarios passed. The following checks passed through the installed launcher with IP traffic disabled. Integration covered 162 scenarios across 33 features. The combined experiment used a fresh private build for the signed invitations and the existing Files and Viewer exercise.

```sh
/home/dragon/.local/bin/tn-ipc-test architecture
/home/dragon/.local/bin/tn-ipc-test spec --integration --jobs 2
/home/dragon/.local/bin/tn-ipc-test experiment experiments/local-applications/publications.py experiments/local-applications/combined.py experiments/local-applications/files.py
```

**Experience reference.** Checked local links and anchors in the checkout and source archive. Automated browser walkthroughs on the unchanged prototype exercised 24 destinations, keyboard navigation, a persona draft, scene links, playback and transfer at widths from 320 to 1440 pixels. The browser used simulated data. Human usability sessions and browser or mobile execution of the Wasm bundle remain untested.
