# What fits on a terminal row?

23 December 2026 · [Narrow terminal baseline](presentation-terminal-baseline.md) · [Typed views](../decisions/0082-application-views.md)

The string `月é🌹` occupies ten UTF-8 bytes. The [terminal](../../applications/tn-app/src/desktop/console.rs) treats it as three editable graphemes and budgets five cells. With four cells available, the moon and accented letter fit on the first row. The rose moves intact to the second. Backspace removes the rose. A second press removes the letter and its combining accent together.

## What the host can safely show

The host segments the original value with `unicode-segmentation`. It measures supported graphemes with `unicode-width` before wrapping, clipping and padding. The [form](../../applications/tn-app/src/desktop/console/style/form.rs) keeps the insertion point within the field and gives wrapped buttons one focus stop each. The [canvas](../../applications/tn-app/src/desktop/console/style.rs) counts the same cells when it places the rail, header and footer.

The default profile treats Latin-1 letters and the punctuation in `¿Publicar en «Café»?` as one cell each. It also accepts ASCII graphics, up to two supported combining marks on a letter, common double-width East Asian characters and individual double-width pictographs. A standalone combining mark cannot attach to a host marker. The terminal shows uncertain guest text as Unicode escapes. Examples include joined emoji, right-to-left scripts, direction overrides, isolation controls and terminal escapes. The final drawing pass replaces unsupported raw characters with a question mark. The display policy leaves original input bytes intact. It never normalizes the draft.

The terminal isolates names and opaque addresses from direction changes by keeping strong right-to-left text and direction controls out of the painted cells. This limits readability for right-to-left readers. It offers no native bidirectional layout. Address wrapping uses the original graphic ASCII value, and the copy command reads the source field directly. An emulator that measures the supported characters differently can use `TN_TERMINAL_ASCII=1` at startup. That setting escapes non-ASCII guest data and leaves editing on the original graphemes.

## Repeat the checks

From the repository root, run

```sh
cargo test --locked --offline -p tn-app --bin tn-app desktop::console
TN_TERMINAL_ASCII=1 cargo test --locked --offline -p tn-app --bin tn-app terminal_fallback_keeps_the_original_edit
```

The focused checks passed. They reassembled a 4,000-byte draft beside an expanded label at four widths, checked mixed Hebrew and a pasted address with embedded control characters, and removed joined emoji, a flag and a skin-tone sequence with one Backspace each. The ASCII fallback preserved the original edit and escaped the Spanish punctuation and accents. Terminals that treat ambiguous Latin widths as two cells need that fallback. These checks use the width model and captured renderer output. Physical emulator behavior, input method composition, speech and readability for participants require their own trials.

The [publication exercise](../../tests/application-runtime/reader_services.py) also sends a bracketed paste and Backspace through a pseudo-terminal. It clears that draft before posting, then compares the clipboard write with the feed address. After [rebuilding the application checks](../../tests/sandbox/README.md#check-local-applications), run `"$HOME/.local/bin/tn-ipc-test" apps publications`.
