# Share files on a personal network

Mira has a recording on her laptop. She can put it in her private library, play it in Viewer and give Jo access to one recording. Jo can keep a local copy or create a share of his own. Each decision has its own prompt.

This walkthrough uses Linux, one trusted account, local IPC, signed example packages and zero-price services. Use a short, private home on encrypted storage. Start with disposable data. The example developer key is public. The host and restricted worker both check the exact component they accept.

## Install and open the consoles

Follow [Linux setup](../../README.md#build-and-test-on-linux) and [media dependencies](tn-app.md#play-a-trusted-local-film). Cache the separate Cargo workspaces and build the sibling programs once from the repository root.

```sh
cargo fetch --locked
cargo fetch --locked --manifest-path experiments/local-applications/Cargo.toml
cargo fetch --locked --manifest-path experiments/local-applications/media/Cargo.toml
experiments/local-applications/build-files.sh
```

In each of three terminals at that root set the same paths.

```sh
export PATH="$PWD/target/tn-files/release:$PATH"
export TN_HOME="$HOME/.tn-files"
packages="$PWD/experiments/local-applications/fixtures"
```

1. In the first terminal run `tn init --network home` once and choose a vault passphrase. Run `tn start --archive --records`. Leave this operator console open. Copy the `supplier` GUID from its ready message. The record Directory is optional.
2. In the second run `tn-agent serve --files` and unlock the vault. This explicitly trusts the sibling `tn-app` to list keys, establish connections and request private operations, signatures and reader decisions. Use only binaries you control. The agent asks separately about sensitive operations.
3. In the third, run `supplier='GUID'` with the copied GUID in place of `GUID`. Run the following commands one at a time. Compare the identity and network in the agent and operator consoles before typing `yes` for a decision. Save Jo's enrollment GUID for the reader prompt.

```sh
tn persona create mira
tn network enroll mira --network home
tn persona create jo
tn network enroll jo --network home
tn-app --files "$packages/files.tnapp" --persona mira --supplier "$supplier" --setup --line
```

Approve opening Files, then the initial private collections and key. Omit `--setup` on later runs. Give each new persona its own first setup. Save the printed library key collection GUID for [recovery](recovery.md#file-libraries-and-supplier-contracts). Search and refresh open signed IDS descriptions without buying blocks. Each page shows up to 12 rows. Use `next`, `previous`, `select 2` and the actions displayed below the list. In `--tui`, use arrows or **j** and **k**, **l** for the library, **s** for shares, **o** for a link, **Tab** for local files, **Enter** for details or playback, **:** to type a command and **q** to close. Private prompts take a line of input.

## Save without sharing

Choose `library`, then `import`. Enter one file per line and finish with an empty line. For a tree, use `folder` and enter its directory once. Review names, skipped entries, count and size. Exclude unwanted row numbers, then rename entries with a row number, space and display name. A blank line finishes each list. Relative folder names in the review become part of the saved name.

Approve the read-only snapshot. Decline the next prompt to keep a private draft alone. To save later, choose `local`, select the draft and use `save`. A private save signs the sealed bytes and an encrypted library description. Identical files with compatible media types can reuse a single stream. A saved item appears in `library`. It creates no share. There is no directory watcher or automatic upload.

To replace an existing item, capture a new draft and decline its immediate save. Open the old item in `library`, choose `replace` and select the new draft. Review the current revision before saving. Existing publications still point at their original streams. To include a replacement, edit the publication and select the new version in the ordered list. A different media type requires a new sealed stream.

A private file saved through plain `tn start` can stay at the IDS. To share it, start an Archive, grant the persona circuit access and open Files with `--supplier GUID`. Select the library entry and choose `retain`. Approve reading it, then review the verified block count, bytes, supplier and one-year zero-price term. Files saves a new private description if it needs to add the root. To place an existing root elsewhere, supply the new destination first and repeat `--supplier` for sources. Keep the receipts in the Files workspace. Changing storage leaves existing publications alone.

Use `check` on a library entry to verify its contents and remember the local plaintext fingerprint for future imports. A new installation can reuse a listed stream directly without this read. Reimporting a local path relies on fingerprints known at this installation.

The picker accepts up to 256 regular files totaling 128 MiB per operation, with at most 2,048 tree entries and 24 directory levels. It skips symlinks, multiply linked files, special files, inaccessible mounts and protected installation directories. Select changed files again. Keep private keys and link files outside trees you intend to import.

## Open a recording after Files closes

Use the supported WebM fixture to exercise video and audio. From the repository root generate a four-second recording in a new directory.

```sh
work=$(mktemp -d)
sh experiments/kerux/kerux-fixture.sh "$work/film"
printf '%s\n' "$work/film/film.webm"
```

Import the printed file as Mira and approve its private save. Quit Files. Start the independently signed player.

```sh
tn-app --viewer "$packages/viewer.tnapp" --persona mira --supplier "$supplier" --line
```

Select the recording, choose `play`, approve the read, enter `4` seconds and approve playback. Viewer supports the [restricted player format](tn-app.md#play-a-trusted-local-film) with a whole-second duration of 1 to 40 seconds and a 64 MiB input limit. The host passes a sealed in-memory file to the presenter. It has its own local list and independently opens the library key, description and file through IDS. A warm service cache can supply blocks after verification. A missing key, denied read or unsupported format ends the operation.

### Open the same resource from another application

The [library adapter](../../applications/tn-app/src/desk/library.rs) defines the data a compatible client needs. Resolve the owner's `personal/library-keys/1` and `personal/library/1` collections. Obtain independent approval to open the protected `personal/library-key/1` value. Use that secret to open a `personal/file-entry/1` description. It contains the display name, a stable member ID, the exact IDS data address, the author's signed record, a file key and an optional retained CAS root.

Open the exact item with the SDK. Check the revision and signed payload against the author evidence. Verify the complete sealed data before decrypting with the file key and schema as associated data. The supported schemas are `personal/sealed-webm/1`, `personal/sealed-pdf/1`, `personal/sealed-text/1` and `personal/sealed-file/1`. A schema states the author's intended type. The decoder still checks the media. The [publications](../../applications/tn-app/src/desk/shares.rs) in `personal/shares/1` use `personal/share/1` and a separate key per publication. Viewer needs no access to that collection to play the owner's private recording.

## Give Jo a link

1. Reopen Files as Mira without `--setup`. In `library` select a row and use `share`. To assemble a collection, choose `new` and enter member numbers in order, such as `2 1`. Each member stays independently selectable.
2. Enter a title, description, space-separated tags and Jo's GUID. Use a blank lifetime for seven days. Review the author, type, size and audience. Approve publication and reader access separately. The operator may also need to admit the reader to service circuits and allow assignment lookup. These approvals never transfer the owner's library key.
3. Select the publication in `shares`. Use `link`, then `following` for the latest description under this key or `exact` to pin this revision. Supply a new filename outside the participant home and approve key release. Send the owner-only file privately. A named link still requires the reader's credential.
4. Quit Files and run `tn-app --files "$packages/files.tnapp" --persona jo --supplier "$supplier" --setup --line` for Jo's first session. Use `received`, `open`, enter the link filename and approve opening the share. Select a member. Choose `download` to verify and retain that revision in Jo's Files workspace. Choose `save` to put it in Jo's private IDS library. Each is optional.
5. In Jo's `local` list, select a saved download and choose `share` to publish it under a new title. The original author stays visible. This reuses the retained stream without uploading the recording again. Independent retention is necessary if Jo needs supply beyond the current agreement.

For **anyone with the link**, type `anyone` at the audience prompt. The operator admits a separate signing identity for this link. Anyone holding the file can forward it or act as that reader until expiry or withdrawal. The link has no authority to spend the publisher's credits. A visitor with a trusted network pin at `$TN_HOME/networks/home` can use the link without a personal vault.

```sh
tn-app --files "$packages/files.tnapp" --guest /path/to/private.link --supplier "$supplier"
```

Use `search` for titles, tags, descriptions, names, author GUIDs or media types. Use `details` to see members and `check` to verify a selected stream. Use `edit` to change the description, reorder members or rotate the key for a new audience. Blank fields keep their values. A dash clears a description or tags. Supply new links after rotation. `stop` withdraws reader grants and retires this publication. A person who already kept the stream key and root can still obtain and decrypt available ciphertext. Removing a local copy with `remove` has no effect on the publication.

## Restart, move or recover

- Use `retry` for an interrupted submission. The host retains the exact signed proposal in the encrypted workspace. Refresh to see current IDS state. A verified competing revision supersedes an obsolete edit. Review the new revision before preparing a replacement. Check an exact link against its pinned revision. A later revision cannot substitute for it.
- Use `--offline` to open local downloads under the previously authorized persona and unlocked agent. The list identifies the saved revision. In Files, `shares` opens the last locally indexed descriptions with offline revision labels. Return online and choose `reindex` to rebuild from IDS. Guest readers can use `--offline --guest FILE` with the same link. An online open always checks the assigned IDS.
- Another installation needs the same network pin, persona credential and private library protection key. For a controlled local trial, stop the agent, copy the encrypted `vault.json` and `networks/home` into an empty private participant home under your control and restart the agents. This duplicates **every key in the vault**. Never send that vault to a reader. Avoid concurrent key management. The second installation needs no application catalog. These local endpoints require the same machine and trusted account. [Cross-device transport](../architecture/transport.md) is separate work.
- Each file uses an immutable data record and a versioned description. Up to 16 members and eight readers fit the application model. The encrypted publication must also fit the 32 KiB inline limit. The default host block cache is 512 MiB. `--quota` specifies bytes. Cache pressure can prevent an offline save. Remove unwanted downloads or increase the quota. Drafts occupy separate space.
- Stop with `quit`, `tn agent lock` and `tn stop`. Protect the participant vault, service keys, IDS history, block holdings and local workspace separately. See [operator recovery](tn-node.md#storage-and-restart).

Run the unattended trial with `"$HOME/.local/bin/tn-ipc-test" experiment experiments/local-applications/files.py`. It uses disposable homes and virtual audio and video devices. See the [launcher setup](../../tests/sandbox/README.md).
