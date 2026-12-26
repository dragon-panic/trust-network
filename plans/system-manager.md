# System Manager

**Implemented 25 December 2026** · [Participant guide](../docs/applications/managers.md) · [Application Inspector](application-inspector.md)

Dragon saves a note and sees two requests to the same provider. Was that a retry? Expand **Save** to see the read of the old revision and the submission of the new one. Select the IDS to see which other applications contacted it. Follow the circuit identity to see where else it was used. Press **Back** twice to return to the exact submission, with its reply and verification result still in view.

**System Manager replaces all three.** Remove the Application Manager and Network Manager packages and the built-in Observer entry. Their functions move into Applications, Network and Activity respectively. Ship one host-owned workspace with no standalone copies or launcher aliases.

Build on the [desktop design](../docs/design/trust-network-desktop.md), [one activity history across programs](../docs/design/trust-network-permissions.md#one-activity-history-across-programs) and the existing [private management views](../docs/architecture/host-interface.md#private-management-views).

## Two ways in

**F12** opens the compact Inspector beside the active application. **Open in System Manager** carries the selected object, event, tab and filters into the full workspace. **System Manager** opens directly from the desktop, initially on Running. **F10 → All activity** enters Activity across applications in the current network and persona.

~~~text
System Manager                                      Dragon · Home
Applications       Network       Activity                    Back
──────────────────────────────────────────────────────────────────
Running          │ Notes                              Running
  › Notes        │ Overview  Network  Permissions  Services
    Reader       │ Storage   Performance   Console
    Publisher    │
Installed        │ CPU %      Memory      Local disk
Updates          │ Recent activity      Current authority
Permissions      │
App limits       │ Suspend    Close…    Manage permissions…
~~~

The left column changes with the section. The right side follows the selection. When space runs short, open the list and details in sequence. Back restores the selected row, scroll position and keyboard focus.

| Section | Start with | Follow a selection |
| --- | --- | --- |
| **Applications** | Running and installed apps, CPU, memory, local disk, updates, permissions, app limits | Sort by resource use, expand a release, inspect a page, review a rule or manage a worker |
| **Network** | Connection, identities, providers, service profiles, traffic, storage, compute and costs | Compare saved choices with observed use, find callers, inspect a charge or open the trusted network chooser |
| **Activity** | All activity, messages and subscriptions, disclosures, privileged actions, decisions and outcomes | Expand an action, inspect a request and reply, follow an item across apps or explain why access was allowed |

Label the scope above every list. A Notes **Network** tab shows traffic for the selected release or page. The top-level **Network** section covers the active desktop context. Following a provider across applications visibly removes the app restriction. Back restores it.

## Implementation sequence

### 1. Follow one real save through both views

- [x] Add a host route for the full workspace. Reuse the [Inspector](../runtime/tn-app/src/desktop/inspector.rs), its bounded history and private display channel. Keep the foreground page separate from the object under investigation. Opening the workspace costs no guest worker and leaves drafts and pending invocations intact.
- [x] Build the section navigation, object list and details from shared tabs, split panels, sortable live tables, filters and expandable trees. Use the same selection and commands in [GTK](../runtime/tn-app/src/desktop/console/window.py) and text mode. Preserve F10 → Inspect and the line command `inspect`.
- [x] Bind navigation to stable object and event IDs within one context. Keep the full workspace on the chosen investigation until the participant changes it. Returning to the compact Inspector follows the foreground page. On a real Running or Ctrl+Tab switch, keep its tab and drop the previous app’s selection, search and history. Reselecting the same page preserves them. Explicit All activity stays global.

**Exit check.** Repeat the opening story from a [real Notes save](../docs/applications/managers.md#inspect-a-save) in both displays. Verify the new revision independently. Insert events and change sort order during the trip. An evicted event shows as expired. It can never silently select its successor.

### 2. Compare application performance and manage resources

Open **Applications → Running** to see which app is busy. Sort **Installed** by local disk to find what still takes up space after the workers close. Show the figures directly in the list and in the selected app’s Overview. These sample readings illustrate how two Reader pages share one release.

~~~text
Application       Status       CPU % ↓     Memory     Local disk
▾ Reader          Running         24.0     82 MiB        146 MiB
    Page 4        Running                  50 MiB
    Page 7        Waiting                  32 MiB
  Notes           Running          1.2     21 MiB          4 MiB
  Publisher       Suspended        0.0     34 MiB         18 MiB
~~~

- [x] Group running pages by release. Refresh visible measurements on a bounded timer and sort by numeric values while keeping selection and focus on the same object. In narrow layouts stack the readings under the app name. Support the same comparisons in text mode.
- [x] **CPU** shows worker CPU time over the measured wall-clock interval, with 100% equal to one core. Count the [release total](../runtime/tn-app/src/desktop/capacity/menu.rs) once across pages. In Performance show recent samples, CPU time, budget, runnable wait, scheduling delay, frame times and service waits so a slow save can be traced to its cause.
- [x] **Memory** shows resident memory (RSS) per worker and the sum for the release. Explain that workers can share resident pages. Separate live state size and configured limits from measured use. Keep suspended workers visible.
- [x] **Local disk** shows allocated space attributable to the app. Break it down in Storage by installed package, private data, drafts and offline cache. Count each allocation once, list shared storage separately and scope private data to the current network and persona. Keep [logical sizes](../runtime/tn-app/src/desktop/work/usage.rs) separately labelled when physical allocation is unavailable. Exclude memory-only drafts and remote storage.
- [x] Add filesystem allocation measurements to the existing logical counters. Update them when installations or stored data change. Reconcile existing files outside the redraw path using metadata only. Mark partial readings, show the sample age and use a dash for unavailable values. Follow the [desktop budget rules](../docs/decisions/0104-desktop-budgets.md) and keep measurements inside the host.
- [x] Connect Running and App limits to the existing [worker controls](../runtime/tn-app/src/desktop/managers.rs). Distinguish release CPU totals, per-worker memory and per-page state. Keep Favor, Suspend, Resume and confirmed Close bound to the displayed instance, generation and release.
- [x] Reuse trusted inventory and release reviews for Installed, Updates, requested permissions, private storage and application links. Preserve paging, starter and participant distinctions, explicit online checks, rollback, offload and deletion reviews. The host can display the inventory directly. Disclosing it to any guest still requires separate consent.
- [x] Link the seven Inspector tabs to their corresponding objects. Show which rule applied at the time of an event, what would happen now and where to review or change the rule.

**Exit check.** Compare busy, idle and suspended workers against independent CPU and RSS samples. Open two pages of one release and verify the totals. Grow a persistent draft, close the app and confirm its disk usage remains in Installed while live CPU and memory disappear. Compare storage with filesystem allocation before and after removing the draft. Check shared files, missing samples and persona changes.

At the worker limit, suspend and resume Notes with its draft intact. Reject a stale close, then confirm a fresh close. Reach Installed, Network, Activity and host recovery without starting a manager guest or granting inventory access.

### 3. Connect network choices to observed use

- [x] Move connection settings, provider choices, storage, traffic, compute and costs into Network. Keep configuration and network changes in trusted controls. Refresh reads local evidence without contacting a provider.
- [x] Derive app, provider and activity views from the same [traffic observations](../runtime/tn-app/src/desktop/management/infrastructure.rs). Include closed releases. Show unattributed traffic separately in Network and explain gaps in coverage. Distinguish saved pins, verified offers, attempted contacts, sent frames, replies and verified outcomes. Show profile definitions alongside observed schemas, frame sizes and elapsed times.
- [x] Link identities by role, including persona, circuit actor, record signer and receipt issuer. Follow explicit resource and collection references across apps. Connect a simulated charge to the order, agreed terms and verified receipt when available. Keep ceilings, quotes and actual charges separate.

**Exit check.** Use two callers of one provider and reconcile the filtered totals against the same events. Try an unused pin, recording off, an offline desktop, a lost reply and a pending order. Unknown values stay unknown. No refresh sends a probe.

### 4. Move Observer’s functions into Activity

- [x] Route All activity, Permissions and Inspect Trust to the appropriate list or evidence panel. Include [temporary desktop](../docs/decisions/0106-disposable-desktop.md) automatic answers with their original limits and provenance. Distinguish granting authority, delivering data and verifying acceptance.
- [x] Preserve [capture and breakpoint boundaries](../docs/decisions/0107-application-inspector.md). Carry only metadata between views. Keep the one-message Notes preview in its original private GTK inspection and clear it on exit. Continue once still requires ordinary host, agent and provider checks. Hide inspection controls during exclusive reviews.
- [x] Enforce network and persona scope before following any link. On context change retire history, selections, previews, pauses and pending commands. Keep private evidence out of guest replies, A2UI, logs and saved layouts.

**Exit check.** Follow a refused handoff, a revoked rule and a repriced order. Check for unintended deliveries, signatures or purchases. Switch contexts while inspecting an identity and replay an old selection. No previous details or authority survive.

### 5. Remove Application Manager, Network Manager and Observer

- [x] Give fresh GTK sidebars **Networks**, **Running** and **System** groups. Keep **Applications** as the launcher and **Resources** as the browser. Add **System Manager** under System. Make the same destinations reachable by keyboard and in text mode.
- [x] Replace the [embedded manager](../tests/fixtures/application_studio.rs) in guest consent tests with a minimal test-only caller. Move desktop and terminal scenarios to System Manager. Remove the [demo’s automatic manager installation](../tests/fixtures/desktop.py).
- [x] Delete both reference guest projects, signed bundles and generated artifacts. Update the [guest workspace](../applications/Cargo.toml), lockfile, fixture builds and [presentation traces](../tests/application-runtime/presentation-traces.json) together. Remove the built-in Observer page, menu entry and shortcut.
- [x] Migrate [saved sidebars](../runtime/tn-app/src/desktop/sidebar.rs) before filtering unavailable packages. Replace the first retired entry with System Manager and drop duplicates. Preserve unrelated pins, order and explicit removals. Recognize the old signed managers by exact release identity. Keep the built-in Applications launcher, unrelated same-name packages and the separate `Observe` snapshot fixture intact.
- [x] Include removal of previously installed reference bundles through [operator release controls](../runtime/tn-app/linux/README.md#release-admission) in the upgrade procedure. Never transfer guest approvals to System Manager.
- [x] Preserve the `applications` feature boundary and [private view intents](../docs/decisions/0105-manager-views.md). Direct valid requests to System Manager and return only acknowledgement or refusal. Keep F10 recovery, Manage applications, App limits and Network connection available with broken Home or a full worker pool.

**Exit check.** Test fresh installs and upgrades from profiles with any combination of the three old entries. Repeat the migration and restart. Verify that System Manager appears at most once and none of the three remains available as a separate app in the catalogue, sidebar editor or menus. Exercise all three sections, cancel a network switch and recover an invoked editor. Check that the native installation still builds [independently of signed packages](../docs/decisions/0087-application-builds.md).

## Verification and handoff

- [x] Extend the [manager](../tests/application-runtime/managers.py), [graphical](../tests/application-runtime/graphical.py) and [desktop launcher](../tests/application-runtime/desktop_launch.py) scenarios as each stage lands. Exercise keyboard-only navigation, focus return, a 375-pixel window and a narrow terminal. Repeat the [full-session measurement](../docs/experiments/local-applications.md#inspector-with-a-full-session) with live inserts and compare responsiveness and retained state.
- [x] Follow the [sandbox build and run instructions](../tests/sandbox/README.md#check-local-applications). Start with `apps managers`, then cover `resources`, `desktop`, `desktop-launch`, `graphical`, `inspector`, `notes`, `roundtrip`, `orders-full`, `activity`, `compat` and `distribution`. Run the [development, architecture and independent build checks](../CONTRIBUTING.md#choose-checks).
- [x] Update the participant walkthrough, desktop shortcuts, host contract and test instructions alongside each shipped path. [Record any change to lasting ownership or compatibility constraints](../CONTRIBUTING.md#record-architecture-decisions) before retiring the old path. Track evidence and outstanding gaps here.

## Verification record · 25 December 2026

[ADR 0108](../docs/decisions/0108-system-manager.md) records the ownership and migration decision. The [upgrade procedure](../docs/architecture/migration.md#system-manager) gives the two retired digests and the operator commands.

| Question | Evidence |
| --- | --- |
| Did the save succeed? | [Window check](../tests/application-runtime/managers.py) and [keyboard check](../tests/application-runtime/inspector.py) read an existing note and submitted a replacement. Each followed the provider and circuit identity back to Submit. A separate client read the replacement. The keyboard run also listed revision 2 after resizing from 116 to 52 columns with the operator stopped during Save. |
| Did the selection survive? | [Inspector tests](../runtime/tn-app/src/desktop/inspector.rs) insert events, change order and expire the selected sequence. The [GTK test](../tests/application-runtime/window.py) switches between table and details at 375 pixels, widens to 1,050 pixels and keeps the selected page with its release through numeric sorts. The [sidebar check](../tests/application-runtime/desktop_launch.py) returns to a draft and restores the Activity selection after switching applications. |
| What did the workers cost? | [Independent process and file readings](../docs/experiments/local-applications.md#worker-and-storage-comparisons) covered two pages, idle and suspended intervals and a 16,384-byte draft allocation after close. [Storage tests](../crates/trust-local-storage/src/lib.rs) cover shared files and scope. The [full-session comparison](../docs/experiments/local-applications.md#inspector-with-a-full-session) records both latency and host RSS on application build `202873def401a7d2`. |
| Can another app see the investigation? | The [test-only caller](../tests/fixtures/applications/inventory.rs) requested the private view and received only acknowledgement. Inventory required a separate grant. The [handoff check](../tests/acceptance/local_applications/handoff.rs) refused the proposal before starting the editor and preserved the read review after Continue once. Promotion, worker loss and restart cleared the one-message preview. |
| What crossed the network? | Notes and Resources totals matched one provider. Refresh and declined link reviews left the audit unchanged. [Network tests](../runtime/tn-app/src/desktop/inspector/network/tests.rs) distinguish unused pins, closed callers, lost replies and pending orders. [Orders](../tests/application-runtime/orders.py) cover changed terms before signing. The desktop rejected an old identity selection after switching context. |
| Can the desktop recover? | With two worker slots occupied, the host suspended Notes, resumed its draft and rejected a stale close. The desktop checks exercised failed Home, cancelled network selection and an invoked editor. All eight combinations of retired shortcuts were opened twice. The first retired position and unrelated pins survived, including the choice to remove all three. |

### Checks

- The IPC launcher passed `spec --development` and `architecture`. The [independent builds](../tests/architecture/README.md#build-each-side-in-isolation) produced a native installation without signed packages and rebuilt the guest workspace and the isolated inventory caller.
- [Application checks](../tests/application-runtime/README.md#follow-a-running-application-to-its-network) passed for `managers`, `resources`, `desktop`, `desktop-launch`, `graphical`, `inspector`, `notes`, `roundtrip`, `orders-full`, `activity`, `compat` and `distribution`. The last build pair was `e7e7dc3a40296441` for acceptance and `af18e0586af3d3f8` for applications.
- All 104 focused desktop tests and seven ordinary local storage tests passed. The separate full-filesystem test requires its tmpfs harness. Formatting, Clippy for both packages and local Markdown links passed.

### Limits of the readings

The measurements cover the local desktop and its retained events. Unattributed traffic stays separate. Shared encrypted profile blocks cannot be assigned to one release or persona. Storage shows logical bytes and marks partial totals. The response times exclude GTK painting.
