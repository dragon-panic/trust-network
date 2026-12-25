# 8. Networks and federation

[Reference implementation](README.md) · [Protocol](../internals/federation.md) · [Previous · Authorization](authorization.md) · [Next · Data organization](data.md)

Jo forwards Friday’s link to his sister, who belongs to Family. Family’s operator has accepted a signed statement from Home about Mira’s credential. Can his sister now read the directions?

Follow the first lookup. On Family, a link qualified for Home stops at the context check. On Home, Jo’s sister needs an identity recognized there, a way to reach the provider and permission to read. Jo’s grant names Jo. Family can believe every word Home sent about Mira and still lack the authority to let anyone into her notes.

## A receipt for evidence

In the [file exchange](../../applications/federation.md#offer-a-credential) Home signs an [`Agreement`](../../../crates/trust-protocol/src/federation.rs). The terms name a recipient, subject, optional collection, revision, deadline and withdrawal flag. An offer includes one signed recognition. A credential and the placement of Mira’s notes take separate offers. Anyone with a copy can read the disclosed information.

Family checks the signatures and intended recipient. If the operator approves, Family signs a receipt naming the agreement digest and setting `relied` to true. Look at the difference between two directory operations.

- [`Directory::peer_evidence`](../../../services/directory/src/federation.rs) lets the operator examine an active assertion from a selected peer.
- [`State::select`](../../../services/directory/src/lib.rs) answers a local resolution question from the directory’s own decisions.

Family can enroll Mira under an independent credential. Rotating her Home key changes what Home can offer. It leaves Family’s enrollment alone. Family cannot pass Home’s assertion on as its own local recognition.

## Which Home?

Suppose [two operators claim one GUID](../administration.md#resolve-a-disputed-network-guid). Accepting one operator for Mira and the other for Jo would make the meaning of a network link depend on which subject it names.

Family keeps a [choice journal](../../../services/directory/src/peers.rs) under `peers/<peer-guid>` in its private IRS directory. The first approved operation fixes a key for that GUID across agreements in both directions and sponsorships. Compare the participant’s attachment with the operator’s choice using [`tn federation peer home`](../../applications/federation.md#check-or-replace-a-peer-authority).

```text
revision 1       revision 2       revision 3
   key A ──────────► key B ──────────► key A
      └── delayed instruction to replace A at revision 1 ──► refused
```

[`replace_peer`](../../decisions/0100-peer-authority.md) checks both credentials and the expected revision. A retry immediately after the first switch recovers that decision. After a switch back, the revision distinguishes today’s A from yesterday’s. B has its own agreement history. Choosing A again can revive A’s unexpired evidence and mandates. Another community may keep B throughout.

## Give a visitor a local seat

Lee’s cooperative wants to send him to the irrigation workshop. This time someone really does want the outside decision to affect access. The workshop defines exactly how in a [signed mandate](../../decisions/0097-local-sponsorship.md). A local service adapter implements the exchange.

```text
Lee signs a new workshop application ────────┐
Cooperative signs sponsorship of its digest ─┤
Workshop signs mandate for Visiting Students ├─► Office::synchronize
Synchronizer signs both decision digests ────┘       ├─ workshop enrollment
                                                     └─ local group seat
```

The mandate pins the sponsor, synchronizer, group, provider, purpose and deadline. [`Office::synchronize`](../../../services/service-host/src/sponsorship.rs) checks the documents and local authorities, reserves a private mapping under `visits/`, enrolls Lee and obtains a group-signed change. A crash can leave him enrolled and waiting for a seat. Repeating the same inputs resumes that work.

The [roster](../../../crates/trust-protocol/src/group.rs) sees `Visit { member, slot, serial, through }` with a local subject and opaque slot. The serial advances with the sponsor’s revision. A null deadline closes the slot. The operator must protect the mapping between identities. Separately, [`verify_link`](../../../crates/trust-client/src/federation.rs) lets a chosen verifier check a private link between Lee’s two identities. Lee signs once with each key for the same purpose and deadline. That disclosure grants no seat.

The workshop still controls circuits and channel policy. Once admitted, Lee can read while the cooperative is offline. A delayed withdrawal leaves a window through the last accepted deadline. A short term bounds that window at the cost of more frequent renewals. A superseded sponsor cannot renew a seat.

## Disconnect the sponsor

Run the [federation scenarios](../../../features/network/federation.feature) after [offline setup](README.md#follow-fridays-note).

```sh
"$HOME/.local/bin/tn-ipc-test" spec features/network/federation.feature
```

In [Lee’s trial](../../../tests/acceptance/channels/sponsorship.rs), watch a shorter term expire locally. Replaying the older, longer visit fails. Withdrawal leaves an independent direct seat intact. The last scenario changes a participant’s attachment and checks that the operator’s choice holds until explicitly replaced.
