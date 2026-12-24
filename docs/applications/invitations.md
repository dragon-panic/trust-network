# Invite a participant

Use an existing [local operator](tn-node.md) or an independently operated network. Choose a private LAN for separate machines or [local IPC](#publish-and-check) for separate homes on one Linux host. Keep the operator and agent directories private.

## Join over a private LAN

Use two Linux installations with different private IPv4 addresses on the same isolated LAN. The following example uses link C in the [virtual lab](../../tests/netlab/README.md#read-a-note). Replace each address and interface name with the actual primary address and device on that machine. Both machines need accurate time. Keep UDP ports 44443 and 44444 available on both sides. Keep the operator and reader in separate private homes with the binaries on `PATH`.

### Prepare the laptop

Choose a local alias, here `family`. In a fresh home run

```sh
export TN_HOME="$HOME/.tn-reader"
tn -o json network prepare family --device alt0 \
    --directory 10.77.3.1:44443 --storage 10.77.3.1:44444 > peer.json
```

Send only `peer.json` to the operator over a trusted channel. It contains both socket addresses and one public neighbor certificate. The matching private key stays under `$TN_HOME/links/family`. Repeating this command with the same settings reuses that key. Another network needs its own alias, key and free local ports. Preparation, inspection and attachment work before starting an agent.

### Prepare the host

Use the [operator instructions](tn-node.md#serve-one-reader-on-a-private-lan) to install the approved neighbor settings, export `contact.json` and start the node. Set the host's `TN_HOME` and `PATH` in each terminal. Resume the [personal network example](../../GETTING_STARTED.md#start-a-personal-network) at terminal 2 with `tn-agent serve`. In the third terminal, stop after the first `tn get` and keep both consoles running. Save the value of `$key` for the grant.

In the client terminal on the host, with the same `TN_HOME`, run

```sh
tn network invite home --contact contact.json --once --out family.json
```

The operator approves publishing the offer. Omit `--once` for attachment alone. Send `family.json` to the laptop. Compare the printed fingerprint independently. Keep both operator wallets, the transport key files and the agent home on the host.

### Verify and attach on the laptop

```sh
tn network join family.json --inspect
tn network join family.json --name family --fingerprint DIGEST
tn network list
```

Check the proposed network key, service GUIDs, addresses and expiry. The verified challenge installs a time-limited reader claim. If the IDS is unavailable the client reports **attached, delivery pending**. Restore the approved link and retry the intended operation. The client uses its saved claim to set up delivery again. Run one client at a time per pair of fixed ports. Use a new invitation and `--replace-endpoint` to approve a new signed contact after expiry or relocation.

To enroll, initialize a vault once with `tn-agent init` and run `tn-agent serve` in a separate trusted terminal with the same `TN_HOME`. Use the offer GUID from inspection. The operator serves as recovery signer. Approve registration and the claim on the laptop, then check that exact credential on the host console.

```sh
tn persona create jo
tn network enroll jo --network family --offer OFFER_ID
tn persona use jo --network family
tn whoami
```

If approval takes longer than the reply window, the decision may already have taken effect. Retry the same offer and key to recover the receipt. Send Jo's public GUID to the owner. After [the four separate decisions](#share-fridays-note-with-a-separate-reader), run `tn get ADDRESS` with the original address the owner supplied. The laptop has no operator privileges. Its local agent signs introductions and its SDK checks the record signature and IDS acceptance.

## Join a local workshop

After [creating a workshop](tn-node.md#create-another-network), give Jo a copy of the printed Jo file and compare its SHA-256 fingerprint by another trusted route. Repeat with Lee and the Lee file. Both need local IPC access to the operator. An invitation includes the authority, endpoint and an expiring offer reference. It contains no participant key.

On Jo's installation, use a separate empty `TN_HOME` for both the agent and the client. Initialize once with `tn-agent init` and keep `tn-agent serve` running in its own terminal. With the workshop running, replace `DIGEST` with the independently confirmed fingerprint and `OFFER_ID` with the offer GUID from inspection.

```sh
tn network join jo.json --inspect
tn network join jo.json --name workshop --fingerprint DIGEST
tn network enroll student --network workshop --fresh --offer OFFER_ID
tn persona use student --network workshop
tn whoami
```

Use a new persona name. The agent asks to create it, sign its registration with the workshop as recovery signer and claim the offer. The workshop operator checks the credential and offer before approving. If a reply goes missing, repeat the enrollment with the same name and offer. The agent reuses the exact initial key and asks again for the two signatures.

The operator can now allow circuits to the workshop directory and IDS. On the operator's installation substitute Jo's workshop GUID and the two service IDs shown by `tn network status workshop`.

```sh
tn network permit workshop JO_ID NETWORK_ID
tn network permit workshop JO_ID IDS_ID
```

After those approvals, run `tn collections` as Jo. Repeat the procedure for Lee with a different home and offer. Both installations can call their persona `student`. Each gets an independent GUID and public key. Opening another person's collection still requires their permission.

## Publish and check

On the inviting installation run one of these commands. Start the local node and choose a new filename in a directory accessible to the intended recipient.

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

The LAN version uses `tn/invitation/2` and `tn:join:2:`. The final field `contact` contains the public signed bindings. The bootstrap method names the routed directory. Use a file or pasted link for this larger invitation. Version 1 inputs are limited to 16 KiB and version 2 to 128 KiB. The [Python example](../../interop/attachment.py) and SDK check the same canonical bytes, fingerprints and access signatures.

## Offer one enrollment

An operator can consider one signed application through an expiring reference. The offer contains no bearer secret. The operator has to confirm the applicant's GUID, credential fingerprint and transaction on the trusted local console. On the inviting installation run the following.

```sh
tn network invite home --once --seconds 600 --out home-once.json
```

Before contacting the operator, `tn` saves the offer ID, expiry, lifetime and attachment fingerprint under `$TN_HOME/offers`. If the operator reply goes missing, repeat the command in that home. The pending offer keeps its original expiry. If an output file already exists, use another name. After `tn` receives the decision and prepares the output, a new invocation normally asks for a new offer.

For scripts, choose a fresh UUID before the first call and include `--operation UUID` on every attempt. This also works if the script lost the CLI output. Keep the same contact and lifetime. A withdrawn, claimed or expired offer cannot be reissued. To start another offer while one is pending, provide a fresh UUID. This leaves the earlier offer in place until withdrawal, use or expiry.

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

The reader sends its public GUID. The owner and operator compare it with the intended participant. For the [orchard example](../../GETTING_STARTED.md#start-a-personal-network), replace `FRIDAY_KEY` with the hex digest in `$key`. Use the network and storage GUIDs from `tn whoami` and `tn status` for a locally assigned note. For another IDS check the current assignment first. The owner can request each decision separately. A restricted enrollment starts without circuit admission.

```sh
tn network permit home READER NETWORK_GUID
tn network permit home READER STORAGE_GUID
tn access lookup notes READER --allow
tn access grant notes/FRIDAY_KEY READER --through 2100000000
tn access list
tn address notes/FRIDAY_KEY
```

The first two commands ask the operator for permission to open circuits to the directory and IDS. The third asks the directory to reveal the collection's placement. The fourth asks the owner's agent to sign a read grant for one item through the chosen inclusive Unix second. Check its exact service credential, subject, collection, item, reader and expiry. It gives no list, subscription, signing or decryption rights. A successful read still requires all the independent decisions. Send the printed address to the reader. On that installation run `tn get ADDRESS` in the right context.

### Recover a permission receipt

Each invocation of `tn network permit` or `tn access lookup` starts a new instruction unless you pass `--operation ID`. The same rule applies to `tn private hide` and `tn vault hide`. For a scripted request, choose a fresh UUID and record it with the command before dispatch. The CLI saves the network credential and exact instruction under `$TN_HOME/permissions/ID` before contacting the operator. If you let the CLI choose the UUID, look for the operation in the result, error message or that private directory.

After a lost reply, rerun the same command with `--operation ID`. Check the ID and terms again at the operator console. A retry of an old allow can recover the signed receipt while the reader remains blocked by a later denial. To authorize that reader again, issue a new instruction.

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

Inspection alone changes nothing. If a join proposes a different key for an attached network GUID, the client shows both key fingerprints and [rejects the conflicting invitation](../decisions/0100-peer-authority.md). You can continue using the installed attachment in the CLI and desktop. No follow-up command is needed to keep it.

To approve a replacement, confirm the new invitation digest and both key fingerprints independently, for example by calling the operator at a number you already know. Use the existing local name. Run `tn network join family.json --name family --fingerprint NEW_INVITATION_DIGEST --replace-pin OLD_KEY_SHA256`. A changed endpoint or LAN contact also requires `--replace-endpoint`. A live answer from the proposed key is required after the comparison. The client keeps the old authority under `pin-history/NETWORK_GUID/OLD_KEY_SHA256`. Select a context explicitly for the new key. Earlier records remain tied to the earlier pin.
