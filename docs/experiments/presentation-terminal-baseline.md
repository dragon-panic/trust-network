# What a caption could change on a narrow terminal

23 December 2026 · [Presentation trial](application-presentation.md) · [Home and the host](../trust-network-desktop.md#choose-your-own-home)

With Observer open, put “Go to Observer” on both the Applications shortcut and the Observer shortcut. At 32 columns the host put its star beside Applications. Keyboard focus stayed on Observer. Changing all three captions to Spanish moved the star to a separate English row and removed the Review heading. Separating the two review tools also removed the heading.

The [screen captures](../../tests/experiments/terminal-baseline/screen.txt) show what the host drew. The [probe](../../tests/experiments/terminal-baseline/capture.rs) supplied captions at the layout boundary and kept focus on the third row. It did not activate either shortcut. The [navigation protocol](../decisions/0059-desktop-navigation.md) already resolves a guest's proposal against a live shortcut. The visible marker can disagree with that destination.

With Publisher open, the same English caption wrapped for button 20 and lost its ending for button 77. Put the caption on 20 and 21 together and the first button showed only “al feed” inside the brackets. The preceding words looked like ordinary text. With “Publicar en el canal público” both buttons ended in the same ellipsis. A participant could no longer see the final word. Each variant passed structural view validation. This exercise stops before the host checks a publication proposal.

## Which fact belongs to whom?

The table describes the frozen implementation. The last column identifies what a replacement must preserve or establish.

| Dependency | Consequence | Fact and owner |
| --- | --- | --- |
| [Home rows](../../applications/tn-app/src/desktop/console.rs) strip `Go to ` and choose the first caption matching the release. Review headings look for adjacent `Permissions` and `Observer`. | Duplicate words can mark the wrong action. Translating a caption breaks grouping. | Home pairs its control with a shortcut. Rust resolves the current instance's shortcut and compares the resulting application or host tool with the active page. |
| [Rail and page styling](../../applications/tn-app/src/desktop/console/style.rs) inspect prefixes such as `> `, `  * `, `Networks  ` and `In `, and match headings including `Review` and `On this device`. | A caption beginning with `* ` can look current. A translated heading can lose emphasis. | Rust supplies row role, selection, current destination and section. The renderer paints them. |
| [Sidebar](../../applications/tn-app/src/desktop/sidebar.rs) compares names when deduplicating and restoring selection. Host settings and help inspect release strings including `Host`, `Observer` and `Organize sidebar`. | Display names risk becoming routing keys. | Rust owns release pins, host page kinds and tool identities. Keep stable command names and admission identifiers separate from translated text. |
| [Focus](../../applications/tn-app/src/desktop.rs) survives a frame by index if that index still has an ID. Simulated place changes skip a fixed number of focus stops. | A reordered view can put another control under the cursor. | Rust verifies a live control or shortcut and picks a safe fallback if it vanished. Native focus follows that choice. |
| [Form layout](../../applications/tn-app/src/desktop/console/style/form.rs) wraps only ASCII button 20 with a leading public feed group. Other buttons clip. | A translated or renumbered action loses its destination. | Rust verifies the action, draft and destination. The terminal measures and wraps the full label and keeps one focus target across rows. |
| [Text and input](../../applications/tn-app/src/desktop/console.rs) whitelist single characters, escape guest values, replace other captions with question marks and erase one scalar at a time. | The Notes excerpt ends with part of an escape and the code for a rose. Visible text may differ from the stored draft. | The field owns the original UTF-8. The terminal measures graphemes and cells, handles unsafe characters visibly and edits at grapheme boundaries. |
| Footer help splits English text on double spaces, then splits key and action at the first space. Notices hide hints. [Copy and paste](../../applications/tn-app/src/desktop/console/turn.rs) use the focused field on the terminal and the first editable field for graphical paste. | Narrow help drops trailing actions. Pasting into a reordered graphical view can target another field. | Rust supplies available actions, status, error messages and the live target ID. The renderer owns key labels and accessible announcements. Preserve line verbs and reject pasted approval keys. |

## Repeat the capture

Run from a checkout with the baseline commit and locked dependencies available locally. This adds one test to a disposable copy of the old renderer. The working tree and installed applications stay untouched.

```sh
mkdir -p target
trial=$(mktemp -d target/terminal-baseline.XXXXXX)
git archive 99534cbe63c77ee36e659e537daf824008bcd6b2 | tar -x -C "$trial"
probe=tests/experiments/terminal-baseline
cat "$probe/capture.rs" >> "$trial/applications/tn-app/src/desktop/console/style.rs"
(cd "$trial" && CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline -p tn-app --bin tn-app capture_terminal_baseline)
cmp "$probe/screen.txt" "$trial/applications/tn-app/terminal-trial/screen.txt"
```

One test passed. The 32 × 12 monochrome display reserves its last column. The probe strips terminal escapes and right padding after checking each row spans 31 cells. Home includes the host header and footer. The forms use the ten interior rows with trailing blank lines removed. Notes and Files use sample controls, Reader uses its first two controls, and Publisher uses the frozen composer fixture. These are renderer fixtures. See the [signed application checks](application-presentation.md#automated-results) for service outcomes.

The source tree ID was `8396a731856094fc0ccc453759d2f12786a13205`. The capture's SHA-256 was `0a3d02de2ace6f29bfcf3aadf0b0def9a74e32e05cbd0c2b9658a6ee460847a8`.
