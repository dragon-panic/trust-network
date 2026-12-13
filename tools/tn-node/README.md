# tn-node

The [personal network operator](../../docs/applications/tn-node.md) provisions and runs the directory, circuit authority and a separate identity data process. Use the sibling [tn](../../applications/tn) for setup and lifetime commands. Keep each operator home private. Participant signing stays in [tn-agent](../tn-agent).

Use [host and import](../../docs/applications/tn-node.md#host-a-collection-for-another-participant) to operate an independent IDS with its own credential and storage on a pinned network. The initial network operator decides admissions, private lookup and the final placement switch.

Use `tn start --revision-limit N` to give each local IDS collection a smaller write quota during this run. Existing history remains readable.

[Invitations](../../docs/applications/invitations.md) expose the public authority and IPC location. Joining never requires access to the operator wallet.

[Enrollment offers](../../docs/applications/invitations.md#offer-one-enrollment) reserve one signed application under the operator stream lock. Compare its public credential on the operator console before approving.

Use [circuit decisions](../../docs/applications/invitations.md#share-fridays-note-with-a-separate-reader) independently of directory visibility and service permissions.

Check the peer fingerprint and full disclosure on the console before approving a [federation request](../../docs/applications/federation.md). Approval affects one record.

The [offline operator export](../../docs/applications/tn-node.md#retire-a-writer) signs both cutoffs and checks the separate histories before resuming a retired writer.
