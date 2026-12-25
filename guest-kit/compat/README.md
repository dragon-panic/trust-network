# Independent host exercise

Use only the synthetic inputs in this bundle. The host must admit the inspected packages for Notes 1.2.0 (sequence 3), Resources, Publisher and Reader 1.1.0 (sequence 2), Caller 1.0.0 (sequence 1) and the exact `tn:host@1.0.0` sandbox. The bundle contains their WIT, original components, reviewed JSON declarations and signed packages. Compare the supplied pins against a trusted checkout. Anyone can sign with this developer key.

A package starts with the Ed25519 signature (64 bytes) and the unsigned little-endian declaration length (4 bytes). The signed message is ASCII `tn-application-v1`, a zero byte and that many JSON bytes. The declaration file adds a trailing newline. Check the pinned publisher, signature, declaration, release, component length, digest and world. Reject all imports. Bind the single application export. Neither reference host transforms the component before compilation.

Read the signed `permissions` separately from feature support and offered actions. For packages declaring text or library features, including optional ones, require profile `application-runtime/1` and two arrays of unique operation and scope pairs, `required` and `optional`. Reader has neither feature and omits this block. The recognized pairs are `read-text` on `selected`, `create-text` on `collection`, `revise-text` on `selected`, `return-reference` on `result`, `list-items` on `collection` and `read-snapshot` on `snapshot`. A release asking for both `read-text` and `read-snapshot` is ambiguous and must be refused. Require `library` for the list and `text` for the others. Reject unknown operations, wrong scopes and undeclared feature dependencies even for optional requests. Missing required support prevents opening. A known optional request can receive `unavailable`. Refuse an undeclared operation with `denied` before consulting the user or service.

## Validate each turn

Use one private view per instance, fresh empty state on first open and the last validated state on each subsequent turn. Supply no shortcuts. Validate the whole frame before committing state. Reject stale generations and duplicate IDs across fields and buttons. Only a button activation may propose an effect. While it is pending, deliver only its reply. Never send a reply to a replaced or idle instance.

- Accept up to 16 KiB of state and 64 controls in reading order. Count at most 4,096 UTF-8 bytes per string and 32 KiB across the view. Bound a field label and its value separately and count both plus two bytes toward the total. For other controls count the displayed text.
- A `group` covers the next `count` controls, including nested group headers and their contents. Require a positive count, at most eight levels of nesting and a range within the enclosing group and frame. Groups, headings, labels and status messages have no IDs.
- Allow one top-level `public-feed` group anywhere in the view. Require exactly one label, one multiline field and one button in any order. Check the public post binding against the field and button IDs, supply the public terms from the verified destination and reject a substituted work or draft. This exercise uses synthetic replies. The comparison host does not support navigation.
- Resolve each message against the signed inventory before accepting the frame. The zero-based record index can refer to a caption once. Reject the public group and all children as targets. This host accepts bundled English constants or one named text argument. Decline other inventories before opening. Recheck the whole view after substitution.
- Deliver a complete `change` value of up to 4,000 bytes only to a current `text-field` or `multiline` control. An `address` field is read-only and requires a nonempty value made entirely of ASCII bytes 0x21 through 0x7e. Copy the intact value locally without calling the guest.

## Run the editor and caller cases

Use a fresh simulation for each entry in `cases.json`. The expected array gives the final observation, accepted writes, reads of text and whether a reference reached the caller. Check the accepted text against the top-level text string.

