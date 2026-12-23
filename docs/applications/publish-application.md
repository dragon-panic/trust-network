# Publish a signed application

Issue a copy of Notes under a new application identity. The [host](tn-app.md) can inspect it even on a machine without a desktop. The publisher signs with a dedicated application wallet. A reader's authority to sign an IDS record or recommend an editor gives them no access to this key.

Start at the repository root after the [Linux build](../../GETTING_STARTED.md#build-on-linux). Use two Bash terminals and the same environment in both. Choose short, unused paths on private storage for this local exercise.

```sh
export PATH="$PWD/target/debug:$PATH"
export TN_HOME="$HOME/.tn-release-lab"
export publisher="$HOME/.tn-notes-publisher"
umask 077
```

## Enroll Notes

In the first terminal initialize a disposable network, then leave its operator console running. Keep the network ID and key fingerprint from `tn init` and the `archive` GUID from the readiness line.

```sh
tn init --network home
tn start --archive
```

In the second terminal, create the publisher home. Compare the network and fingerprint with the operator's output before continuing.

```sh
tn-app publisher init "$publisher" "$TN_HOME/networks/home"
```

The home holds an **unencrypted application wallet** in `wallet`, the attachment in `publisher.json` and a private publication journal. Keep them together on protected storage and back them up between commands. The journal remembers which release numbers have been used and contains the original delivery objects and reader material. Anyone with the wallet can sign as this application.

Run the following commands one at a time. The operator console asks about the new identity and service circuits, then placement of its `tn-applications` collection. Check the subject, key, services and IDS before accepting. This enrollment chooses the network as [recovery signer](../services/directory.md#change-the-signing-key).

```sh
tn-app publisher enroll "$publisher"
tn-app publisher assign "$publisher"
```

An already enrolled publisher can supply its own dedicated owner-only wallet as a final argument to `init`. This copies the key. Use one active signing home. For an existing assignment, use `tn-app publisher placement "$publisher"` to inspect it. After rotation preserve the home and journal, replace the wallet with the recognized key for the same GUID and continue the release numbering.

Review the placement, including the provider's endpoint. Making it public allows readers to look up the assignment. To define the collection and disclose that placement, paste the `approval` digest from `assign` or `placement` when prompted.

```sh
read -r -p 'Approved placement digest? ' approval
tn-app publisher setup "$publisher" "$approval"
```

A different assignment requires another review. Neither the sponsor of the storage nor the provider acquires the application's signing key.

## Sign release 1

Read the [Notes declaration](../../applications/notes/declaration.json) and review the component. The example uses the checked-in Wasm. To use your own build, follow the [portable editor guide](portable-guest.md#build-outside-the-checkout) and substitute the packed component path.

```sh
bundle="$publisher/notes-1.tnapp"
tn-app publisher sign "$publisher" applications/notes/declaration.json \
  applications/fixtures/notes.wasm 1 "$bundle"
tn-app releases inspect "$bundle"
```

Review the version, description, offers, requested operations, key and complete package digest. Signing and inspection run locally and start no component. The signer supplies the network, subject, public key, sequence, component length and digest. Supplied values must agree. The last sequence can be repeated for identical bytes at a new output path. A changed declaration or component needs a higher number, even if the displayed version stays the same.

## Publish, then announce

The command below approves zero-price retention for one day, public distribution of the exact release and advancement of two names. Use the SHA-256 digest of the **whole bundle** from inspection. Keep these shell variables for retries.

```sh
read -r -p 'Approved bundle SHA-256? ' digest
read -r -p 'Archive GUID? ' archive
through=$(( $(date +%s) + 86400 ))
tn-app publisher publish "$publisher" "$bundle" "$digest" "$archive" "$through" \
  --latest-after 0 --feed-after 0
```

The [publisher](../../runtime/tn-app/src/releases/publish.rs) submits and releases the immutable records, then reads the bytes back from the Archive before advancing a name. Add `--encoding packbits` to use bounded compression for delivery. The signed bundle and its digest remain unchanged.

| Result | What to share |
| --- | --- |
| `exact` | Copy this release. A subscriber can cite the precise signed IDS revision. |
| `latest` | Copy the latest link. Opening it looks up the current public edition. |
| `feed` | Share the application's stable [publication](publications.md). It retains up to eight announcements, newest first. |

Omit either advancement flag to leave that item alone. With neither flag, only the immutable delivery and release are published. The first feed also creates the application's descriptor. Its location is independent of the optional home publication. For the next announcement use the current revision of each item you want to advance, for example `--latest-after 1 --feed-after 1`. Each item must still have the expected public sequence and record revision.

If a reply is lost, repeat the same command in the same home with the original bundle, Archive, absolute retention deadline, encoding and expected revisions. The journal distinguishes submission from public release and tracks each listing separately. Do not increase an expected revision just because the first attempt timed out.

Once staging has finished, the original bundle file can disappear without preventing recovery. Resume with the same digest, Archive credential, still-future deadline in Unix seconds and flags. For the first example use

```sh
tn-app publisher resume "$publisher" "$digest" "$archive" "$through" \
  --latest-after 0 --feed-after 0
```

## Retain the same release at a second Archive

To move from donated storage to dedicated capacity, start a [standalone Archive](tn-node.md#optional-local-services) in a third terminal. Use the same environment as above and a new private service home. Approve enrollment in the first terminal. Keep the service running.

```sh
tn-node --home "$HOME/.tn-dedicated-archive" archive \
  --network "$TN_HOME/networks/home" --capacity 1073741824
```

In the second terminal, use the publisher's `subject` from `init` and the standalone Archive's `guid`. Review the circuit request in the operator console. Then approve zero-price retention of the staged ciphertext under the application's own agreement and keep the returned signed receipts.

```sh
read -r -p 'Application subject GUID? ' subject
read -r -p 'New Archive GUID? ' dedicated
tn network permit home "$subject" "$dedicated"
deadline=$(( $(date +%s) + 86400 ))
tn-app publisher retain "$publisher" "$digest" "$dedicated" "$deadline"
```

Retry with the same supplier and deadline to recover the same order. A changed supplier or deadline creates another agreement. The original order remains in force. Readers can select the new supplier without changing the [release address or application identity](../protocols/application-releases.md).

A link carries no private key, approval to install or permission to read someone's letters. The [reviewed-input limit](../../plans/local-applications.md#safety-criteria-before-running-third-party-bundles) still applies. Publishing an independent build cannot put it on a host's reviewed list.

## Check the walkthrough

After preparing the [IPC launcher and application programs](../../tests/sandbox/README.md#check-local-applications), run `~/.local/bin/tn-ipc-test apps distribution`. The [publisher check](../../tests/application-runtime/publisher.py) creates fresh identities, refuses the wrong placement and bundle digests, checks all three published addresses and removes the original bundle before resuming. It repeats the second Archive order and compares the signed receipts.
