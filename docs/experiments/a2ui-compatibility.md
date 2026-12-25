# A2UI on the native desktop

24 December 2026 · [Profile and offline vectors](../../guest-kit/compat/a2ui/README.md) · [Host contract](../architecture/host-interface.md#local-a2ui-interchange) · [Migration plan](../../plans/a2ui-compatibility.md)

## Two independent directions

The [producer](../../tests/application-runtime/a2ui_import.py) sent the shopping list on two anonymous pipes. It never loaded a guest or opened a participant profile. Editing the item updated its echo. Add sent the two declared values, including the Arabic second line, to the producer. Its reply inserted the item in the list and removed Add. A replay could no longer add an item. A batch with the wrong surface on its second update left the first update invisible.

A second producer reused a button ID for a different event while a second activation was waiting. The line display retired the old handles. The terminal discarded the queued Enter before showing the reply. Neither delivered a second event. In the window, GTK and JavaScript checks, a shortcut changed the public feed destination while a local draft was present. The shortcut received no text. The next Post carried only the original model value. The [Rust tests](../../crates/trust-app-runtime/src/a2ui/tests.rs) recovered the displaced draft locally and retained an unrelated edit.

In the other direction the [consumer](../../guest-kit/compat/a2ui/consumer.py) read the A2UI message alone. The [service test](../../tests/application-runtime/a2ui_export.py) separately compared its reconstructed controls and the host's private frame. The first Notes edit added an unsaved status. That stopped the original Save. A new Save reached the same review as a native click. Refusal left the draft intact and the collection empty. Approval wrote one revision. An expired ticket wrote none. Reader recovered both lines of each of the two posts sent through Publisher, one through each input path.

Only the trusted test display sees the full window stream. The exported projection contains no permission choices or host decisions. The ordinary display does not send this additional copy of the form. The [drawing cases](../../guest-kit/compat/a2ui/graphics/README.md) use simulated selection and a real text alternative. The JavaScriptCore check uses in-memory elements. Neither a live browser nor a hardware drawing backend was part of this trial.

## Signed applications

Run `apps forms` with the [IPC launcher](../../tests/sandbox/README.md#check-local-applications). The [matrix](../../tests/application-runtime/a2ui_matrix.py) compares the [case keys and complete signed package digests](../../tests/application-runtime/presentation-traces.json) with the application workspace and inspected packages. Application Manager and Network Manager each receive a separate temporary approval. Each row uses `urn:trust-network:a2ui:forms:1`. The digest prefix identifies the exact entry in the case file. Field and button IDs are in interaction order, including repeated activations.

A native match checks the proposed operation at each turn. An exchange match also requires an independently reconstructed view and bindings, identical input events and a second worker producing the same frames, proposals and private state. Refusals here are scripted host replies. Private state stays on the test side of the comparison.

The 21 signed packages exercise 149 frames, 61 activations, 9 edits and 25 refusals. The two managers can request [private host views](../decisions/0105-manager-views.md). Their buttons travel in the form. The host keeps the connection details and per-application readings.

| Application | SHA-256 prefix | Frames | Roles | Edit | Activate | Reply | Native | Exchange |
| --- | --- | ---: | --- | --- | --- | --- | --- | --- |
| notes | `e3f1924d4dbcaf27` | 6 | Button, Heading, Label, List, Multiline, Section, Status | 7 | 11, 9 | Denied | matched | matched |
| quill | `c7cbbfc9fca55eaf` | 8 | Button, Label, TextField | 41 | 42, 42, 43 | Denied, Cancelled | matched | matched |
| caller | `5ebaed8f591365ea` | 5 | Button, Label | — | 1, 5 | Denied | matched | matched |
| sidebar | `53b999cb4faab5e6` | 5 | Button | — | 6, 74 | Denied | matched | matched |
| shortcuts | `84bfb1807a021031` | 5 | Button | — | 100, 101 | Denied | matched | matched |
| resources | `8dc972c463053c0f` | 5 | Button | — | 1, 2 | Denied | matched | matched |
| applications | `7e81081dffe4af36` | 13 | Button, Heading, Status, TextField | — | 1, 100, 2, 7, 8, 9 | Cancelled, Unavailable | matched | matched |
| networkmanager | `7d79b506ab0089da` | 11 | Button, Heading, Status | — | 1, 2, 3, 4, 6 | Denied | matched | matched |
| publisher | `6029110224e37cbb` | 10 | Address, Button, Heading, Label, Multiline, PublicFeed, Status, TextField | 118, 116 | 26, 26, 20, 21 | Denied | matched | matched |
| reader | `a699494171d81954` | 4 | Button, Details, Status, TextField | 100 | 2 | Cancelled | matched | matched |
| gazette | `ea461076019f7c96` | 6 | Button, Label, List, Status, TextField | 100 | 2, 1003 | Denied | matched | matched |
| chat | `c6c3a47e499ee9ce` | 6 | Button, Heading, Multiline, Status | 1 | 2, 10 | Denied | matched | matched |
| files | `6459ee58a5e6d014` | 11 | Button, Heading, List, Section, Status | — | 1, 1, 1, 100, 91 | Denied, Cancelled, Cancelled | matched | matched |
| viewer | `6adabaf91deeaef0` | 5 | Button, Heading, List, Section, Status | — | 1, 15 | Denied | matched | matched |
| wave | `7020c2f04b345791` | 5 | Button, Heading, List, Section, Status | — | 1, 15 | Denied | matched | matched |
| player | `6f82a0457bfc777b` | 6 | Button, Label | — | 1, 101, 2 | Denied | matched | matched |
| screenings | `3ad3d2f7534f4158` | 6 | Button, Label | — | 1, 101, 2 | Denied | matched | matched |
| sessions | `7857db7e13b7d61a` | 7 | Button, Label | — | 1, 2, 3 | Denied | matched | matched |
| crop | `114e9dc6465ad050` | 10 | Button, Label, TextField | 10 | 1, 2, 3, 4 | Denied | matched | matched |
| square | `ff47f86a4d5450e6` | 9 | Button, Label | — | 1, 2, 3, 4 | Denied | matched | matched |
| panels | `5196ee39791e3924` | 6 | Button, Label, TextField | 101 | 1, 3 | Denied | matched | matched |

### Checks against services

- [Notes](../../tests/application-runtime/notes.py) sent one list request on reopening with a remembered grant. A redraw sent none. No read or submit occurred before selection. Revising the older note changed its body and advanced its revision once. The other record stayed identical. The test also withdrew automatic writes while retaining reads and recovered a draft. The [two Homes](../../tests/application-runtime/roundtrip.py) drove both Notes and Quill through Create, Edit and return. The caller's read could be refused.
- [Desktop recovery](../../tests/application-runtime/desktop_check.py), [preferences](../../tests/application-runtime/preferences_check.py), [localization](../../tests/application-runtime/localization.py) and [distribution](../../tests/application-runtime/distribution.py) checked shortcut choices, changed releases, missing Homes and the manager's own approvals.
- [Presentation](../../tests/application-runtime/presentation.py) checked the exact copied link and restart after an interrupted post. [Channels](../../tests/application-runtime/channels.py) exercised three clients, private replies, shared reading state and recovery.
- [Files](../../tests/application-runtime/files.py) exercised selection, cancellation and authorized handoff. [Playback and jobs](../../tests/application-runtime/activity_check.py) checked which work continued and [Wave](../../tests/application-runtime/playlist.py) resumed the same recording. The [screening trial](../../tests/application-runtime/live.py) declined delivery charges, rejected a price change before dispatch, paused and resumed playback, and checked the final settlement against acknowledged bytes.
- [Image editors](../../tests/application-runtime/images.py) saved recipes, declined export and then exported separately. [Panels](../../tests/application-runtime/orders.py) refused a purchase when the quoted price changed from 49 to 48 during review, even though the new price was cheaper. There was no new signature or outgoing order. The test then reconciled a purchase after a lost reply.

## Cost per edit

The [measurement](../../tests/application-runtime/a2ui_export.py) uses the same signed package, host, warm worker and input text on an AMD Ryzen AI 7 350. Run `apps presentation` for the four samples. Each row covers 30 edits after one warm-up on build `62a8eba365639d6e`. Other application tests were running during the sample. Time starts before writing the change and stops after reading and decoding the next frame. It excludes GUI painting. Peak memory is the desktop process's Linux VmHWM, excluding the worker and Python consumer. Sizes are compact UTF-8 JSON bytes for the last frame, including its newline. The extra projection sits alongside the native controls in the trusted test frame.

| Application | Channel | Package bytes | Control bytes | Projection bytes | Frame bytes | Peak KiB | Median ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Notes | `--view-stream` | 75831 | 454 | 0 | 1133 | 19908 | 0.269 |
| Notes | `--a2ui-stream` | 75831 | 454 | 1350 | 2491 | 20064 | 0.413 |
| Publisher | `--view-stream` | 133373 | 387 | 0 | 1184 | 19608 | 0.607 |
| Publisher | `--a2ui-stream` | 133373 | 387 | 1533 | 2725 | 19996 | 1.145 |

For comparison the original Notes 1.1.0 editor on this machine used 284 control bytes and a 963-byte native frame. Its native sample peaked at 19,376 KiB with a 0.184 ms median. Adding its 1,087-byte projection gave a 2,058-byte frame, 19,752 KiB peak and 0.634 ms median. Other builds were running during that earlier sample. Frame size also varies slightly with the number of digits in a random ticket.

The baseline uses the existing native window protocol on the same unoptimized IPC build. The second path includes constructing and encoding the A2UI projection on every edit. It measures the cost of enabling exchange. The separate Notes layout change raised the signed package from 75,053 to 75,831 bytes. The interchange added no Cargo dependencies and no guest imports. JavaScriptCore and Ajv are optional test tools.

## Reproduction

With a copy of the [standalone kit](../../guest-kit/README.md), run `python3 -B compat/a2ui/check.py`, `python3 -B compat/a2ui/consumer.py` and then `python3 -B compat/a2ui/producer.py /path/to/tn-app`. The same commands work after extracting the [compatibility archive](../../tests/architecture/compat/README.md#compare-two-hosts). The first checks the vectors offline. The second reconstructs Notes and Publisher and generates their actions. The third needs only the native executable and the supplied Python example. It has no service rights.

Two builds of the [archive](../../tests/architecture/compat/bundle.py) gave SHA-256 `a9d08193e87e235d511409de3103dbce9fb44e713c817c24c2056497287c1b41`. Extracting into an empty directory, using Rust 1.89.0 with a populated dependency cache and running `./build.sh` and `./build.sh errand` reproduced Hello and Errand. The three Errand tests, shopping producer, Notes and Publisher consumer, and optional Ajv checks passed there. The signed test compares both examples with the full live projection and the outbound action, substituting only the surface identifier.

The [Errand build](../../tests/application-runtime/errand/README.md) copied the kit to a fresh directory and reproduced its 65,724-byte component. The frozen display trial signed it with a disposable key after fixing the host and worker digests. Add stored the reminder privately. Edit brought it back after a restart. A delayed activation did nothing.

## Accessibility

The [GTK check](../../tests/application-runtime/graphical.py) caught a class-wide change to label roles. Setting each role when constructing that widget kept headings and statuses distinct. The display retained focus and selection across zoom and bound-text updates. The terminal used keyboard input and the localization check exercised narrow windows, translated captions and right-to-left text.

The [Orca trial](../../experiments/local-applications/presentation/accessibility.py) used a private X display, AT-SPI and the GTK speech generator in Journal and Compact. In each theme, 16 focus stops passed, including both decisions on protected reviews. The AT-SPI tree exposed Editor, New note, Save and Navigation in order. Orca identified the draft field, read its current line and identified Save note as a button. Querying the status produced “Unsaved changes status bar Unsaved changes”. That direct query repeats the status. For a normal edit the GTK display now sends a low-priority announcement without moving focus. A listener on the private AT-SPI bus received exactly one “Unsaved changes” across the edit and a redraw in each theme. The test measured events and generated text. A listening session remains open.

Use the [private display and accessibility bus](../../tests/application-runtime/README.md#check-the-graphical-desktop) for announcement tests. The GTK 4.24 test backend crashed on the announcement call. The headless Broadway checks use their original `GTK_A11Y=none` setting and inspect widget roles directly.

## Participant observation

The participant expected the latest notes to appear on opening and found a separate load click surprising. They wanted the controls divided into recognizable sections. [Notes 1.2.0](../../applications/notes/src/lib.rs) groups the list, editor, save result and navigation. With remembered listing access, [the host](../decisions/0103-list-on-open.md) now asks for the list once on launch. A recovered draft takes precedence. First-time access still needs a decision. The order reflects recent reads and saves on this profile within the returned set of up to 32 references.

After the layout change, the participant reported that the screen made more sense and they could see their notes.

For the remaining exercise, use a fresh profile in the [three-desktop lab](../../tests/netlab/README.md#try-three-live-desktops). Give the participant invented notes and no tour. Ask them to save a new note, reopen Notes and change one earlier note. Then ask where the note went and what access they authorized. Record the answer and any wrong turns separately from the service records.
