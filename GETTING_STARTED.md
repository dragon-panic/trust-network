# Run your own Trust Network

Invite Jo to a Friday screening. You'll sign a note, restart your network and publish an announcement. Jo can follow the announcements. Can he also read the note with the meeting place?

You'll play both people on one Linux account. The operator runs the network and its storage, the signing agent protects your keys, and the participant client asks each of them to do things. All three can run on one machine without Internet access once you've fetched the dependencies.

The three terminals below use local communication. To see [which programs run on which computers](docs/concepts/computers.md), compare this setup with [two machines on a private LAN](docs/applications/invitations.md#join-over-a-private-lan) and [three desktops on virtual links](tests/netlab/README.md#try-three-live-desktops).

Use invented details and a fresh private home. This reference implementation can change storage formats between builds. Keep anything you need elsewhere. If someone already operates your network, you can [join by invitation](docs/applications/invitations.md) after building.

This walkthrough uses the command-line client `tn`. You'll create [the same kinds of resources](docs/concepts/README.md) the desktop applications use. As `personal@home` you own the note and the feed that links to it. As `jo@home` you own the private follow.

The [Application Host](runtime/tn-app/) runs signed applications in restricted workers. Install the [starter set including Notes, Publisher and Reader](docs/applications/tn-app.md#take-a-seat) or [start with no applications](runtime/tn-app/linux/README.md#start-without-applications). For [posts with recordings](docs/applications/tn-app.md#publish-a-post-and-a-recording-together), the optional playback helpers need [additional libraries](tests/application-runtime/media/README.md).

## Build on Linux

Use Rust 1.89 or later with Cargo, a C compiler, a linker, the libsodium, zlib and libseccomp development libraries, Bash, GNU coreutils and Python 3.8 or later. On Debian or Ubuntu, install these alongside Rust.

```sh
sudo apt install build-essential libsodium-dev zlib1g-dev libseccomp-dev python3 coreutils
```

Run from the unpacked source or checkout root, where you see `Cargo.toml`. Fetch the locked dependencies once with Internet access. The second command caches the separate example client.

```sh
cargo fetch --locked
cargo fetch --locked --manifest-path tests/architecture/consumer/Cargo.toml
cargo build --workspace --locked --offline
```

The programs are in `target/debug/` by default. The examples use that location. Keep them together. For just this walkthrough you can replace the workspace build with `cargo build --locked --offline -p tn -p tn-node -p tn-agent`. For QR invitations, media examples or the full test suite, see [additional tools](CONTRIBUTING.md#prepare-the-workspace).

## Start a personal network

Open three Bash terminals at the source root. Run this in **each terminal**. Choose the same short, unused path on private storage in all three. Keep it stable across restarts. If `.tn-orchard` already exists, pick another name.

```sh
export PATH="$PWD/target/debug:$PATH"
export TN_HOME="$HOME/.tn-orchard"
```

**Terminal 1 · operator** — Initialize once, choose a test passphrase for the signing agent and start the node. Wait for `ready`.

```sh
tn init --network home
tn start
```

Keep the output of `tn init` handy. Look for two [IDs and key fingerprints](docs/applications/tn.md#read-ids-and-fingerprints) covering [three services](docs/concepts/services.md).

- The **network** runs the Identity Resolution Service (IRS), which recognizes signing keys and assigns collections, and the Network Circuit Service (NCS), which checks who may connect to each service. They share one network identity.
- The **storage provider** runs the Identity Data Service (IDS) under its own identity. It keeps signed records and checks who may read or change them.

**Terminal 2 · signing agent** — Run this command and unlock the vault with that passphrase.

```sh
tn-agent serve
```

**Terminal 3 · participant** — Run the remaining commands here, one at a time. Compare both IDs and fingerprints in `tn status` with the initialization output. Watch the other terminals for requests. Check who is asking and what they want before typing `yes` in the corresponding console. Pressing Enter declines. If the agent exits after 15 minutes of inactivity, run `tn-agent serve` again in terminal 2.

```sh
tn status
tn persona create personal
tn network enroll personal --network home
tn persona use personal --network home
tn whoami
```

Expect `personal@home`. In this example you accept the home operator as recovery signer for your credential. The agent asks before creating the persona and signing the registration. The operator decides whether to admit it.

### Save Friday's note

Create a collection and approve its placement at the local IDS. The last part of the address is a key derived from the word Friday. You can change the contents later without changing that key.

```sh
tn collection create notes --schema personal/note/1
tn collections
key=$(printf Friday | sha256sum | cut -d' ' -f1)
printf 'Meet at the orchard' > "$TN_HOME/friday.txt"
tn put "notes/$key" "$TN_HOME/friday.txt" --schema personal/note/1 --expected 0
tn get "notes/$key"
```

Approve the signature. `--expected 0` asks to create a new item. Expect revision 1 and “Meet at the orchard”. **The storage operator can read this note.** For confidential fields use a [private collection](docs/applications/private-collections.md).

### Check a restart

```sh
tn stop
tn agent lock
```

Restart `tn start` in terminal 1, then `tn-agent serve` in terminal 2. Keep terminal 3 open so it remembers `key`. If you reopen it, restore the environment above and repeat the `key=` line.

```sh
tn whoami
tn get "notes/$key"
tn describe item "notes/$key"
```

Look for the same persona, revision and text. The description includes the signed record and the provider's receipt. Leave both consoles running. **Stop here** if another guide asked you to start with the local note.

### Remember your storage service

Optional. Give this IDS the name `desk` in `personal@home`. A preview shows the destination, cost and required permissions. Running the definition query takes a separate `--execute`. Choosing a favorite leaves the notes where they are.

```sh
storage=$(tn -o json status | python3 -c 'import json,sys; print(json.load(sys.stdin)["storage"])')
tn service add desk "$storage" --profile ids/2
tn service default desk --profile ids/2
tn service preview notes --schema personal/note/1
tn context show
```

You can also [remember native programs and export preferences](docs/applications/tn.md#remember-services-and-programs).

## Publish a Friday invitation

A publication is a signed selection of links. Give yours one entry. The announcement names the screening and points to the note. Keep the meeting place out of the public text. Anyone who reads the announcement can see the link.

```sh
tn collection create tn-publications --schema tn/publication/1
address=$(tn publication home)
link=$(tn address "notes/$key")
journal="$TN_HOME/journal.json"
cat > "$journal" <<EOF
{"title":"Movie night","form":"feed","entries":[
  {"id":"friday","title":"Friday screening",
   "references":[{"name":"invitation","address":"$link"}]}]}
EOF
tn -o json publication edit home "$journal" --expected 0 > "$TN_HOME/edit.json"
cat "$TN_HOME/edit.json"
```

Check the title, entry ID, address and target. The `tn_field` Bash function reads a field from a saved reply. Keep this terminal open for the rest of the exercise. Use the preview's approval digest to sign exactly that edition. Then preview the location you'd disclose to readers.

```sh
tn_field() { python3 -c 'import json,sys; print(json.load(sys.stdin)[sys.argv[1]])' "$1"; }
approval=$(tn_field approve < "$TN_HOME/edit.json")
tn -o json publication edit home "$journal" --expected 0 --approve "$approval" > "$TN_HOME/signed.json"
exact=$(tn_field exact < "$TN_HOME/signed.json")
tn -o json publication disclose "$address" > "$TN_HOME/placement.json"
cat "$TN_HOME/placement.json"
```

Check the provider and endpoint. **Disclosure makes this location public for the assignment.** You cannot recall copies of the location. This local setup uses private pipes. It opens no Internet listener. If you accept, disclose the location and release just the signed edition.

```sh
disclosure=$(tn_field approve < "$TN_HOME/placement.json")
tn publication disclose "$address" --approve "$disclosure"
tn publication release "$exact" --expected 0
```

## Follow as Jo

Give Jo his own persona on the same network. The `tn_jo` function below uses his context for one request. The other commands still use `personal@home`.

```sh
tn persona create jo
tn -o json network enroll jo --network home > "$TN_HOME/jo.json"
reader=$(tn_field subject < "$TN_HOME/jo.json")
tn_jo() { tn --context jo@home -o json "$@"; }
tn_jo whoami
tn_jo private create reading --cache
tn_jo publication follow reading "$address" --offline > "$TN_HOME/follow.json"
follow=$(tn_field item < "$TN_HOME/follow.json")
tn_jo private sync reading
tn_jo publication refresh reading "$follow" --public
tn_jo publication refresh reading "$follow" --public
```

The first check should show `["friday"]` in `new_entries` and the next should show `[]`. Jo keeps the follow in his encrypted collection. Saving it offline contacts no publisher. Checking the public edition reveals his request to the provider. [Try editing an announcement](docs/applications/publications.md#announce-a-work) with the same ID to see how a reader distinguishes a correction from a new event.

## Share one note and withdraw access

First try the link as Jo. **Expect this request to fail.** He can read the announcement, but he has no permission to open the note.

```sh
tn_jo get "$link"
```

Enrollment already lets Jo contact the local services (NCS). As the author, let him look up the notes provider (IRS), then sign a read grant for this one item at that provider (IDS) for the next hour. Check his ID and the expiry.

```sh
tn whoami
tn access lookup notes "$reader" --allow
tn -o json access grant "notes/$key" "$reader" --through "$(( $(date +%s) + 3600 ))" > "$TN_HOME/grant.json"
grant=$(tn_field grant < "$TN_HOME/grant.json")
tn_jo get "$link"
```

Jo should now see “Meet at the orchard”. Withdraw the grant, check the receipt and try the same link again.

```sh
tn access withdraw "$grant"
tn access list
tn_jo get "$link"
```

Expect a refusal. Jo can keep a copy he already made. He can also still read the public invitation with `tn_jo publication public "$address"`. To share a recording and let Jo keep or play it, [try Files and Viewer](docs/applications/files.md) in a separate home with the media tools.

## Connect with other people

To see how enrollment, group membership and individual grants work together, [try the administrator’s exercise with two personas](docs/guides/administration.md#try-it-with-two-personas) in a fresh home.

Pick a path according to who operates the other end.

- **A second installation on this machine** can [join by invitation](docs/applications/invitations.md#publish-and-check) if it can reach the local pipes. Compare the fingerprint independently. Joining, enrolling a persona and granting access are separate decisions.
- **A reader on another Linux machine** needs a [private LAN invitation](docs/applications/invitations.md#join-over-a-private-lan) and an [operator link policy](docs/applications/tn-node.md#serve-one-reader-on-a-private-lan). Start that exercise in fresh homes with routed placement. The default node here uses local IPC.
- **Two independent networks** can [sponsor a visit](docs/applications/federation.md) while each controls its own enrollments and grants. Try [reading a family note and returning home](docs/applications/tn.md#read-a-family-note-and-return-home).

## Stop and plan for recovery

Return to terminal 3 after the last read. Finish any pending writes and withdrawals, then shut down both consoles.

```sh
tn stop
tn agent lock
```

Keep the home private. To return later, use the [same paths](#start-a-personal-network), start the operator and unlock the agent. Skip initialization and creation. Consult the [operator guide](docs/applications/tn-node.md#storage-and-restart) for storage, socket paths and restart problems.

A restart uses the same keys and files. To practise losing them, follow the [recovery drill](docs/applications/recovery-drill.md) with disposable data. [Choose the keys to back up](docs/applications/recovery.md), keep the random words apart from the authenticated card and save a separate encrypted data archive. Two providers running on one computer share the risk of losing that computer. Without a verified final revision, a replacement could miss a deletion and must wait before accepting edits.

For everyday use, see [personas and applications](docs/applications/tn.md), [moving a selected persona](docs/applications/tn.md#bring-a-selected-persona-to-another-installation), [password vaults](docs/applications/passwords.md) and the [documentation map](docs/README.md).
