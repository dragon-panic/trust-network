# 4. Identity and recognition

[How the Trust Protocol works](README.md) · [Previous · Signed statements](signed-statements.md) · [Next · Connections](connections.md)

Mira replaces her signing key halfway through [Friday’s example](README.md#follow-fridays-note). Her old signature still verifies. What stops someone holding the discarded key from writing tomorrow’s directions?

## Find the authority behind the answer

An **identity** consists of a GUID and the claims associated with it. A **credential** pairs that GUID with a public key. Anyone can put Mira’s GUID next to a key of their own. The workshop’s Identity Resolution Service (IRS) decides which credential its participants can rely on here.

Jo starts with a network credential he already trusts. When he joins by invitation, he checks the invitation fingerprint independently with the operator. He can then verify the network’s signed answers. A different network can recognize a different key for the same subject GUID.

## Follow one enrollment

Mira signs a registration under `irs/registration/1`. Its body carries the network GUID and the credential she designates to approve recovery. Her proposed credential is the issuer. The signature proves control of that key. The operator decides whether to accept Mira’s application.

The IRS [service profile](services.md), `identity-directory/1`, names the operations the directory offers and the rules for using them. Some are reserved for the operator.

| Question | IRS operations | What changes |
| --- | --- | --- |
| Which key represents Mira? | `Register`, `ChangeKey` | The credential starts at revision 1. A rotation or recovery advances it. |
| May she participate? | `SetStatus` | She starts active at revision 0. Suspension, reinstatement or expulsion advances the status revision. |
| Who hosts her notes? | `Assign`, `Switch` | Each collection starts at assignment revision 1 and moves independently. |
| Who may look up that assignment? | `PermitLookup` | The directory updates one reader’s permission for one collection. |
| Which services does a subject offer? | `RegisterService`, `WithdrawService` | A separate counter orders that subject’s service announcements. |

Jo can still look up a suspended participant’s key to check an earlier signature. Fresh [circuit admission](connections.md) also checks participation and refuses a suspended caller. Permission to discover a collection’s location leaves the provider to decide who may read it.

## Verify a lookup

A directory lookup has three fields in order, `nonce`, `subject`, `collection`. The nonce is a fresh GUID for this question. The subject is Mira’s GUID. The last field determines which answer Jo needs.

| Query | Collection field | Signed answer |
| --- | --- | --- |
| `Resolve` | `null` | Recognized credential and revision, current service counter and signed registrations. The assignment is null. |
| `ResolveCollection` | Mira’s notes collection GUID | Recognized credential and revision, plus the assignment for that collection. The service counter is zero and the registration list is empty. |

The network signs the answer under `irs/resolution/1`. Verify its issuer against the trusted network credential. Its `request` must equal the SHA-256 digest of the compact lookup, including the nonce. An old signed answer to yesterday’s question fails this comparison. Check that the credential names Mira and its revision is positive.

For the notes lookup, check the assignment’s collection GUID and positive revision. Its **locator** names the storage provider’s credential and an access point. Jo now knows which service to contact and which key to expect in the reply. For a service lookup, each registration names an exact profile and a list of connection methods. Check the offering subject’s signature and credential revision before using a route. The [directory evidence specification](../../protocols/authorization.md#directory-evidence) gives both formats.

## Change the key once

Mira proposes a change under `irs/key-change/1`. Both signers cover the same four fields, `network`, `previous`, `next`, `expected_revision`. The two credentials name the same GUID with different keys.

- **Approval** comes from the previous key for a routine rotation or the designated recovery signer after a loss.
- **Possession** comes from the new key in both cases.

The IRS checks both signatures, Mira’s participation and the current credential and revision. If the change succeeds, the next lookup returns the new key at revision 2. A second change expecting revision 1 fails. A service changing keys must sign fresh service registrations. The assignments for Mira’s collections stay in place.

Even if storage was offline during rotation, a new write needs a fresh directory answer. A check completed before the change can finish on its earlier answer. Jo can verify Friday’s original record against the [evidence retained at acceptance](signed-statements.md). To show how one recognized key followed another, Mira can request her signed `KeyHistory` from the IRS.
