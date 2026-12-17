# Invite a participant

Use an existing [local operator](tn-node.md) or an independently operated network. Start the original node and leave it running. This exercise uses separate homes on the same Linux host. Only exchange the invitation. Keep the operator and agent directories private.

## Publish and check

On the inviting installation run one of these commands. Choose a new filename in a directory accessible to the intended recipient.

```sh
tn network invite home --out home.json
tn network invite home --qr
tn network invite home --qr-file home.png
```

The text command prints a link and a fingerprint. Check the fingerprint **independently**, for example in person with the operator. A copied invitation and a digest from the same message can both be substituted. Anyone can copy this public information. It names a network GUID, public verification key and local directory endpoint. It contains no persona, signing secret or service grant. A path can reveal a username. Check the location before distributing it.

## Attach to another network

Keep your existing home and current persona. The following example uses an invitation received as `family.json`. On the joining installation choose your own local name. Inspecting the file contacts no service.

```sh
tn network join family.json --inspect
tn network join family.json --name family --fingerprint DIGEST
tn network list
```

Alternatively run `tn network join` and paste a link from the operator or a QR reader. Use `--link LINK` or `--scan family.png` in place of the input file. QR generation uses `qrencode` and scanning uses `zbarimg`. Both run locally with fixed arguments. Files and pasted text require neither utility. A QR image cannot connect machines without a shared [IPC endpoint](../architecture/transport.md).

The client checks the supplied fingerprint before asking the expected issuer to sign a fresh answer. A conflicting credential fails. If the same network has moved to a different endpoint, inspect the new invitation, confirm its new digest separately and add `--replace-endpoint` to the second command. An unsupported method or offline operator leaves the current attachment intact. The selected context and any pending work remain unchanged.

Enrollment is a separate [operator decision](tn.md#attach-and-register). On your own second installation, choose between [a separate reader](private-collections.md#give-a-separate-reader-access-to-ciphertext) and [transferring selected material](tn.md#bring-a-selected-persona-to-another-installation). A public invitation grants no access to someone else's records.

## Wire example

The text file is UTF-8 JSON. In field order the compact serialization of [Invitation](../../crates/trust-client/src/invitation.rs) has `format` equal to `tn/invitation/1`, `issuer` containing `id` and `key` byte arrays, `bootstrap` containing `method` and `endpoint`, and optional `enrollment`. The fingerprint is the address of these canonical bytes. A link uses the prefix `tn:join:1:` followed by the lowercase hexadecimal bytes. A QR code encodes that same link. An issuer pin is checked independently of every route and assignment.

## Offer one enrollment

An operator can consider one signed application through an expiring reference. The offer contains no bearer secret. The operator has to confirm the applicant's GUID, credential fingerprint and transaction on the trusted local console. On the inviting installation run the following.

```sh
tn network invite home --once --seconds 600 --out home-once.json
```

Verify and join as above. On the recipient, use the printed offer ID for a separate request. The operator is the recovery signer for this registration and can approve a replacement signing credential. Choose a fresh reader for independent withdrawal.

```sh
tn persona create reader
tn network enroll reader --network home --offer OFFER_ID
tn persona use reader --network home
tn whoami
```

Confirm the registration and the claim binding it to this offer in the agent. An offer is valid for 1–86,400 seconds, default 600, until the indicated Unix second. Unused offers can be withdrawn with `tn network withdraw home OFFER_ID` at the inviting installation. Expiry and withdrawal affect the offer alone. A public attachment remains usable.

On approval the operator records a reservation for the signed claim, registers the exact application and signs the enrollment decision. It can finish an interrupted reservation after a restart. Retry the same request with the same key to obtain the same receipt. A different claim cannot take over a reservation. An enrolled identity still needs separate introduction, assignment visibility and service permissions. A direct operator-approved enrollment without an offer is an independent decision.

The [public client](../../crates/trust-client/src/invitation.rs) verifies `tn/enrollment-offer/1` signed by the pinned network. The body contains `reference` with the public ID and expiry, and `status`. The approved claim is the digest of a signed `tn/enrollment-claim/1` binding that offer ID, the network credential and the ordinary signed registration. The client also checks current recognition.

## Share Friday's note with a separate reader

The reader sends its public GUID. The owner and operator compare it with the intended participant. Use the network and storage GUIDs from `tn whoami` and `tn status` for a locally assigned note. For another IDS check the current assignment first. The owner can request each decision separately. A restricted enrollment starts without circuit admission.

```sh
tn network permit home READER NETWORK_GUID
tn network permit home READER STORAGE_GUID
tn access lookup notes READER --allow
tn access grant notes/FRIDAY_KEY READER --through 2100000000
tn access list
tn address notes/FRIDAY_KEY
```

The first two commands ask the operator for permission to open circuits to the directory and IDS. The third asks the directory to reveal the collection's placement. The fourth asks the owner's agent to sign a read grant for one item through the chosen inclusive Unix second. Check its exact service credential, subject, collection, item, reader and expiry. It gives no list, subscription, signing or decryption rights. A successful read still requires all the independent decisions. Send the printed address to the reader. On that installation run `tn get ADDRESS` in the right context.

## End access

```sh
tn access withdraw GRANT_DIGEST
tn access list
tn access lookup notes READER --deny
tn network permit home READER STORAGE_GUID --deny
tn network permit home READER NETWORK_GUID --deny
```

The list describes the local record of signed grants and withdrawal attempts. A pending withdrawal has no confirmed receipt. Retry with the same digest. Check every applicable grant. A provider withdrawal applies to subsequent checked requests, even on an existing circuit. A request already authorized can finish. Revoking a service introduction affects **all** use of that service by this reader. A lookup refusal alone cannot erase a known route. Keep admission or lookup if other grants still need it. Previously disclosed data can survive all three withdrawals.

## Move the note

Pin the replacement as `barn` and follow the [operator procedure](private-collections.md#move-encrypted-history-to-another-ids), substituting `tn access move notes barn --export FILE` and `tn access move notes barn --handoff HANDOFF` for the two owner commands. A frozen writer cannot accept new edits. Check the signed cutoff, destination credential, new assignment revision and original receipt. The owner's address still works after restarting the new IDS. A replacement requires new admission and service grants. If it goes offline the directory can still verify credentials. Losing the directory stops fresh introductions and directory-dependent service checks.

## Resolve a changed network key

Inspection alone changes nothing. If a join with a matching invitation digest proposes a different key for the same network GUID, the client shows the installed and proposed key fingerprints and suspends use of the network across restarts. Retain the original files. Contact the operator independently, for example by calling a number you already know.

To reject the change, join again using the verified original invitation and its fingerprint. To approve a replacement, confirm the new invitation digest and both key fingerprints independently. Run `tn network join family.json --name family --fingerprint NEW_INVITATION_DIGEST --replace-pin OLD_KEY_SHA256`. A changed endpoint also requires `--replace-endpoint`. A live answer from the proposed key is required after the comparison. The client keeps the old attachment under `pin-history/NETWORK_GUID/OLD_KEY_SHA256`. Select a context explicitly for the new key. Earlier records remain tied to the earlier pin.
