# 4. Identity and recognition

[Reference implementation](README.md) · [Protocol](../internals/identity.md) · [Previous · Signed statements](signed-statements.md) · [Next · Connections](connections.md)

Halfway through [Friday’s experiment](README.md#follow-fridays-note), Mira replaces her signing key. Her subject GUID stays the same. Her old signature still verifies. What stops someone with the discarded key from writing tomorrow’s directions?

## Find the authority behind the answer

[`Wallet::for_id`](../../../crates/trust-crypto/src/lib.rs) can generate a perfectly usable key for any supplied GUID. Jo therefore needs to know which key his network recognizes for Mira. He starts with a network credential chosen when he attached. That choice is the starting point for checking answers from its Identity Resolution Service (IRS). [Comparing the invitation digest independently](../../applications/invitations.md#publish-and-check) matters because a substitute operator can give internally consistent answers.

A local persona name helps the client find keys. A context pairs a persona with a network. In [`Command::Whoami`](../../../runtime/tn/src/main.rs), the client resolves the subject at the selected network and looks for a matching key in the local inventory. Two networks can recognize different keys for the same GUID. A key change at one leaves the other alone.

## Follow one enrollment

Mira signs an [`irs/registration/1`](../../../crates/trust-protocol/src/resolution.rs) body containing the network GUID and the credential allowed to approve recovery. Her proposed credential is the issuer. The signature demonstrates control of that signing key. The operator decides whether the applicant should join. [`Directory::register` and `enroll`](../../../services/directory/src/lib.rs) record the decision in the subject’s stream.

Three revisions can now advance independently.

| State | Initial value | What advances it |
| --- | --- | --- |
| Recognized signing credential | 1 | Approved rotation or recovery |
| Subject status | Active at 0 | Suspension, reinstatement or expulsion |
| Assignment for a particular collection | 1 at first placement | A new placement for that collection |

[Admission](../../../services/directory/src/status.rs) checks participation and credential together. A suspended subject can still have a resolvable key. Historical verification requires that distinction. A fresh introduction under the suspended identity fails.

## Verify a lookup

[`Lookup::new`](../../../crates/trust-protocol/src/resolution.rs) supplies a fresh nonce, the subject and an optional collection GUID. The network signs a resolution that includes the digest of the request. Check this binding using a saved exchange with a known test authority.

```sh
PYTHONPATH=interop python3 -B - <<'PY'
import json
from pathlib import Path
from wire import compact, digest, guid, verify

v = json.loads(Path("interop/identity_resources.json").read_bytes())
request, reply = v["key_answer"]
answer = verify(reply, "irs/resolution/1", v["network"], reply["body"])["body"]
assert answer["credential"]["id"] == request["subject"]
assert answer["request"] == digest(compact(request))
assert answer["request"] != digest(compact(dict(request, nonce=guid())))
print("credential revision", answer["credential_revision"])
PY
```

The last comparison catches an old answer offered for a fresh request. The signature on that old answer still verifies. The full `Lookup::verify` also checks revision and assignment details and the service registrations appropriate to the query.

## Change the key once

[`ChangeProof::verify`](../../../crates/trust-protocol/src/resolution.rs) requires two signatures over the same `KeyChange`. The body names the network GUID, previous and next credentials, and expected credential revision. The next credential must keep the subject GUID and change the key.

- **Possession** comes from the new key.
- **Approval** comes from the current key or the recovery credential designated at enrollment.

[`Directory::change`](../../../services/directory/src/lib.rs) checks the current state, increments the revision and commits the signed recognition with its proof. After a lost reply, [the client](../../../runtime/tn/src/local.rs) resolves again. It can recognize an already completed change. A saved intent prevents a delayed retry from silently proposing the old replacement against a later revision.

```sh
"$HOME/.local/bin/tn-ipc-test" spec features/network/key_recognition.feature
```

Follow [the test steps](../../../tests/acceptance/key_recognition.rs) through rotation while storage is offline. After restart the IDS rejects a new submission under the old key. Jo can still verify a record tied by its receipt to the old signed resolution. An old signature alone cannot show when the record was accepted.

The [recognition decision](../../decisions/0005-collection-resolution.md) makes rotation independent of storage availability. In exchange, new admissions depend on a responsive directory. A check already completed can finish on its original snapshot. [Subject status](../../decisions/0091-subject-status.md) also prevents changing the key while suspended, even through the recovery signer.
