# 12. Recovering after loss

[Reference implementation](README.md) · [Protocol](../internals/recovery.md) · [Previous · Consistency](consistency.md) · [Next · Native clients](native-clients.md)

Mira loses every installation. A friend has a genuine backup. In that copy Jo can still read Friday’s directions. Did Mira withdraw his grant after the backup? The friend has no way to settle that question. Starting the old service from this copy could quietly restore access Mira chose to end.

Recovery has three distinct outcomes worth testing. Can Mira read the saved data? Can she sign again? Can she safely run the old network as its authority? Each needs different evidence.

## Prepare for an absent directory

The normal path to storage begins by asking the network where to go. After a total loss the directory itself may be in the backup. [ADR 0027](../../decisions/0027-recovery-service.md) gives Mira a way to approach each recovery provider directly.

| What survives | What it contributes |
| --- | --- |
| Recovery card | Authenticated provider routes and credentials, agreements, backup signer and signed minimum checkpoint |
| Recovery words | 24 words encoding one random byte each, plus two checksum words, used with the card to recover the kit |
| Provider copy | Encrypted bundle with signed manifest, inventory and the key packages Mira selected |
| Independent archive | Protected operator histories and local item data for the corresponding backup |

Keep card and words separately. A person holding both can use the included credentials. The [agent’s `select`](../../../runtime/tn-agent/src/recovery/snapshot.rs) distinguishes public inventory from keys approved for export. A signing credential in that inventory may have no private key in the backup. A private collection’s complete history may be useless without its decryption keys. Review the selection again after rotation.

The [operator archive](../../decisions/0038-operator-payload-recovery.md) includes the bytes of accepted streamed items. Otherwise Mira could recover a perfectly signed description of a recording and discover the last supplier had gone away.

## Ask for a copy

Follow [`retrieve` and `fetch`](../../../runtime/tn-agent/src/recovery/restore.rs) from an empty home. The kit derives a credential for this provider and agreement. The client creates a fresh recipient key for the reply.

```text
Recovery client                              Pinned provider
  GetStatus                        ────────► latest receipt
  BeginRecovery(version, recipient) ───────► short-lived challenge
  SubmitEvidence(challenge digest) ────────► approval for this attempt
  RetrieveSnapshot(attempt)        ────────► receipt and encrypted bytes
         ▲
         recipient proves possession on this last call
```

The [receipt](../../../crates/trust-protocol/src/recovery.rs) binds the agreement, provider version, predecessor, data digest, length and retention deadline. The client checks that the returned receipt matches the one it requested. A provider that joined late can have a smaller version number while holding the same backup generation as everyone else.

Inside the copy, [`Manifest`](../../../crates/trust-backup/src/lib.rs) lists the generation, ordered ancestor digests and each component’s name, length and digest. `Bundle::verify` checks those fields and locates the card’s minimum checkpoint in that history. `compatible` requires one verified history to be a prefix of the other. If two histories diverge, choosing the larger generation would hide a fork.

Even the longest compatible history leaves **freshness unknown**. An unavailable provider might hold a later generation. A staging operation records which copies responded and lets Mira inspect what survived before installing a writer. A full backup test requires every selected provider to return the same manifest.

## Decide who can write tomorrow

For a **planned retirement**, Mira stops the writers, reconciles pending edits and obtains a final cutoff signed by the network and IDS. [The node](../../../tools/tn-node/src/recovery.rs) leaves a permanent retirement marker at the old installation. Continuity requires both operator keys, matching archived histories, the original absolute home location and independent assurance that no other writer can run. A local marker cannot disable a wallet copied elsewhere.

After **unplanned loss**, another writer might survive. [Rebuild under a fresh authority](../../applications/recovery.md#unplanned-loss) and keep the earlier history isolated. Mira can present a recovered personal key to a surviving family network. That network still decides whether it recognizes her. Review grants, peer relationships and local application authority separately. [ADR 0028](../../decisions/0028-local-recovery.md) explains why restoring keys and resuming a network have different conditions.

## Try both outcomes

Use the [offline program build](../../../CONTRIBUTING.md#choose-checks) and disposable homes.

```sh
"$HOME/.local/bin/tn-ipc-test" spec features/applications/recovery.feature
```

Follow [the drill](../../../tests/fixtures/recovery.py). Planned recovery preserves a password removal and Friday’s original evidence. Unplanned recovery refuses activation and creates a new network. The damage case checks that a pending edit blocks retirement and a missing archive blocks activation. Keep the [real retirement procedure](../../applications/recovery.md#planned-retirement-and-continuity) for a deliberate move.
