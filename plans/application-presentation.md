# Declarative views and participant themes

**Implementation plan · 23 December 2026** · [A desktop of your own](../docs/design/trust-network-desktop.md) · [Application permissions](../docs/design/trust-network-permissions.md) · [Portable host contract](../docs/architecture/host-interface.md)

Mira publishes a post. Jo copies one address into Reader and comes back tomorrow for the next post. Mira likes a spacious page with room to write. Jo wants a dense list he can work through from the keyboard. Both can change their minds about the appearance of the whole desktop without replacing a single application.

Ship that experience in the terminal and a graphical desktop using the same signed guests. Keep line mode useful for scripts and accessible text interaction. Give an independent theme author enough control to make the desktop feel different and an independent application author enough structure to make a good screen without knowing which host will display it.

## Current handoff

The [A2UI compatibility plan](a2ui-compatibility.md) proposes importing and exporting complete application views while keeping the native renderers. It covers migration of all reference applications.

The [presentation and localization plan](presentation-and-localization.md) completed the Linux trials for independent applications, renderers, themes and languages on interface 0.12.0. The [graphics plan](graphical-applications.md) proposes optional drawing surfaces and real-time sessions. The participant check below still belongs to this earlier plan.

Further publishing experiments have a [separate plan](feed-publishing.md). Use the existing workflows as presentation examples. New publishing features can proceed independently.