- **editor** and **caller** open Notes or Caller. Supply declared features from the supported set of intents, text and library. A **core-** prefix supplies none. Reject a missing requirement before opening. The optional signed `list_on_open` button ID requires `library` and `list-items` on `collection`. Notes declares button 11. The simulation starts with no remembered listing grant, so leave this button alone on launch.
- **readonly-editor** opens `notes-readonly.tnapp`, the Notes component with just a read request. **attempt-save** activates button 9 with no answer to a prompt. The host must refuse, the guest must keep its draft and no prompt should appear.
- **resources** opens `resources-nolist.tnapp` with library support but no declared operations. **attempt-list** activates button 1. Expect a visible refusal without a prompt, list call or item disclosure. This guest ignores the refusal in its own controls.
- **create** activates Caller button 1. Check Create, no input, text/plain and requested read. Suspend Caller and open Notes with this request. **cancel** closes Notes and replies cancelled.
- **type** replaces field 7. **redraw** presents the accepted view without another call. **save** and **deny-save** activate button 9. The initial save has no previous revision. Check support and approval before touching the service. On acceptance store the exact proposed text at the specified item and revision. Reply with an editor-local reference. **replay** tries the preceding activation and a late reply. Reject both.
- **return** activates 10. Verify the revision belongs to this invocation and return a new caller-local reference. **read** and **deny-read** activate Caller button 5. Only an accepted read discloses text. **switch** discards both instances before return.
- **lose** accepts a write but loses its reply. Keep the pending operation independently of the guest. **reconcile** finds the accepted revision before another dispatch.

## Transfer a feed address

The headless host also runs this exercise separately from `cases.json`. Use the signed Publisher and Reader packages and the following synthetic 205-byte value. Exclude the trailing newline.

```text
ids://74381cd1-6f0f-41f0-b137-596c31e40fd2/570ec364-a24c-45fe-bf3f-545914215f12/cac19624-252d-e6bf-95a7-3663efb6323e/4ea140588150773ce3aace786aeef7f4049ce100fa649c94fbbddb960f1da942?schema=tn/publication/1
```

1. Try to admit Reader with core support alone. Reject it before opening because it requires `reading`.
2. Open Publisher with `intents`, `text` and `editions`. Activate **Personal feed** (25) and expect `editions.setup-feed("home")`. Simulate setup with `completed(none)`. Change multiline field 116 to “Come see the roses.” followed by a newline and “Friday 🌹”. Expect no proposal.
3. Activate button 21. Expect `editions.disclose("home-link")`. Reply `refused(cancelled)` and check that the draft remains and no address appears.
4. Activate 21 again and reply with `address` carrying the value above. Check the same draft and copy the exact value of address 24. Reject both activation and change on 24.
5. Open Reader with `reading`. Deliver the copied value as a change to field 100. Expect no proposal. Reject an activation of button 2 from the generation before the change. Activate the current button 2 and check that `reading.public` proposes the original address with an empty directory and `max-age` zero. Stop before any service call.

## Host-only subscription

The separate `subscription` case exercises local delivery from a polled IDS collection. The guest interface has no subscription operation. Use a synthetic collection with one item. Start at revision 1. Each session starts a new watch at the last delivered cursor, even when the same host and recipient remain.

- **poll** requests the next revision and queues its change notice. Record the cursor for each request reaching the service. A stopped watch cannot poll or replace a queued reply.
- **deliver** tries to pass the queued notice to a local sink. Record the revision and advance the cursor on success. Record `null` for a refusal. Only the original, still live session can deliver its reply.
- **stop** ends this local watch. Record the last delivered cursor. Keep any queued reply for the attempted delivery. No grant is withdrawn.

The sink receives revision 2, refuses two old replies and receives revision 3 from a fresh poll. The second refusal tests restarting at exactly the same cursor.

## Scope

The headless host uses generated Wasmtime bindings in one process, a fresh bounded store per turn, no system imports and synthetic data only. It has no OS process boundary around compilation or execution. The terminal host uses separate restricted worker processes with independent timeouts and OS limits. The comparison covers the core editor and caller behavior. It gives no assurance about native browser, mobile or operating system isolation.

## Exchange a form

Run `python3 -B a2ui/check.py` from this directory to check the [local forms profile](a2ui/README.md) and synthetic interactions independently of either host. Run `python3 -B a2ui/consumer.py` for the complete Notes and Publisher projections and their actions.
