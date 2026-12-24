# Host a visitor from another network

Lee's cooperative can vouch for a visit without supplying the key Lee uses in the workshop. The workshop enrolls a new local identity. Its IRS controls that key, its assignments and circuit permissions. The workshop's Visiting Students group controls a seat with a deadline. Once enrolled, Lee can read while the cooperative is offline.

Use [ordinary invitations](invitations.md#join-a-local-workshop) when the workshop wants to choose participants directly. For a sponsored visit the reference implementation provides a [local Service Host adapter](../../services/service-host/src/sponsorship.rs). An operator integrates that adapter with the local authority and group signer. The `tn federation` CLI below exchanges optional evidence separately.

## Sponsor a visit

Follow the [working example](../../tests/acceptance/channels/sponsorship.rs) with two independent networks. Use a stable private destination directory and treat all exchanges as readable by anyone who obtains them.

1. The workshop enrolls the synchronizer and Visiting Students group locally. Assign the roster at the chosen IDS. The group must be able to open circuits to the workshop IRS and its assigned IDS. The workshop signs a `tn/visit-mandate/1` naming the cooperative, synchronizer, group, provider, purpose digest and last permitted Unix second. Keep all four public credentials pinned.
2. Lee creates a new workshop GUID and key. He signs `irs/registration/1` for the workshop with the workshop as recovery signer. Give the signed application to the workshop and its digest to the cooperative. Confirm independently which cooperative member is presenting that digest.
3. The cooperative operator checks its own active subject and signs a `tn/sponsorship/1` with `Directory::sponsor`. It names the destination credential, cooperative subject, purpose, application digest, revision, deadline and withdrawal flag. Start at revision 1. Retain the signed result. No cooperative credential for Lee, collection assignment, private key or roster travels with it.
4. The synchronizer signs `tn/synchronize/1` over the mandate and evidence digests. Pass the signed mandate, evidence, request and registration to `Office::synchronize`. The workshop verifies the pins, purpose, signatures and deadline, reserves the mapping, registers Lee and assigns his identity collection locally. The group signs one time-limited [Visit](../protocols/authorization.md#check-a-group-before-delivering-an-edition). An interrupted operation can leave an enrolled identity awaiting its seat. Repeat the same inputs to recover.
5. The workshop separately approves circuit access and any needed private lookups. Its channel administrator can allow Visiting Students to read without allowing them to publish. Membership alone cannot open a circuit.

For an update, the sponsor issues the next revision against the same application digest. Send the new evidence and signed request under the original mandate. Omit the registration. Lee can rotate his workshop key independently. The application identifies the original enrollment and the workshop checks the current key for each new circuit.

A later amendment may shorten or extend the seat up to the mandate deadline. A withdrawal closes the slot permanently. If withdrawal arrives before admission, the adapter saves the closure and returns no group change. A delayed admission cannot enroll Lee. Until delivery the workshop enforces its last accepted deadline. Expiry excludes the visitor on fresh checks even when disconnected. It leaves Lee's local identity, direct seats, independent grants and prior copies intact. [Suspension](tn-node.md#suspend-a-local-identity) stops the local identity separately.

Keep the destination journal under `visits/` private and intact for the installation lifetime. It associates both network pins and subjects, the approved purpose and application, mandate, revisions and expiry. Members with permission to follow group changes see the local member, opaque slot, serial and term. They can infer when a visit changed. They receive no foreign subject or private mapping.

## Confirm continuity privately

Each participant signs one `tn/identity-link/1` naming their own network, the other network, the counterpart's credential, purpose and deadline. Exchange these statements only with the intended verifier. Call `federation::verify_link` with both pinned authorities, statements, expected purpose and current Unix second. Each directory receives a lookup for its own subject. The verifier learns both identities and must protect the association. No grant, registration or permission follows from a link. See [independent encodings and costs](../experiments/sponsorship.md).

## Exchange a credential or placement for review

A separate CLI exchange lets operators inspect a particular record and acknowledge receipt. Accepting that evidence never supplies or changes a local credential, assignment, permission or route.

## Pin both operators

Run [two independent local networks](tn-node.md), each with its own home and console. Exchange [invitations](invitations.md) and verify fingerprints independently. At home, join family as `family`. At family, join home as `home`. Keep the home context on `personal@home`. Each operator uses its own installation below. Use new output filenames inside private directories (0700) and transfer only the indicated files. The exchange is signed and **readable by anyone with a copy**.

## Check or replace a peer authority

Family chooses one key for home's network GUID. The first approved federation or sponsorship decision records that choice at revision 1. It applies to incoming and outgoing decisions for every subject, collection and purpose. A competing key cannot replace it through a new agreement. Each operator makes its own choice.

At family, with the local operator running, ask to inspect the choice. The operator confirms disclosure at its console. The peer can be offline.

```sh
tn federation peer home
```

`installed` shows the operator's key fingerprint and `attached` shows the participant's. Both are SHA-256 digests of public keys. Revision 0 and a null `installed` mean the operator has made no choice. To inspect a GUID without a local attachment use `tn federation peer --guid NETWORK_GUID`.

If home presents a different key, verify both fingerprints independently. Follow [the attachment replacement procedure](invitations.md#resolve-a-changed-network-key) to select the new key in the participant home. Run `tn federation peer home` again. The operator still has the previous key. To change the operator's decision too, substitute the reported revision and both verified key fingerprints below. The invitation fingerprint covers a different document.

```sh
tn federation replace-peer home --revision 1 --previous OLD_KEY_SHA256 --next NEW_KEY_SHA256
tn federation peer home
```

Check the network, peer GUID, installed and proposed fingerprints at the operator console before typing `yes`. The first switch advances the revision to 2. Retry a lost reply with the original revision and fingerprints. After any further switch, inspect the current decision and start a fresh review.

Earlier agreements remain visible in `tn federation show` as history. Its `accepted` field describes the recorded receipt. Use `tn federation peer` to check the operator’s current choice. Give a new agreement under the replacement key a fresh local name with `--name`. Its revisions start independently. Existing local registrations and visits retain their terms. The earlier sponsor cannot renew a visit while its key is unselected. **Selecting a former key again can reactivate its unexpired evidence and mandates.** Review them before switching back. See [the operator decision](../decisions/0100-peer-authority.md) and [replacement scenario](../../tests/acceptance/federation/peer.rs).

## Offer a credential

At home, compare the family authority and subject GUIDs on the operator console. Review the exact terms and record before approving.

```sh
tn whoami
tn federation offer family --identity personal --out offer.json
tn federation show family
```

This discloses the two authority credentials, the subject GUID and public credential, source revision, agreement revision, deadline and signatures. The local names stay private. The default validity is one day. Use `--through UNIX_SECOND` to choose the last valid second. An operator can use `--subject GUID` instead of a local persona. A separate placement offer such as `tn federation offer family --identity personal --collection notes --name calendar --out location.json` reveals the collection GUID, provider credential, endpoint and assignment revision. A placement alone supplies no credential for the subject.

## Accept and acknowledge

Send offer.json to family. There, inspect the subject, evidence, expiry and issuer pin. Acceptance requires confirmation by the family operator.

```sh
tn federation inspect offer.json --peer home
tn federation accept offer.json --peer home --out receipt.json
tn federation list
```

For a placement, use the corresponding file and give the acceptance a separate local name with `--name calendar`. Use that same name for every revision. Return receipt.json to home. There run the following.

```sh
tn federation ack family receipt.json
tn federation show family
```

The receipt reports a recorded decision about evidence. To read a family note, [enroll a family persona](tn.md#read-a-family-note-and-return-home). Grant access to that local subject. The destination keeps its own enrollment even after the evidence expires.

## Renew or exit

After rotating the home key, run `tn federation refresh family --out next.json` at home. Send the new file for inspection, acceptance and acknowledgment as above. A higher agreement revision can extend the deadline or carry a newer recognition. Family can review the previous assertion until it accepts the update, stops relying or reaches expiry. Its local credential and assignments remain independent. An imported statement cannot be exported as a local decision.

To end the agreement at home run `tn federation withdraw family --out end.json`. Deliver and accept this file just like an offer, then acknowledge its receipt. Withdrawal permanently closes this scope. At family, to stop relying immediately without waiting for home, run `tn federation withdraw home --out stopped.json`. Send that receipt for acknowledgment. Only a later revision with fresh approval can resume reliance after this local stop.

Use `tn federation list` for outstanding deliveries. An outbound decision stays pending until a matching signed receipt arrives. Retry an interrupted operator request with the same choices. If the decision is already listed, use `tn federation show NAME --out copy.json` to resend the recorded offer or receipt. Delayed acknowledgments cannot confirm newer offers. A disconnected recipient can use earlier evidence through its deadline. A withdrawal closes the evidence agreement. Review local permissions and [withdraw remaining grants](invitations.md#end-access) separately. Earlier copies survive.

## Wire evidence

The [public SDK](../../crates/trust-client/src/federation.rs) verifies a signed `irs/federation/1` with the independently pinned issuer. Its body contains `terms` (recipient credential, subject, nullable collection, revision, through, withdraw) followed by `record` (one signed `irs/recognition/1`, null for withdrawal). The recipient signs `irs/federation-receipt/1` containing the reference of the signed agreement and the Boolean `relied`. This flag records acceptance for evidence review only. See the [ordered types](../../crates/trust-protocol/src/federation.rs) and [executable exchange](../../tests/acceptance/federation.rs). The operator consoles approve local requests over IPC. Exchanging the resulting files requires no peer session.
