# Moving the draft in GTK

On 23 December 2026, moving a field by one row cost Mira the name of the feed and the warning that anyone could keep her post. Orca generated the following speech in both Journal and Compact on a private Linux display.

| Focus in the [GTK renderer](../../applications/tn-app/src/desktop/console/window.py) | Orca output |
| --- | --- |
| Draft in the [composer fixture](../../tests/application-runtime/publisher-composer.json) | Post text Personal feed. Anyone can read and keep these posts. |
| Same draft after inserting a status above the group | Post text |
| Post action in the original group | Post publicly to Personal feed button |
| Files membership question | Replace or reorder members [yes/no] text opens popup |
| Default answer on the Files publication confirmation | No button Host review. Mira. Publish this description and ordered membership |

The [Orca exercise](../../experiments/local-applications/presentation/accessibility.py) held the public action constant in two synthetic GTK frames and moved focus with the field. This isolates GTK’s index check. The [original Rust host](presentation-composer-baseline.md) would also have lost the gesture. A separate synthetic review retained the persona, question and F6 hint on both decisions. F6 and Tab reached each of three terms. No control submitted an action. This checks AT-SPI and speech generation. Listening and navigating by ear remain open.

## Asking Files to change readers

The [service trial](../../tests/application-runtime/files.py) opened Mira’s private library, selected `letter.txt`, changed theme, opened Details, backed out of the application chooser and found the letter again on refresh under both Homes. The earlier refused save left the draft local. The [GTK driver](../../tests/application-runtime/graphical.py) used a private Broadway display.

I also replayed Edit share over the window channel. Mira had shared Orchard with Jo. I submitted a blank title, description and tags to keep their values, then `sí` twice. Both questions used text entries. Neither opened its editor. The next question asked to publish the description and ordered membership. I answered `no` and saw the refusal. [Files](../../applications/tn-app/src/desktop/files/actions.rs) tested only for equality with `yes`. An unrecognized reply silently took the path for leaving both membership and readers alone.

## Who can check the answer

| Dependency in the baseline | Typed fact and owner |
| --- | --- |
| GTK reads the caption at index 0 and audience at 1 only for draft 2. The first button gets primary styling. | Rust can bind a verified destination and audience to the live action and field. GTK can expose that description regardless of order. |
| [Paste](../../applications/tn-app/src/desktop/console/turn.rs) targets the first editable field in GTK even when a different field has focus. The notice names Reader. | GTK knows the target of the paste control. Rust can check that field in the live view, require it to be empty and supply the exact copied address. |
| [Window frames](../../applications/tn-app/src/desktop/console/window.rs) carry Files prose, log rows and a confirmation flag. Both approvals and text entries return strings. | The [Files adapter](../../applications/tn-app/src/desktop/files/mod.rs) knows the question, allowed answers, limits, exact revision and current worker. It can bind each reply to the pending question and expire it on cancellation. |
| Reader selection parses `anyone` or `community`. Link kind parses `exact` or `following`. A path of `community` opens the desk flow. Back issues parse `yes/no`. | Files can validate an audience, link kind, link source or history policy. Keep command spelling in the line adapter. Distinguish host file paths, addresses and participant input from those choices. |
| The GTK toolbar, Cancel, No, Continue, F6 help, scroll hint and length errors use local English. The Files return prompt asks for an empty line. | Rust knows the active decisions, return action, input limit and failure. GTK knows shortcuts, focus, native status and scroll geometry. Bind each translated instruction to the action it describes. |

## Reproduce

The host and renderer came from tree `99534cbe63c77ee36e659e537daf824008bcd6b2`. SHA-256 of the application test manifest was `aede5108a699330a650dd123d2ee23e716eb2b4e041b1f791ef867150ff64838`. The GTK source digest was `81f6013a22a2cc05e4c7af48a89d93f3ddca1481d7f6acb8b27732bd7ece0a49`. Use the [display prerequisites](../../tests/application-runtime/README.md#check-the-graphical-desktop) and the [IPC sandbox](../../tests/sandbox/README.md#check-local-applications).

On interface 0.11.0 the extended trial passed ten focus stops in each theme. Both draft positions announced “Post text Personal feed. Anyone can read and keep these posts.” The default answer announced “No button Host review. Mira. Replace or reorder members”. The [Files question tests](../../applications/tn-app/src/desktop/files/question.rs) reject a literal `sí` or `yes` in place of a decision. The [service test](../../tests/application-runtime/files.py) also submits the previous membership ticket to the reader-change question and checks cancellation.

On interface 0.12.0 both themes again passed all ten stops. The draft announcement stayed the same. The default answer now included the language, “No button Host review. Mira. en. Replace or reorder members”. GTK source SHA-256 was `753d46ee0318fd9306bcfd48d44b3f241febf512e55241451f87262870853557`. The [mapped widget check](../../tests/application-runtime/window.py) on Broadway also preserved both ends of a draft selection across an F8 language change and a move. A translated review returned to the top, focused Cancel and rejected the old approval callback.

```sh
python3 -B tests/sandbox/build_spec.py --apps
~/.local/bin/tn-ipc-test apps graphical
~/.local/bin/tn-ipc-test experiment experiments/local-applications/presentation/accessibility.py
```

To repeat the extra speech checks on the baseline tree, add these frames to the end of each theme iteration of `exercise` in `accessibility.py` and repeat the experiment.

```python
            moved = [dict(Status="Ready"), *controls]
            desk.display(dict(base, ticket=100+ticket, theme=theme, controls=moved, focus=3))
            check("Post")
            file = dict(base, kind="file", title="Files", controls=[], theme=theme,
                        focus=0, public_action=None)
            question = "Replace or reorder members [yes/no]"
            desk.display(dict(file, ticket=200+ticket, confirm=False, question=question))
            check(question)
            desk.display(dict(file, ticket=300+ticket, confirm=True,
                              question="Publish this description and ordered membership"))
            check("No", "Mira", "Publish this description and ordered membership")
```

To repeat the extra Files probe on the baseline tree, insert this block immediately before the loop over Sidebar and Shortcuts in `files.py` and run `apps graphical` again.

```python
        with Window(home, "mira", "Files", "--supplier", supplier) as probe:
            probe.button("Open library")
            probe.send("answer", value="yes")
            probe.button("Shared by me")
            probe.button("Edit share")
            for prompt, value in (("Title", ""), ("Description", ""), ("Tags", ""),
                                  ("Replace or reorder members", "sí"),
                                  ("Change readers and rotate the share key", "sí")):
                assert not probe.view["confirm"] and probe.view["question"].startswith(prompt)
                probe.send("answer", value=value)
            assert probe.view["confirm"]
            probe.contains("Publish this description and ordered membership")
            probe.send("answer", value="no")
            probe.contains("declined")
            probe.send("answer", value="")
            print("Two sí entries skipped both edits. Declined the publication.", flush=True)
```
