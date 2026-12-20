# 0052. Admit a reader before recognizing a persona

Accepted on 2026-12-19.

A new laptop has no recognized key and no route to an IRS. Asking the IRS to admit the first circuit would require both. Exposing the operator's application interface would also expose placement, service admission and other local decisions.

## Decisions

Keep [local invitations](0024-invitations.md) and add a versioned [LAN invitation](../applications/invitations.md#join-over-a-private-lan) with public transport bindings. The operator separately approves one LAN neighbor. The participant verifies the complete invitation fingerprint independently before dialing. A change of contact requires explicit acceptance. Keep local paths and interface names private.

Give the network operator an [attachment service](../../tools/tn-node/src/direct_attach.rs) under the network credential. Complete [service authentication](0051-service-transport.md) before using a fresh temporary key to open a restricted circuit. Allow one challenge for reader access or one signed application for a public offer. Bind the signed answer to the challenge, session key, neighbor certificate digest, contact digest, assigned service credential and a time interval. Present that claim inside every protected reader stream. The signed contact identifies the directory, circuit authority and storage service. The first two roles share the network credential.

Send only the typed enrollment claim through a bounded queue to the existing local console. Preserve the existing reservation and receipt. Keep provider admission callbacks, publishing, permission changes, withdrawal and shutdown on the operator's local interfaces. Confirm current recognition independently after enrollment.

## Consequences

The laptop can attach before creating an identity. Its saved access survives a delivery failure. Restoring carriage cannot sign an enrollment request. A copied invitation cannot grant access to a private collection. The direct installation uses one temporary link key per configured network and fixed ports, so overlapping CLI processes using the same link can contend for those ports. Renewal or relocation needs a newly verified invitation. The [two-machine trial](../experiments/virtual-links.md#read-one-signed-note) checks competing applications, independent permissions, provider callback refusal and withdrawal on an open circuit.
