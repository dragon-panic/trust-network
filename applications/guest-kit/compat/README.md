# Independent host exercise

Use only the synthetic inputs in this bundle. The host must admit the inspected 1.0.0 packages for Notes, Caller and Resources and the exact `tn:host-trial@0.9.0` sandbox. The bundle contains their WIT, original components, reviewed JSON declarations and signed packages. Compare the supplied pins against a trusted checkout. Anyone can sign with this developer key.

A package starts with the Ed25519 signature (64 bytes) and the unsigned little-endian declaration length (4 bytes). The signed message is ASCII `tn-local-fixture-v1`, a zero byte and that many JSON bytes. The declaration file adds a trailing newline. Check the pinned publisher, signature, declaration, release, component length, digest and world. Reject all imports. Bind the single application export. Neither reference host transforms the component before compilation.

Read the signed `permissions` separately from feature support and offered actions. Require profile `application-runtime/1` and two arrays of unique operation and scope pairs, `required` and `optional`. The recognized pairs are `read-text` on `selected`, `create-text` on `collection`, `revise-text` on `selected`, `return-reference` on `result`, `list-items` on `collection` and `read-snapshot` on `snapshot`. A release asking for both `read-text` and `read-snapshot` is ambiguous and must be refused. Require `library` for the list and `text` for the others. Reject unknown operations, wrong scopes and undeclared feature dependencies even for optional requests. Missing required support prevents opening. A known optional request can receive `unavailable`. Refuse an undeclared operation with `denied` before consulting the user or service.

Use a fresh simulation for each entry in `cases.json`. The expected array gives the final observation, accepted writes, reads of text and whether a reference reached the caller. Use one private view per instance, fresh empty state on first open and the last validated state on each subsequent turn. Supply no shortcuts. Only an activation may propose an effect. Validate the complete frame and distinct control IDs before committing state. Never send a reply to a replaced or idle instance. Check the accepted text against the top-level text string.

- **editor** and **caller** open Notes or Caller. Supply declared features from the supported set of intents, text and library. A **core-** prefix supplies none. Reject a missing requirement before opening.
- **readonly-editor** opens `notes-readonly.tnapp`, the Notes component with just a read request. **attempt-save** activates button 9 with no answer to a prompt. The host must refuse, the guest must keep its draft and no prompt should appear.
- **resources** opens `resources-nolist.tnapp` with library support but no declared operations. **attempt-list** activates button 1. Expect a visible refusal without a prompt, list call or item disclosure. This guest ignores the refusal in its own controls.
- **create** activates Caller button 1. Check Create, no input, text/plain and requested read. Suspend Caller and open Notes with this request. **cancel** closes Notes and replies cancelled.
- **type** replaces field 7. **redraw** presents the accepted view without another call. **save** and **deny-save** activate button 9. The initial save has no previous revision. Check support and approval before touching the service. On acceptance store the exact proposed text at the specified item and revision. Reply with an editor-local reference. **replay** tries the preceding activation and a late reply. Reject both.
- **return** activates 10. Verify the revision belongs to this invocation and return a new caller-local reference. **read** and **deny-read** activate Caller button 5. Only an accepted read discloses text. **switch** discards both instances before return.
- **lose** accepts a write but loses its reply. Keep the pending operation independently of the guest. **reconcile** finds the accepted revision before another dispatch.

## Host-only subscription

The separate `subscription` case exercises local delivery from a polled IDS collection. The guest interface has no subscription operation. Use a synthetic collection with one item. Start at revision 1. Each session starts a new watch at the last delivered cursor, even when the same host and recipient remain.

- **poll** requests the next revision and queues its change notice. Record the cursor for each request reaching the service. A stopped watch cannot poll or replace a queued reply.
- **deliver** tries to pass the queued notice to a local sink. Record the revision and advance the cursor on success. Record `null` for a refusal. Only the original, still live session can deliver its reply.
- **stop** ends this local watch. Record the last delivered cursor. Keep any queued reply for the attempted delivery. No grant is withdrawn.

The sink receives revision 2, refuses two old replies and receives revision 3 from a fresh poll. The second refusal tests restarting at exactly the same cursor.

## Scope

The headless host uses generated Wasmtime bindings in one process, a fresh bounded store per turn, no system imports and synthetic data only. It has no OS process boundary around compilation or execution. The terminal host uses separate restricted worker processes with independent timeouts and OS limits. The comparison covers the core editor and caller behavior. It gives no assurance about native browser, mobile or operating system isolation.
