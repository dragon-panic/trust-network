# tn-node

The [personal network operator](../../docs/applications/tn-node.md) provisions and runs the directory, circuit authority and a separate identity data process. Use the sibling [tn](../../runtime/tn) for setup and lifetime commands. Keep each operator home private. Participant signing stays in [tn-agent](../../runtime/tn-agent).

A standalone Archive can [source and advertise verified blocks](../../docs/applications/tn-node.md#buy-missing-blocks). Configure [delivery prices and spending](../../docs/applications/tn-node.md#trade-with-independent-credits) separately. The `ledger` and `clear` commands each need their own service credential and private home.

The [Archive operator library](src/lib.rs) contains the publisher, discovery, transfer and trading policy used by the node. The [publisher](src/listings.rs) reads protocol seconds before signing and checks the time again after calls. The service uses its system clock. The [controlled-time checks](../../features/services/tracker_time.feature) supply a clock and tracker responses inside the acceptance harness. See [the decision](../../docs/decisions/0055-tracker-time.md).

Use [host and import](../../docs/applications/tn-node.md#host-a-collection-for-another-participant) to operate an independent IDS with its own credential and storage on a pinned network. The initial network operator decides admissions, private lookup and the final placement switch.

Use `tn start --revision-limit N` to give each local IDS collection a smaller write quota during this run. Existing history remains readable.

[Invitations](../../docs/applications/invitations.md) carry the public authority and local IPC location or a [signed private LAN contact](../../docs/applications/tn-node.md#serve-one-reader-on-a-private-lan). Joining never requires access to the operator wallet.

[Enrollment offers](../../docs/applications/invitations.md#offer-one-enrollment) reserve one signed application under the operator stream lock. Compare its public credential on the operator console before approving.

Use [circuit decisions](../../docs/applications/invitations.md#share-fridays-note-with-a-separate-reader) independently of directory visibility and service permissions.

Check the peer fingerprint and full disclosure on the console before approving a [federation request](../../docs/applications/federation.md). Approval affects one record.

The [offline operator export](../../docs/applications/tn-node.md#retire-a-writer) signs both cutoffs and checks the separate histories before resuming a retired writer.