**23 December 2026.** Steps 1–4 are implemented. The [GTK window](../docs/applications/tn-app.md#open-a-window), terminal and line interface use one host and signed guests on [interface 0.10.0](../docs/architecture/host-interface.md). Try [Journal or Compact](../docs/applications/themes.md). [ADR 0082](../docs/decisions/0082-application-views.md) records the choice. The optional [A2UI 1.0 comparison](../docs/experiments/application-presentation.md#one-composer-through-two-renderers) replays the signed Publisher section and matches its edits and activation. Basic loses heading and status roles and does not provide our copy behavior. Keep this claim limited to the tested subset.

The [offline study](../docs/experiments/application-presentation.md#offline-design-study), [three-machine lab](../docs/experiments/application-presentation.md#signed-terminal-transfer) and [graphical service exercise](../docs/experiments/application-presentation.md#graphical-desktop) passed. The lab transferred all three Ctrl-Y payloads at 64 columns. The GTK service run covered two posts, cancellation and recovery, private follow, manual refresh after restart and Files under both Homes. The display check preserved selection through zoom and appearance changes. The two renderers share [one-use input handling](../runtime/tn-app/src/desktop/console/turn.rs).

**Verification on Linux.** After the review accessibility fix, all [handoff checks](#verification-and-handoff) passed, including the development specifications, isolation, independent host, architecture and live network run. The runtime and desktop unit tests passed (17 and 40 respectively). The [tested releases and limits](../docs/experiments/application-presentation.md#automated-results) distinguish scripted approvals, simulated reviews and real service operations. The subsequent browser run verified the accessible description of every walkthrough review and retained Jo’s unsubmitted address across a simulated update in all four layouts.

**Feed selection.** [Dragon’s feedback](../docs/experiments/application-presentation.md#feed-selection-and-feedback) changed the normal path. Choose or set up the public feed before composing. Answer the location question at setup. Use one explicit **Post publicly** action per post. Keep separate drafts and stable links. [ADR 0083](../docs/decisions/0083-feed-setup.md) limits the action to the exact text and agreed destination. Retain the interrupted and changed-list cases as recovery exercises.

**Step 5 has one item left.** Dragon liked the colours and padding and found the buttons, headings and sections clear. The [Orca check](../docs/experiments/application-presentation.md#automated-results) caught silent review terms. After the fix, Orca generated speech for each term in both themes. The [unaided participant exercise](../docs/experiments/application-presentation.md#participant-exercise) is still open, including use by ear. Record what the participant expects, where they hesitate or need help, and how they recover. Revise and repeat where needed. The installed Reader still uses manual refresh. The optional switch in the browser study tests a future interaction only.

Read [AGENTS.md](../AGENTS.md) and [CONTRIBUTING.md](../CONTRIBUTING.md). Keep this handoff and the current working guides in sync with the tree.

The [permissions trial](permissions.md#participant-feedback-on-2026-12-23) exposed two different problems. Copying a feed link meant removing whitespace. Approving Publisher's request looked like giving Jo access. A public post needs no grant to Jo. Use both problems to judge the work.

The [guest](../applications/publisher/src/editions.rs) now describes the composer and intact address through [WIT](../guest-kit/wit-host/host.wit). The [form renderer](../runtime/tn-app/src/desktop/console/style/form.rs) uses those relationships for spacing. Its [palette](../runtime/tn-app/src/desktop/console/style.rs) distinguishes roles such as caption, focus and approval. Multiline drafts use Enter for line breaks and Tab to reach the next control.

## Who decides what

| Owner | Responsibility |
| --- | --- |
| Application | Select the task, content, reading order, groups, available actions, editable values, validation and draft state. Propose effects through the existing typed interface. |
| Participant | Choose a local theme, density, text size and accessibility preferences. Keep them across application and Home changes. Restore defaults from the host even if Home fails. |
| Theme author | Supply bounded local data for typography, colour, spacing, borders and component variants. Use roles shared across applications. |
| Renderer | Choose widgets, wrapping, layout, focus, keyboard and pointer behavior, accessible names and platform conventions. Preserve the original value beneath its presentation. |
| Trusted host | Own identity, verified facts, prompts, policy, routing, credentials, dispatch and recovery. Keep protected controls recognizable in every theme and in monochrome. |

Preserve [host authority](../docs/decisions/0030-local-application-authority.md), [replaceable Home](../docs/decisions/0057-desktop-intents.md), [portable behavior](../docs/decisions/0058-portable-host-interface.md), [worker isolation](../docs/decisions/0060-application-sandbox.md) and [participant rules](../docs/decisions/0079-participant-rules.md). The [network design](../docs/design/trust-network-design.md) lets people replace the software through which they participate. Changing presentation must confer no new access. This work needs no new network protocol.

## 1. Design the walkthrough

- [x] Capture today's steps, prompts and failure states from [the live desktops](../tests/netlab/README.md#send-your-first-post). Make a reproducible offline, interactive design study with invented data, linked from the [desktop prototype](../site/desktop/index.html). Keep simulations clearly identified.
- [x] Design Publisher, Reader, Files and a host review at wide and narrow widths. Show both visual directions below. Sketch the corresponding terminal reading and focus order. Include empty, busy, denied, uncertain and recovered states.
- [x] In Publisher choose the feed before composing and put the audience beside the draft. Let Mira inspect her permanent link and copy it. In Reader put opening a link and reading the post ahead of directory settings, collection IDs and history. In Files select one item, inspect it and cancel a handoff. Use real labels and a long address.
- [x] Show who is asking, who is acting, what leaves the device, who can read it and what happens on refusal. After a concurrent change, try declining the last feed step. The post is already public at its own address. Show how to resume. Compare with one private grant to Jo and a local request to show the link in Publisher.

**Exit.** Walk through each path with keyboard and pointer. Save representative views and a table of the information each screen needs, its source and its owner. Flag any claim the host cannot substantiate. Derive the first component list from the screens.

## 2. Test the catalog against A2UI

Use the [presentation research](../docs/research/technology.md#presentation-and-interaction) and adapt the [multi-client experiment](../docs/research/experiments.md#5-use-one-action-from-a-browser-a-terminal-and-an-agent) to the composer and feed. Compare two small working implementations before changing the signed world.

- [x] Represent the same fixture as a typed view suitable for WIT and as an [A2UI 1.0](https://a2ui.org/specification/v1.0-a2ui/) surface. Start with group, heading, text, multiline input, action, list, status and one intact address. Prefer the [Basic Catalog](https://a2ui.org/specification/v1.0-basic-catalog-implementation-guide/) where it fits. Document every extension and any lost behavior.
- [x] Pin the tested spec, schemas, catalog and renderer versions. Validate both [wire messages](https://a2ui.org/specification/v1.0/schemas/) and [catalog entries](https://a2ui.org/concepts/catalogs/). Exercise an independent A2UI renderer with synthetic data. Edit a draft, activate Publish, map the event back to the same proposed operation, display a result and reject a late activation. Compare the typed path with the same inputs.
- [x] Use local catalog resolution, explicit event fields and host styling. Exclude automatic model export, arbitrary calls, external assets, executable markup and remote loading. Test unknown components, duplicate or cyclic references, oversized inputs and an attempted imitation of host approval. Refuse unsupported required behavior before acting.
- [x] Compare semantic loss, accessibility, dependencies, offline reproduction, validation cost, bytes and work per edit. Check graphical toolkit feasibility now, including [dependency rules](../tests/architecture/check.py), headless tests and a real window. Keep the trial independent of ordinary builds.

**Exit.** Publish the fixtures, results and a mapping of supported messages, components and events. Choose direct reuse, a restricted adapter or a typed local catalog. Ship interoperability for the tested subset if another renderer can complete the round trip with the same meaning and acceptable dependencies. Otherwise keep the useful concepts and document the exact mismatch. A schema check alone cannot establish compatibility. Record the choice and its consequences in an [ADR](../CONTRIBUTING.md#record-architecture-decisions) before committing to the interface.

## 3. Carry one intact address through the host

- [x] Implement the chosen bounded view in the [runtime](../crates/trust-app-runtime/src/lib.rs). Begin with the link and its caption. Carry the typed result from [disclosure](../runtime/tn-app/src/desktop/publications/editor.rs) through Publisher. Remove guest wrapping and prefix guessing on this path. Display, copy and open are separate actions. A guest-supplied address carries no verified identity.
- [x] Validate the entire frame before accepting state or effects. Bound depth, nodes, strings and total bytes through worker lifting, serialization and rendering. Reject invalid IDs, bindings and events. Preserve the last good draft. Test rejection before disclosure for unsupported required features and mismatched releases.
- [x] Version incompatible WIT changes explicitly. Update admission, worker, kit, declarations, reviewed packages, [independent host](../tests/architecture/compat/), examples and compatibility cases together under the [pre-release policy](../docs/decisions/0006-pre-release-compatibility.md). Keep the simple editor and caller working.
- [x] Extract the shared turn and prompt handling from the [console](../runtime/tn-app/src/desktop/console.rs) as needed. Bind input to instance, frame and pending review. Exercise resize, stale clicks, queued keystrokes, paste, context changes and worker loss. No redraw or theme change may submit, confirm or repeat an operation.

**Exit.** Copy the exact address from a narrow terminal into Reader without cleanup or the lab's prefilled shortcut. Offer an explicit lossless transfer when the system clipboard is unavailable. Verify byte equality, no automatic lookup, no clipboard read by a guest and no effect on cancellation. Run the same guest through line mode and exercise the new contract on the comparison host.

## 4. Render the same applications in two styles

- [x] Implement the remaining agreed controls in the terminal and a working graphical front end to the same trusted host. Render actual signed guests through the restricted worker. Keep line mode deterministic. Use native text editing, selection and accessible controls where available. Test long and non-ASCII text, wrapping, zoom, scrolling, resizes and focus restoration.
- [x] Convert the walkthrough paths in Publisher, Reader and Files. Replace guessed spacing with declared relationships. Keep advanced operations reachable. Keep specialist media and image editing on their existing paths. Remove application-specific layout workarounds as each path moves.
- [x] Ship a compact keyboard-oriented theme and a spacious editorial theme. Change hierarchy, spacing, type and component treatment as well as colour. Allow participant overrides. Provide a documented local theme example, validation, preview, persistence and a safe reset. Test malformed themes, low contrast, missing fonts and monochrome. Protect host identity, focus, warnings, review terms and refusal controls from guest or theme overrides.
- [x] Render consequential reviews from the host's live request and verified terms. Separate local disclosure, public release, adding a post to the feed and granting a named reader access. Use the [feed setup decision](../docs/decisions/0083-feed-setup.md) to combine the two releases in one explicit action when terms match. Keep agent confirmation independent. Handle changed terms, expiry, interruption and recovery without a second publication.

**Exit.** Change themes mid-draft and during a review. Preserve text, selection, focus, operation identity and the ability to cancel. Compare both renderers with the same package digests, inputs and policy. Match semantic events, proposals, refusals and outcomes. Show that a theme author can change all three applications without rebuilding them. Two renderers of one host count as one host.

## 5. Repeat the participant exercise

- [x] Mira posts, copies the link and passes it to Jo. Jo opens the first post, saves the feed, restarts and refreshes to find the second post. Show whether updates are automatic. Today's [saved follow](../docs/applications/tn-app.md#publish-and-read-an-edition) requires manual refresh. Prototype a simple on/off choice for future updates. Reserve “Subscribed” for a working subscription with a working stop action. Track any missing service work separately.
- [x] Repeat with a declined disclosure, a public post awaiting inclusion, a lost reply and a changed revision. Check the resulting records independently. Swap Home and repeat the Files handoff. Test keyboard-only use, a screen reader, narrow layout and both themes.
- [ ] Give a participant the task without a tour. Ask who can read the post, what Publisher learned, what cancelling prevented and when Jo will see another post. Record answers, missteps, prompts, copy repairs and recovery attempts. Revise confusing screens and repeat. Keep human findings separate from automated results and scripted approvals.

**Separate service work.** Before implementing automatic checks, define when the host runs a check, which lookups may disclose interest without a fresh question, how to bound costs, and how to turn checks off. Keep the saved private follow usable with manual refresh. The [publication plan](publications.md#3-make-follows-portable) covers the underlying portable follow.

**Exit.** Demonstrate the working paths against local services on both renderers and repeat the live network exercise. Require exact link transfer, no duplicate publication and no mistaken grant. Publish a reproducible walkthrough and the observed limits. Leave any unevaluated human questions open.

## Verification and handoff

Start with the smallest affected unit or fixture. For Rust use `cargo test --locked --offline -p trust-app-runtime --lib` and the affected `tn-app` target. Follow [guest reproduction](../applications/releases.md#reproduce-the-portable-guests) and review package digests before updating the installation inventory. Rebuild [offline checks](../tests/sandbox/README.md#check-local-applications) with `python3 -B tests/sandbox/build_spec.py --apps` after compiled or reviewed inputs change.

Run relevant checks incrementally through the installed launchers as directed in [AGENTS.md](../AGENTS.md). Include these before handoff.

```sh
node tests/site/walkthrough.mjs
"$HOME/.local/bin/tn-ipc-test" apps forms desktop publications files compat releases isolation
"$HOME/.local/bin/tn-ipc-test" apps installed mixed
"$HOME/.local/bin/tn-ipc-test" apps presentation graphical
python3 -I -B tests/application-runtime/window.py
"$HOME/.local/bin/tn-ipc-test" experiment experiments/local-applications/presentation/accessibility.py
"$HOME/.local/bin/tn-ipc-test" spec --development
"$HOME/.local/bin/tn-ipc-test" architecture
"$HOME/.local/bin/tn-net-test" probe mixed
"$HOME/.local/bin/tn-net-test" desktops-check veth
```

Build current [desktop lab programs](../tests/netlab/README.md#try-three-live-desktops) before the network run. Keep the live regression that transfers the actual Ctrl-Y bytes, separate from the shortcuts that inject known addresses. Use [the graphical test instructions](../tests/application-runtime/README.md#check-the-graphical-desktop) for the optional GTK dependencies and separate display run. Keep [ordinary checks independent of experiments](../docs/decisions/0071-ordinary-checks.md).

Update the host contract, guest tutorial, theme guide, installation and participant instructions. Record measurements and compatibility limits in [experiments](../docs/experiments/), link lasting decisions from the [documentation map](../docs/README.md), verify examples and links and run `git diff --check`. Report the tested releases, environments, real and simulated operations, participant evidence and unfinished work.
