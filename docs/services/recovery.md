# Operate a recovery provider

Give a friend a separate private home on a Linux host. Run one of the following commands from the workspace after the [Linux build](../../GETTING_STARTED.md#build-on-linux). Each starts an independent network with a single [recovery endpoint](../protocols/recovery.md). Each writes its public attachment as one line, then stays in the foreground.

```sh
umask 077
target/debug/tn-recovery "$HOME/friend" serve > friend.route
python3 interop/recovery.py "$HOME/cooperative" serve > cooperative.route
```

Use separate terminals and different directories to run both. Give only the route file to the participant and compare its digest independently. Keep the network and service credentials private. Restrict access to the IPC directory. Anyone able to reach the endpoint can propose agreements. The quota applies per agreement. The implementation has no billing or global customer admission policy. Use a trusted, bounded group and monitor disk space. The file names a local pipe usable on its host. A second local installation does not protect against physical loss of that machine.

Compare the fingerprint displayed at enrollment to the SHA-256 digest of the compact signed route, excluding the terminating newline. For a route produced by either command, run this in the provider's directory and read the result to the participant through an independent channel.

```sh
python3 -c 'import hashlib,sys; print(hashlib.sha256(open(sys.argv[1],"rb").read().rstrip(b"\n")).hexdigest())' friend.route
```

Both hosts offer possession with a five-minute challenge, zero fee, 365 days of retention per accepted version, 240 KiB per copy and 64 MiB per agreement. Set `--capacity BYTES` and `--seconds SECONDS` before enrollment. Agreed terms remain pinned. Old versions consume capacity even after expiry. Plan an exit before filling it. The Rust operator can also start with `--review`. Check the requesting friend's identity and attempt through an independent channel. Use `tn-recovery HOME approve AGREEMENT ATTEMPT` and have the friend resubmit evidence before expiry. Withhold approval if uncertain. Unattended clients decline that method.

Stop with Ctrl-C and restart in the same private directory. Keep the endpoint and keys stable. The Rust service syncs a complete object before committing its receipt, replays per-agreement events without a projection and removes orphaned objects on startup. SQLite commits the blob and outcome in one transaction. Preserve the whole operator home in a consistent offline backup. Restoring only receipt history cannot recreate missing data. A bad or missing latest object reports unavailable. A participant should try another verified provider.

A recovery authority can read only after proof and approval. A writer can store and inspect. Neither can close the contract. The administrator must deliver revocation or termination to each provider and check the signed reply. Closing leaves the stated retention obligations. Document any extra deletion agreement separately. The service can observe activity and copy ciphertext. It has no role in choosing a replacement signing credential or deciding which home network can resume.

Run `~/.local/bin/tn-ipc-test spec features/services/recovery.feature` with the [offline launcher](../../tests/sandbox/README.md) for seven scenarios against the [Rust](../../services/recovery/) and [SQLite](../../interop/recovery.py) implementations.
