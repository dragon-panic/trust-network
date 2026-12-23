# When two feeds read “Canal personal”

The 23 December 2026 test changed **Personal feed** to **Canal personal** in the composer heading and the English action that repeats it. The desktop inferred `feed:Canal personal`. The very same controls failed to match a proposal for `home` and matched a proposal for that named feed. Both destinations can belong to the same person. [Feed setup](../decisions/0083-feed-setup.md) gives them different addresses.

## Replay the wording test

Use tree `99534cbe63c77ee36e659e537daf824008bcd6b2`. The [fixture](../../tests/application-runtime/publisher-composer.json) had SHA-256 `fdec6b806eea25d842e9c6c6ad97d878886c1368c6dd630a668e59e3a042dfc4` and [composer.rs](../../applications/tn-app/src/desktop/publications/composer.rs) had `1332139d4e029a047ef4d339355232ae47311c9aa9348a192701ae210560822e`.

Run `cargo test --locked --offline -p tn-app --bin tn-app a_public_action_only_covers_the_displayed_feed_and_draft`. The original test passed. A temporary Rust test applied the fixture’s first change to the multiline value, then exercised [validate_controls](../../crates/trust-app-runtime/src/view.rs), `Gesture::capture` and `Gesture::matches` against the fixture’s work proposal. Start each row with the original controls. These checks stop before dispatch.

| Change | View valid | Gesture and proposal |
| --- | --- | --- |
| None | Yes | Matches `home` |
| Replace the caption with “Publicar en Personal feed”, the field label with “Mensaje” or the audience sentence with “Cualquiera puede leer y guardar estas publicaciones.”, one at a time | Yes | No gesture in all three cases |
| Give button 21 the same caption as 20 | Yes | Button 20 still matches `home`. The [window test helper](../../tests/application-runtime/presentation.py) raised an assertion when selecting by caption. |
| Change field ID 116 to 12 or action ID 20 to 13 | Yes | No gesture in either case |
| Exchange the action and field | No | No gesture |
| Set the heading to “Canal personal” and the action to “Post publicly to Canal personal” | Yes | Rejects `home`, matches `feed:Canal personal` |
| Use a 4,000-byte draft and a 94-byte field label, then add one ASCII letter to the label | Yes, then no | The 4,096-byte field budget includes two separator bytes. The label alone can push a valid draft over the limit. |

## Which facts matter

| Baseline dependency | Fact and verifier |
| --- | --- |
| [Publisher](../../applications/guest-kit/desktop/src/editions/feeds.rs) compares a name with an English constant. Rust reconstructs the destination from the group heading. | The guest knows whether the selected slot is home or named. Rust can verify that destination against the exact work proposal and the configured feed for this network, persona and release. Distinguish the two kinds in the chooser, setup, link disclosure and post action. Keep the exact named feed bytes in the item key and signed title. |
| [Runtime](../../crates/trust-app-runtime/src/view.rs) and [comparison host](../../tests/architecture/compat/src/presentation.rs) require the first group and fixed child order. [Desktop dispatch](../../applications/tn-app/src/desktop.rs) captures only activation 20. | The guest identifies a public post, draft field and trigger. Each host checks unique live controls, operation, destination, audience and exact text. The host supplies the public consequences and rejects a substituted proposal. |
| [Terminal](../../applications/tn-app/src/desktop/console.rs) flushes queued keys at index 3. [Wrapping](../../applications/tn-app/src/desktop/console/style/form.rs) singles out ASCII button 20. [GTK](../../applications/tn-app/src/desktop/console/window.py) describes field 2 using rows 0 and 1. | Rust knows the protected action, focus and associated draft. Each renderer can use these relationships to guard activation, show the complete destination and describe the audience. |
| [Recovery](../../applications/tn-app/src/desktop/publications/feed.rs) and guest notices both mention cancellation. | The host’s journal distinguishes an unsent draft, a saved work and a public post awaiting its listing. Keep those outcomes distinct in translated feedback. |
