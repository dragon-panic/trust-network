# Save a note, then decline the write

[The native example](native.json) records the English controls of signed Notes 1.2.0, release sequence 3, in a fresh profile. The display allows 4,000 UTF-8 bytes per edit. The digest identifies the complete signed package. All text is invented.

[The exchange](trace.json) is a hand-written expectation for the same interaction. Start with `initial` and follow the children of `root` in `order`. **Editor** contains the “New note” heading and text field. **Save** contains the action and the explanation of where the note goes. **Navigation** ends with the “New note” button. Only this second “New note” accepts an activation.

1. Open Notes with `text` and `library` available and no invocation. Apply `edits` locally. Activate **Save note** and compare the complete outbound message with `action` using the fixture clock. The line break and “é” must reach `action.context.f7` intact.
2. Deliver the draft as a change to field 7. Apply the first two messages in `updates` and compare with `edited`. “Unsaved changes” has joined the Save section. Its count is now three. The host stops here because the form changed. Activate **Save note** again using the current ticket. With the same fixture clock the message matches `action` again. Activation 9 proposes creating text with no previous revision.
3. Decline the write in the host. The guest gets one denied reply. Apply the last message in `updates` and compare with `denied`. Save now contains four records, including both status messages. The draft remains. The host review stays private.
4. Enter `cancel` locally and discard it. The two-line draft remains. Deliver `stale` with the previous ticket. Expect no new review and zero writes. The timestamp cannot establish freshness.

In a Trust Network checkout, `tn-ipc-test apps presentation` compares all three native snapshots in a disposable profile. It tries the old Save ticket after the edit and the consumed ticket after refusal, then checks the service collection. It needs the application test build and installed IPC launcher.
