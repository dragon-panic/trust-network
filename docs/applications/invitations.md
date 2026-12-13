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
