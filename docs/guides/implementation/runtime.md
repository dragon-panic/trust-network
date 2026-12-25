# 15. Inside the application runtime

[Reference implementation](README.md) · [Protocol](../internals/applications.md) · [Previous · Network services](services.md) · [Next · Interoperability](interoperability.md)

Mira types “Friday at six” into Notes. She presses Save and the host refuses. The text is still there. Did the editor lose permission to write? Did the service refuse it? Did anybody outside her machine see the draft?

You can reproduce the first possibility with two signed releases of exactly the same editor. Both can draw a Save button. One lacks permission to ask the host to create or revise a note.

## Compare the packages

Run this small inspection from the repository root. It reads the [package layout](../../../crates/trust-app-runtime/src/admission/declaration.rs) directly. It checks the component digest. Leave signature verification and admission to the runtime.

```sh
python3 -B - <<'PY'
from hashlib import sha256
import json
from pathlib import Path

folder = Path("applications/fixtures")
for name in ("notes", "notes-readonly"):
    raw = (folder / (name + ".tnapp")).read_bytes()
    end = 68 + int.from_bytes(raw[64:68], "little")
    declaration = json.loads(raw[68:end])
    code = sha256(raw[end:]).digest()
    assert list(code) == declaration["sha256"]
    print(name, "package", sha256(raw).hexdigest()[:12], "code", code.hex()[:12])
    print(declaration["permissions"]["optional"])
PY
```

The component hashes match. The package hashes differ. The read-only release requests just `read-text` on a selected item. The other also requests listing and creation in a collection, revision of a selection and return of a result reference. Those are five separate operations under [`application-runtime/1`](../../protocols/permission-inventory.md#local-boundaries).

The first 64 bytes are the signature. Four little-endian bytes give the declaration length. The publisher signs the domain `tn-application-v1` followed by a zero byte and the exact declaration bytes. The declaration commits to the component length and SHA-256 digest. [`Inventory::component`](../../../crates/trust-app-runtime/src/admission.rs) looks for the approved digest of the whole package, verifies the package and checks its name. Approving the editor by component hash alone would let a different declaration request more authority.

## Step through Save

Follow [Notes’ implementation of `Guest::step`](../../../applications/notes/src/lib.rs) alongside the [WIT interface](../../../guest-kit/wit-host/host.wit). The host owns the event loop. The component supplies a state update, controls and an optional proposal.

```text
Host sends                         Guest returns
Open                               text field 7 and Save button 9
Change(7, "Friday at six")         updated draft and controls
Activate(9)                        SaveText(previous, value)
Reply(Refused(Denied))             retained draft and a status label
```

The [Linux worker](../../../runtime/tn-app/linux/worker/src/main.rs) enters confinement before reading the package from its pipe. [`Runtime::compile`](../../../runtime/tn-app/linux/worker/src/component.rs) rejects component imports and requires the single expected application export. Each turn gets a fresh Wasmtime store and instance. The compiled component survives, while the guest carries its draft between calls in at most 16 KiB of explicit state. Notes stores draft text, editor flags, the current token and any list entries. When it opens, it discards old entries and replaces the token with the current input selection or zero.

Three checks determine what happens next.

1. [`Instance::send`](../../../crates/trust-app-runtime/src/lib.rs) matches the event to the current frame generation and control kind. A click tagged with the previous generation cannot activate button 9 in a replacement frame. Only an activation can produce an effect. While one is pending, the next input must be its reply.
2. The runtime checks the operation against negotiated support and the release declaration. A disallowed save produces a local refusal before a service call. The guest can choose its own status label. The host can still inspect the refusal.
3. For an eligible request, [`Desktop::ask_save`](../../../runtime/tn-app/src/desktop/dispatch.rs) checks the live reference against the selected or already accepted revision. A standalone library editor can also revise the last item it successfully read. A new note starts without a previous reference. The host applies local policy and obtains any required confirmation. On a network save the [write adapter](../../../runtime/tn-app/src/desktop/work.rs) journals the pending signed record before submission. After a lost response, `Notes::recover` compares the provider’s verified record against that proposal. It can confirm a match or preserve a conflict without overwriting a later edit.

The last two cases can look similar on screen. One left no request to recover. The other may already have written the record.

## Test the distinction

After the [application build](../../../tests/sandbox/README.md#check-local-applications), compare the Linux desktop with a second host.

```sh
"$HOME/.local/bin/tn-ipc-test" apps contracts compat
```

Read the [comparison cases](../../../guest-kit/compat/cases.json) and [driver](../../../tests/architecture/compat/compare.py). The `read-only` case has zero writes. In `retry`, a refusal, approval and replay produce one write. In `suspend`, the host recovers one write after losing the reply. The [independent host](../../../tests/architecture/compat/src/main.rs) runs trusted fixtures in process. Agreement on outcomes tests portability. [Linux isolation](../../decisions/0060-application-sandbox.md) needs its own checks.

To change the editor, start with [a signed application of your own](../application-development.md). To add a service operation, first define what the guest can propose and what the host can verify. [ADR 0030](../../decisions/0030-local-application-authority.md) explains why a visible button, even one drawn by a trusted publisher, cannot settle the second question.
