# 8. Networks and federation

[How the Trust Protocol works](README.md) · [Previous · Authorization](authorization.md) · [Next · Data organization](data.md)

Jo forwards Friday’s link to his sister, who belongs to Family. Family’s operator has accepted a signed statement from Home about Mira’s credential. Can his sister now read the directions?

The link names Home. If she selects Family, the network identifiers disagree. On Home, she needs an identity recognized there, permission to contact the services and authority to find and read the note. Jo’s grant names Jo.

**Federation** lets independently governed networks cooperate on particular terms. Start by asking what the receiving network has agreed to do. Reviewing a credential and admitting a visitor have different outcomes.

## A receipt for evidence

Home wants Family to know which signing key it recognizes for Mira. Home’s Identity Resolution Service (IRS) can disclose one locally recognized credential or one collection assignment. Each needs its own agreement.

| Signed statement | Issuer | What the body carries |
| --- | --- | --- |
| `irs/recognition/1` | Home | Either the credential and its revision, or a subject and the assignment for one collection |
| `irs/federation/1` | Home | Terms plus the signed recognition. Terms identify Family’s credential, the subject, an optional collection, agreement revision, deadline and withdrawal flag. A withdrawal sets the recognition field to null. |
| `irs/federation-receipt/1` | Family | The signed agreement’s digest and a flag called `relied` recording Family’s decision |

Family checks the selected peer, the signatures, the intended recipient and the scope and freshness of the offer. If Family accepts, it signs a receipt with `relied` set to true. Home can later send a withdrawal. Family can also stop relying on the evidence itself. A receipt records a decision at the time. Anyone holding a copy can read the disclosed information.

The agreement revision orders offers and withdrawals. The recognition revision tells Family which version of the underlying credential or assignment Home disclosed. Home can renew an agreement without changing Mira’s key.

The imported statement is evidence for review. Family’s IRS still answers [resolution queries](requests.md#find-the-provider) from its own decisions. It can enroll Mira under a different credential. A key change at Home leaves that enrollment alone. Family cannot pass on Home’s statement as its own local recognition.

## Which Home?

Suppose two operators claim Home’s network GUID with different keys. Accepting one operator for Mira and the other for Jo would make the meaning of a network link depend on which subject it names.

Family chooses one peer credential for that GUID across subjects, collections, exchanges in either direction and sponsored visits. The first approved decision establishes the choice. Replacing it requires the current revision and both credentials. The following example uses letters for the keys.

```text
Choice revision       1          2          3
Selected key          A    →     B    →     A
```

A delayed instruction to replace A at revision 1 fails at revision 3, even though A is current again. B has its own agreement history. Selecting A again can make A’s unexpired evidence and mandates usable again. A participant changing their own attachment has no power to change the operator’s choice. See [the IRS federation decisions](../../protocols/permission-inventory.md#local-operator-decisions).

## Give a visitor a local seat

Lee’s cooperative wants to send him to the irrigation workshop. The workshop is willing to enroll him and give him a week in Visiting Students. How does the cooperative’s word become a local permission?

| Who signs | Schema | Purpose and contents |
| --- | --- | --- |
| Workshop | `tn/visit-mandate/1` | Authorize one sponsor, synchronizer, local group and roster provider for a purpose and a limited term. |
| Lee | `irs/registration/1` | Apply with a fresh local credential for the workshop and name its recovery signer. |
| Cooperative | `tn/sponsorship/1` | Name the destination, Lee’s cooperative subject, purpose, application digest, revision, deadline and withdrawal flag. |
| Synchronizer | `tn/synchronize/1` | Ask the workshop to apply this specific sponsorship under this mandate by signing both digests. |

The **synchronizer** is the party the workshop authorizes to bring those decisions together. The workshop checks the signatures, purpose, deadlines and selected credentials. It associates the two identities privately. Its IRS enrolls Lee locally. The workshop group signs a [roster change](../../protocols/authorization.md#check-a-group-before-delivering-an-edition) under `tn/group/1`. An interruption can leave Lee enrolled and waiting for a seat. Repeating the same request resumes the work.

The roster’s `Visit` action contains the local member, an opaque slot identifier, an increasing serial and a deadline. Group observers can tell when the seat changes. Lee’s cooperative identity stays out of the roster. The workshop still controls circuit admission, private lookups and [channel permissions](../../protocols/channels.md).

## Disconnect the sponsor

Once the workshop admits Lee, its own services can check his eligibility while the cooperative is offline. Until an update arrives, the last accepted deadline applies. A later sponsorship revision can shorten or extend the term within the mandate. Replaying a previous longer term fails. An explicit withdrawal closes the slot with a null deadline.

Ending the visit leaves Lee’s local identity and any independent direct membership intact. A shorter term reduces the time a delayed withdrawal can leave the seat usable. It also requires more frequent renewals.

Lee can separately show a chosen verifier that he controls both identities. He signs a `tn/identity-link/1` statement with each key, naming the two networks, the counterpart credential, purpose and deadline. The verifier learns the association. Neither statement creates a grant or a visit. See [identity scope and federation](../../design/trust-network-design.md#identity-scope-federation-and-conflict).
