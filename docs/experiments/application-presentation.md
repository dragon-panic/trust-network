# One post on two desktops

## Feed selection and feedback

On 23 December 2026 Dragon said the post prompt was trying to cover too many cases. He wanted to choose where to work, answer those questions when creating a feed and then post repeatedly. He chose one explicit public action while the terms stay the same.

On the visual design, Dragon said “from a UX perspective it looks nice, with colors, padding and clear buttons/headers/sections.” The feedback identifies what looks clear. The [unaided exercise](#participant-exercise) still needs observations of someone using the controls.

The original [personal composer](../decisions/0081-personal-feed.md) asked about checking and saving, sharing any private server locations, releasing the post and adding it to the feed. The [revised composer](../decisions/0083-feed-setup.md) starts with the destination.

| Decision | What happens |
| --- | --- |
| Choose **Personal feed** or create a named public feed | The host checks the feed. A private server location gets a separate disclosure review. Declining keeps the composer closed. Sharing a location does not publish any posts. |
| Choose **Post publicly to Personal feed** | The host checks the displayed draft and destination, saves and releases the work and adds it to the public feed. The signing agent keeps its own policy. |
| Another desktop changed the list before this post | The host pauses before sending the text. Cancelling keeps the draft local. |
| Another desktop changed the list after the work became public | The host checks the new list. Cancelling leaves the post public by link. Resume in the same feed with unchanged text. |

The [three-desktop lab](../../tests/netlab/README.md#send-your-first-post) starts with empty collections, isolated profiles and scripted operator and agent approvals. After an uncertain write, choose **Check last submission** before continuing.

**Show my feed link** asks to reveal Mira's permanent address to Publisher. Nobody receives a message. Before interface 0.10.0, Publisher broke the result into labels of up to 44 bytes. Manual copying [required cleanup](../../plans/permissions-master.md#current-handoff). The lab's **Ctrl-b**, **Shift-M** shortcut pastes a known address and bypasses this problem.

On Jo's **Home**, paste into **Reader → Address**. Choose **Read public edition or work** and approve the lookup, which reveals interest. Choose **Open post 1**, check public access and approve delivery of text to Reader. Mira grants Jo nothing individually. After Mira posts “Come see the roses.” the same feed address lists **Open post 2** first.

## Signed terminal transfer

On 23 December 2026 the Linux host, worker, signed applications and independent host moved together to [interface 0.10.0](../architecture/host-interface.md). An offline rebuild with Rust 1.89 reproduced the components and Letter. The signed declarations kept their requested permissions and offers. Follow the [participant instructions](../applications/tn-app.md#post-to-your-personal-feed) to try it.

| Automated exercise | Evidence and limit |
| --- | --- |
| [Signed guest checks](../../tests/application-runtime/publications.py) and [independent host](../../tests/architecture/compat/src/presentation.rs) | The 205-byte address remained one read-only value. A plain message with identical bytes stayed a message. The draft survived refusal. Reader proposed the exact address only on activation. These tests supplied the reply. |
| [Publisher and Reader with local services](../../tests/application-runtime/reader_services.py) | Refusal gave Publisher no address. A queued answer and a pasted answer across a resize left the review open. Ctrl-Y after approval produced the original bytes. Lee pasted them into Reader and opened the edition. Line mode also transferred the address in process without the terminal clipboard. |
| [Private tmux server](../../experiments/network/lab/test_desktops.py) | A simulated Mira wrote a distinct link. Jo received an exact bracketed paste. No clipboard write reached the outside terminal. |
| [Three desktops over veth](../../tests/netlab/README.md#check-the-desktop-lab) | Three publishers and six cross-desktop reads used copied line records. Three additional 64-column terminals passed real clipboard writes to other Readers. Jo opened Mira’s feed, Lee opened Jo’s and Mira opened Lee’s. The test relayed the bytes directly between pseudo-terminals. It did not use a system clipboard manager. |

The tests used scripted input and disposable identities. Use of the terminal with a screen reader remains open. The [Orca exercise](#automated-results) covers GTK.

## Screen evidence and proposed terminal order

Read each row from left to right. Tab visits interactive controls in reading order. A review takes focus and returns it to the initiating control on cancellation.

| Screen | Reading order | Who supplies the information |
| --- | --- | --- |
| Publisher | Choose or create feed → audience → draft → publish or resume → result → show link → copy | [Publisher](../../applications/publisher/src/editions.rs) owns the draft. The [host](../../runtime/tn-app/src/desktop/publications/feed.rs) checks the audience and revision and [supplies the address](../../runtime/tn-app/src/desktop/publications/editor.rs). |
| Reader | Address → open → entries → text → save or refresh → settings | [Reader](../../applications/shared/reader.rs) chooses controls. The [host](../../runtime/tn-app/src/desktop/publications/reader.rs) verifies the work. A saved follow needs manual refresh. |
| Files | List → selected revision → details → handoff or share | [Files](../../applications/shared/files.rs) shows rows. The [host](../decisions/0061-desktop-file-access.md) checks the selected reference. |
| Review | Persona → requesting app → effect and recipient → consequence of stopping → cancel or approve | The [host](../decisions/0057-desktop-intents.md) owns the live request and decision. It cannot establish who kept a copy. |

The design study simulates a private grant to Jo. The [actual Files exercise](../applications/files.md#give-jo-a-link) separates publishing a share, granting access and sending the protected link. File import lies outside the three-desktop lab.

These screens suggest groups with headings, text, editable fields including multiline text, lists, actions, status and an intact address with an explicit copy action. Keep verified identity and approval controls in the host.

## Offline design study

Open [Mira and Jo’s desktops](../../site/desktop/walkthrough.html) from the desktop prototype’s **Prototype guide**. Switch between **Journal** and **Compact**. Everything except copying text stays in the tab. A reload discards the exercise. The simulation uses synthetic accounts, an in-memory list and a private reading collection chosen in advance. No host, agent or provider runs in this study.

1. Type a **Feed name**, choose **Set up feed** and review **Create feed**. Write a short post and choose **Post publicly**. Try **Switch feed** and make a second feed. Each keeps its own draft and address.
2. Choose **Show my feed link** and **Copy feed link**. The copy button attempts to write the fictional address to the system clipboard. **Paste demo link** works inside the study even if the browser blocks clipboard access.
3. Switch to Jo's **Reader**, paste, read the feed and open the post. Decline the text handoff once. Then read it and choose **Follow privately**.
4. Try **Check when Reader opens**. Refuse once, enable it and return to Reader. Switch it off. This option exists only in the study. The installed host checks follows when you request a refresh.
5. Back in Publisher use the missing reply checkbox, add a second post and check the last submission. In Reader check the list before and after **Refresh public follow**.
6. Simulate another post arriving during the next update. Cancel adding the new post. Check that it stays public by link and the other post remains listed. Choose **Review changed feed** and **Add to feed** to finish.
7. Inspect Mira's photograph in **Files**. Cancel returning a reference to Resources. Compare that decision with giving Jo access and check the second file.

| Journal | Compact |
| --- | --- |
| [Publisher at 1360 × 850](presentation/publisher-1360.png) | [Reader at 1024 × 720](presentation/reader-1024.png) |
| The host keeps the review visually distinct in either theme. | [Feed review](presentation/review-375.png) and [Files](presentation/files-375.png) at 375 × 812 |

The [browser exercise](../../tests/site/walkthrough.mjs) passed on 23 December 2026 with Node 20.20.0 and Chromium 155.0.8059.84 on Linux. Run `node tests/site/walkthrough.mjs` from the repository root with Chromium on PATH. Set `TN_STUDY_SHOTS` to an existing directory to capture each view.

Pointer runs used 1360 × 850 and 320 × 660. Keyboard runs used 1024 × 720 and 375 × 812. Both paths compared the displayed and pasted addresses exactly. The test substitutes successful and refused clipboard writes, leaving the system clipboard alone.

The browser checks caught three problems.

- Declining a separate link request hid the pending publication status. Both results now remain visible.
- Chromium’s accessible description of the review omitted the caller and the selected item. The test now checks each dialog’s name and description against the visible question, simulated host, caller, quoted subject, terms and cancellation text.
- Reopening Reader with checks enabled replaced a different address Jo had pasted. The saved list now updates without moving focus off the heading or replacing the address. The lookup names the requested feed. Cancelling leaves the previous list open.

These are browser interactions with simulated replies. The separate [terminal](#signed-terminal-transfer) and [GTK](#graphical-desktop) exercises cover transfer and service recovery. The study alone cannot tell us whether the participant understood the review.

## One composer through two renderers

On 23 December 2026 we rendered [Publisher’s first section](../../applications/publisher/src/editions.rs) in Chromium with a [typed DOM view](../../experiments/local-applications/presentation/view.mjs) and the independent A2UI Lit renderer. Both preserved the audience, the multiline draft and the publish action. Chromium exposed **Personal feed** as a heading only in the typed view.

The [replay](../../tests/application-runtime/publisher-composer.json) connects two checks. The [current comparison](presentation-and-localization.md#verification) repeats them on 0.12.0 with Spanish controls. The [worker check](../../tests/application-runtime/publications.py) loads the signed Publisher package for the installed interface and completes simulated setup and compares all eight composer controls. The [browser check](../../experiments/local-applications/presentation/check.mjs) renders the first four records, a section containing the audience label, field 116 and button 20. The four buttons outside the section stay outside this comparison. A separate eleven-node synthetic example exercises a list and a complete feed address.

Both forms produced the same two guest inputs. The worker delivered them in sequence to Publisher.

1. Change field 116 to “The roses are blooming.” followed by a newline and “Friday 🌹”. Publisher returned the draft without an effect.
2. Activate button 20. Publisher proposed `Editions.Work` at `home` with an empty entry ID, name `post`, the exact draft as text, expected revision zero and requested public sequence zero. The worker check compares the entire proposal.
3. The test supplied `Refused(Denied)`. Publisher kept the draft and displayed “Cancelled. Your draft is still here.” Both forms reproduced that message for the recorded inputs.

The browser replays these inputs against the fixture. It runs no guest and displays no recorded outcome for a different draft. The worker uses scripted replies. Neither check involves a participant decision, publication service or write.

### What crossed the boundary

The [adapter](../../experiments/local-applications/presentation/adapter.mjs) exports a complete [A2UI 1.0 surface](https://a2ui.org/specification/v1.0-a2ui/) using the [Basic Catalog](https://a2ui.org/specification/v1.0-basic-catalog-implementation-guide/). It binds a fixed draft and status, disables model export and selects the catalog by local ID. No remote catalog fetch, Markdown renderer, function calls or guest styles are needed. The experiment accepts events from this surface only.

| View or event | Basic Catalog and messages | Result |
| --- | --- | --- |
| Group and list | Column and List with ordered children | The renderer built the section. Chromium exposed a list on each side in the synthetic example. |
| Heading and text | Text | The rendered titles lost their heading roles. The pinned 1.0 Text schema offers body and caption. |
| Draft 116 | TextField, longText, value bound to `/c116` | Both textboxes had the accessible name Post. The newline and rose emoji survived. |
| Action 20 | Button with a Text child and an activate event | Both buttons were named Post publicly to Personal feed. The live host retains responsibility for authorizing publication. Only the draft appeared in the action context. |
| Status | Text with polite live updates, bound to `/c4` | The adapter reserves a local slot and uses updateDataModel to display the recorded refusal. Only the typed view exposed a status role. No speech output was measured. |
| Synthetic address | Text containing one complete value | Both DOMs preserved the exact address. A dedicated copy action and verified provenance require separate host behavior. |

Both forms edited locally with zero outbound messages until activation. Lit emitted a versioned action including the surface and source control. The adapter translated it to the recorded change and activation. Both paths rejected a second click on the same frame. This covers a single known transition. In a live host the change could remove or replace the button. The host must check the resulting view before forwarding an activation.

The local validator checks shape, UTF-8 sizes, depth, reachability and unique IDs. The adapter first checks that view, then checks generated envelopes against the SDK schemas and entries against the strict catalog. The [negative cases](../../experiments/local-applications/presentation/gates.mjs) include wrong versions, unknown approval controls, invalid variants, stale surfaces and additional context. The export has no operation to approve a request. A guest can still write misleading text. Protected host indicators and independent input handling remain necessary.

### Costs and reproduction

One run with Node 20.20.0, npm 10.8.2 and Chromium 155.0.8059.84 on Linux gave these measurements. Sizes are compact UTF-8 JSON. The four original section records took 217 bytes before mapping. Times are mean preflight checks over 200 iterations, excluding translation, DOM layout and the renderer's own state transitions.

| Representation | Bytes | Microseconds per check |
| --- | ---: | ---: |
| Publisher section as local nodes with status slot | 328 | 69 |
| Publisher createSurface with catalog ID and initial data | 831 | 479.5 |
| Synthetic example as local nodes | 746 | 60 |
| Synthetic createSurface | 1,299 | 462.5 |

The [locked experiment](../../experiments/local-applications/presentation/package-lock.json) installed 27 packages on this machine. The combined minified test bundle was 1,015,477 bytes. Ordinary builds need none of them. The renderer uses @a2ui/lit 0.17.2 and the 1.0 schemas and catalog shipped with @a2ui/web_core 0.19.0. With Zod 4.6.7's default export the generated Column schema omitted children and strict validation reported orphaned components. The [build](../../experiments/local-applications/presentation/build.mjs) resolves A2UI's Zod imports to the same package's v3 entry point. Strict validation stays enabled.

From the repository root, run `"$HOME/.local/bin/tn-ipc-test" apps editions` after [preparing the local application checks](../../tests/sandbox/README.md#check-local-applications). This verifies the replay against the signed guest independently of the experiment. For the browser half put Chromium on PATH. The first install needs an npm cache or registry access. Use `npm ci --offline --ignore-scripts --no-audit --no-fund` once the cache is warm.

```sh
cd experiments/local-applications/presentation
npm ci --ignore-scripts --no-audit --no-fund
node build.mjs
node check.mjs
```

Open [index.html](../../experiments/local-applications/presentation/index.html) locally after the build to compare the forms. Reload for a fresh activation. The comparison uses the SDK's own validation and Lit rendering. It establishes the tested subset only.

The separate [GTK check](../../experiments/local-applications/presentation/window.py) mapped a real GTK 4.24 window, inserted the same multiline text and emitted a button click that returned it intact. Run `python3 -I -B window.py` in that directory with PyGObject, GTK 4 and a local display. It closes itself. A native front end can use the installed toolkit without linking an engine or media library into the Rust host. The [service exercise](#graphical-desktop) covers the window channel and GTK interactions separately. See [the presentation decision](../decisions/0082-application-views.md).


## Graphical desktop

The [native GTK layout](../../runtime/tn-app/src/desktop/console/window.py) uses the form's groups to place a leading list of choices beside an editor. A narrow window stacks them in reading order. These captures use the real widgets with invented titles and references. The first row has keyboard focus. It has not opened a note.

| [Journal at 890 × 740](presentation/gtk-notes-journal.png) | [Compact at 890 × 740](presentation/gtk-notes-compact.png) |
| --- | --- |
| ![Recent notes beside the editor and Save section in Journal](presentation/gtk-notes-journal.png) | ![A tighter list and the same editor in Compact](presentation/gtk-notes-compact.png) |

At [375 × 812](presentation/gtk-notes-small.png) the list scrolls inside its section. The [widget check](../../tests/application-runtime/window.py) narrows and widens a focused editor and checks the column order in both writing directions.

On 23 December 2026 the Linux [GTK renderer](../../runtime/tn-app/src/desktop/console/window.py) used the same host and signed components as the terminal. The following pictures show the real widgets with a scripted draft. The selection is still active after changing appearance and zoom.

| [Journal at 820 × 710](presentation/gtk-journal.png) | [Compact at 375 × 580](presentation/gtk-compact.png) |
| --- | --- |
| ![Light Publisher composer in Journal](presentation/gtk-journal.png) | ![Narrow dark composer with a text selection and a theme preview](presentation/gtk-compact.png) |

### Automated results

Follow [the check instructions](../../tests/application-runtime/README.md#check-the-graphical-desktop) to repeat the exercise. The host used the [installation inventory](../../runtime/tn-app/linux/reviewed.json) and the restricted Wasmtime worker. The release package SHA-256 prefixes were `f28cae06a90a` for Publisher, `a66418d7aa2c` for Reader and `1821d575821c` for Files.

- The [local display test](../../tests/application-runtime/window.py) supplied signed composer fixture data and synthetic responses. It mapped the widgets, edited a multiline draft, changed theme and zoom, kept the native selection, reordered a field and refused stale callbacks. Allow stayed disabled until the review reached its last line. A second click on the old control could not accept the next review. Clipboard writes used a test double.
- The [service test](../../tests/application-runtime/graphical.py) used a separate GTK 4 Broadway display on a Unix socket inside the IPC sandbox. It drove GTK signals, passed the resulting messages to a test build of the host and displayed its responses. No external browser or personal display participated. The terminal and window runs used the same profile and release for an address refusal, approval and copy. The guest, operation and decision records matched, as did the exact copied address.
- The [publication script](../../tests/application-runtime/presentation.py) saved a draft containing a line break, accented text and a rose. Mira switched themes during editing and review. A stale approval did nothing. Declining discovery left both collections empty. Setup sent no post. Mira switched between two drafts and posted twice using a single explicit action each time. Jo opened it, followed privately, restarted and manually refreshed after Mira’s second post. The public record contained two entries. A later post lost its release reply. A second desktop added its own entry. The first desktop reconciled the release and declined the changed list, then resumed it. Four works at revision one and four entries remained.
- The [Files run](../../tests/application-runtime/files.py) selected the same private letter under Sidebar and Shortcuts. The test read its details and backed out of the application chooser. Refresh returned to the letter. Separate runs covered a named reader, an outsider, withdrawal, existing copies, transfer expiry and loss of the worker.
- The [terminal service checks](../../tests/application-runtime/reader_services.py) covered a lost reply after acceptance, a stale approval and a mismatched exact revision. The keyboard test also switched appearance mid-draft and mid-review, checked a queued key across a resize, and rejected a pasted confirmation. The visible fallback for characters of uncertain cell width keeps the original UTF-8.

The [Orca check](../../experiments/local-applications/presentation/accessibility.py) found that a review term could take focus and still produce silence. Giving each term the accessible role of a label fixed this. With both Journal and Compact, Orca 51.2 generated speech for all seven stops on a private Xvfb display. The draft included its feed and audience. The action named the destination. Cancel and Allow included the host, persona, question and F6 hint. F6 followed by Tab reached each of three synthetic terms, ending with “Cancel to stop.” No action fired. This checked speech generation over AT-SPI. Audio playback and a person navigating by ear remain untested.

The host uses separate permissions for publishing, disclosing an address and granting file access. The scripted agent and operator inputs do not show whether someone understood those distinctions. The GTK service driver supplies the copied value to Jo’s editor directly. System clipboard managers remain untested.

### Participant exercise

The [design feedback](#feed-selection-and-feedback) changed the posting path. Keep the [earlier permissions feedback](../../plans/permissions.md#participant-feedback-on-2026-12-23) as the baseline. For a fresh round, give someone the following task without the instructions for operating the controls.

> As Mira, start a feed for the orchard. Write a short post. Leave a different draft in another feed and come back. Help Jo read the orchard post and find a second post on his next visit. In Files, inspect one item and back out before another application receives it.

Use the [simulation](../../site/desktop/walkthrough.html) in one tab or prepare [live desktops](../applications/tn-app.md#open-a-window) with a file available. Keep the tab open between visits in the simulation. Record which version, theme and input method the participant used. The [network lab](../../tests/netlab/README.md#send-your-first-post) has no Files service.

Repeat with a cancelled setup and a concurrent change during publication. Let the participant finish before asking these questions. Keep their words separate from the actions you observed.

| Ask afterward | Record during the task |
| --- | --- |
| Who can read the post? | Which feed they chose, which draft they returned to and whether they tried to grant Jo access. |
| What did Publisher learn when you asked for the link? | The prompt they saw, the choice they made and any edits needed to paste the link. |
| What did cancelling prevent each time? | The step they stopped at, what had already happened and what they tried next. |
| When would Jo see another post? | What they did on returning to Reader and whether the simulated update option was on. |

Record any help given. Repeat with the other style and a screen reader. If you revise a confusing step, use the same task again and record what changed.
