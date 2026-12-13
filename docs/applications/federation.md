# Recognize one record from another network

Mira wants to read a supper note at family under the key she uses at home. She agrees that family may learn which network issued that credential. For an unrelated pen name, create a fresh persona and [enroll directly](tn.md#read-a-family-note-and-return-home) without presenting a home statement.

## Pin both operators

Run [two independent local networks](tn-node.md), each with its own home and console. Exchange [invitations](invitations.md) and verify fingerprints independently. At home, join family as `family`. At family, join home as `home`. Keep the home context on `personal@home`. Each operator uses its own installation below. Use new output filenames inside private directories (0700) and transfer only the indicated files. The exchange is signed and **readable by anyone with a copy**.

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
tn --context personal@family whoami
```

The receipt reports a recorded decision. Check current recognition before each introduction. Family must still [permit the two circuits and private lookup, then grant the item](invitations.md#share-fridays-note-with-a-separate-reader) using the subject GUID and the family operator's own network and storage GUIDs. Use `tn --context personal@family get ADDRESS` with the address supplied by the family host. No price or permission is implied by the agreement. For recognition in the reverse direction exchange a separate offer.

## Renew or exit

After rotating the home key, run `tn federation refresh family --out next.json` at home. Send the new file for inspection, acceptance and acknowledgment as above. A higher agreement revision can extend the deadline or carry a newer recognition. Family can still use the previous credential until it accepts the update, stops relying or reaches expiry. Conflicting credentials block fresh introductions. Conflicting assignments block only their collection. An imported statement cannot be exported as a local decision.

To end the agreement at home run `tn federation withdraw family --out end.json`. Deliver and accept this file just like an offer, then acknowledge its receipt. Withdrawal permanently closes this scope. At family, to stop relying immediately without waiting for home, run `tn federation withdraw home --out stopped.json`. Send that receipt for acknowledgment. Only a later revision with fresh approval can resume reliance after this local stop.

Use `tn federation list` for outstanding deliveries. An outbound decision stays pending until a matching signed receipt arrives. Retry an interrupted operator request with the same choices. If the decision is already listed, use `tn federation show NAME --out copy.json` to resend the recorded offer or receipt. Delayed acknowledgments cannot confirm newer offers. A disconnected recipient can use earlier evidence through its deadline. A withdrawal removes one source of recognition. Check other sources and [withdraw remaining grants](invitations.md#end-access) separately. Earlier copies survive.

## Wire evidence

The [public SDK](../../crates/trust-client/src/federation.rs) verifies a signed `irs/federation/1` with the independently pinned issuer. Its body contains `terms` (recipient credential, subject, nullable collection, revision, through, withdraw) followed by `record` (one signed `irs/recognition/1`, null for withdrawal). The recipient signs `irs/federation-receipt/1` containing the reference of the signed agreement and the Boolean `relied`. See the [ordered types](../../crates/trust-protocol/src/federation.rs) and [executable exchange](../../tests/acceptance/federation.rs). The operator consoles approve local requests over IPC. Exchanging the resulting files requires no peer session.
