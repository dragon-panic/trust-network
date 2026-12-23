# Durable commands and recovery after a lost reply

2026-12-22. Scope includes the IDS command paths and selected event-sourced services. [Default](../docs/decisions/0074-command-idempotency.md) · [IDS contributions](ids-collections.md) · [Master plan](permissions-master.md)

## Phase 1. Make durable commands safe to retry

Open the letter from the [phase 0 CLI read](profile-capabilities.md#phase-0-limit-one-cli-operation) in Notes. Authorize the save independently. Never reuse the read circuit for the edit. Saving twice on purpose should produce two decisions. Losing the answer to a single save should produce one. Use the same letter to test observation in phase 2, credentials in phases 3–5 and the runtime in phase 6.

### First exercise

- [x] Save an edit to revision 1 of a disposable note. Capture the signed proposal for revision 2 from the [pending write](../applications/tn-app/src/desktop/work.rs). Record the expected revision, item, provider and assignment. Use the existing item and revision as the operation identity.
- [x] Lose the reply **after IDS acceptance and before the client receives it**. Extend the [lost reply scenario](../features/services/identity_resources.feature) to the note. Restart the provider and retry the identical signed submission through the SDK under current authority. Expect the original reference, one new revision and one change notice. Changed content at revision 2 must conflict.
- [x] Keep the [desktop interruption case](../tests/application-runtime/notes.py) separate. The [current interruption](../applications/tn-app/src/desktop/work.rs) happens after the reply and before local confirmation. Restart and reconcile by inspection. Repeat with a later edit from `tn put`. Keep the later edit and the pending proposal without resubmitting over it.
- [x] Capture the service result and attempt counts independently of optional logging. Repeat with submission refused and with an unresolved outcome. Use this record to check the [activity viewer](permissions.md#phase-2-observe-a-save) in phase 2.

### Apply the rule to permission and payment commands

- [x] For every new durable command specify the stable identity and scope, authenticated inputs, preconditions, outcome, retry interval and retirement rule in its [service profile](../docs/protocols/service-profiles.md). Persist the instruction before sending if retries must survive restart. Keep transport attempts separate.
- [x] Under the [aggregate decision](../crates/trust-store/src/lib.rs), check current authority, recognize retries before testing a new effect, and commit the outcome and any domain changes together in deterministic order. Remember successful no-ops. Rebuild from the journal and verify that replay cannot repeat downstream effects. The shared collection index comes in [phase 7](ids-collections.md#phase-7-order-and-append-contributions).
- [x] Add regression cases for NCS permits, IRS lookup permissions, Collection read access, payment issuance and dispute holds. Fix the callers and providers together. Race identical retries across a restart, interleave a later instruction and test changed inputs under the same identity. Compare receipts, events, balances and external actions.
- [x] Use [order posting](../services/payment/src/lib.rs), [relay admission](../services/relay/src/lib.rs) and the note exercise as controls. Run the existing [account](../features/services/accounts.feature) and [IDS](../features/services/identity_resources.feature) scenarios as well as the new regression cases.

The [desktop checks](../tests/application-runtime/notes.py) reload the encrypted journal and count submissions separately from agent record signatures. The unresolved control exits before dispatch. The quota refusal reaches the provider. Neither creates a revision. The [SDK test](../tests/acceptance/tn/notes/retry.rs) discards the encrypted reply, checks the accepted record after restart and independently compares each outbound submission with the saved instruction. It also tests refusal of an unauthorized replay.

The [operation contracts](../docs/protocols/service-profiles.md#recover-a-durable-command) describe each command. See [concurrent permission changes](../tests/integration/authorization/permits.rs), [read policy and publication](../features/services/authorization.feature), [issuance](../services/payment/src/lib.rs), [posting and dispute recovery](../features/services/accounts.feature) and [relay admission](../features/network/transit.feature). These providers retain full journals. A fresh home is a new ledger.

**Exit check.** The note produces one effect under both failures. Retrying an earlier allow cannot restore withdrawn authority. A retried issuance credits once, a deliberate second issuance succeeds and a delayed hold cannot reopen a resolved dispute. Move on to [phase 2](permissions.md#phase-2-observe-a-save) while the remaining services adopt the rule.

### Starting checks

These [existing checks](../tests/sandbox/README.md) establish the baseline. Add the new failure cases alongside them. Rebuild with `python3 -B tests/sandbox/build_spec.py --apps` after changing Rust or reviewed inputs.

~~~sh
/home/dragon/.local/bin/tn-ipc-test spec features/services/identity_resources.feature features/services/accounts.feature
/home/dragon/.local/bin/tn-ipc-test apps roundtrip notes
~~~

## Confirmed gaps

These are the original failures on fresh disposable provider streams. The regression cases now exercise each row, including [Archive capacity](../features/services/archive.feature) and [Discovery listings](../features/network/cooperation.feature).

| Command | Original result | Regression check |
| --- | --- | --- |
| [NCS permit](../services/circuit/src/lib.rs) and [IRS permit_lookup](../services/directory/src/lib.rs) | Allow, deny, then repeat the original allow. Both returned a new allow at revision 3. | Retry the first operation after denial. Access stays denied at revision 2. A deliberate new allow can succeed. |
| [Collection set_read_access](../services/collection/src/lib.rs) | Granted, admitted, repeated granted produced three changes. The same setter can overwrite a newer restriction. | Exercise both directions, including an initially successful no-op. Preserve the later choice. |
| [Payment issue](../services/payment/src/lib.rs) | Reopening the demonstration ledger and repeating a 50-credit issuance raised the balance to 100. The [node opening path](../tools/tn-node/src/trade.rs) now uses an account-specific instruction. | Give issuance an instruction ID. Retry one ID twice and issue a second intentional credit of the same size. Expect two credits total. |
| [Payment hold](../services/payment/src/lib.rs) | An immediate retry returned the same dispute. After a ruling allowing posting, retrying before posting created another dispute. | Bind a hold request to a stable ID independently of the active hold. Exercise recall after resolution. |
| [Collection attach](../services/collection/src/lib.rs) | Two submissions of one signed completion appended two identical inspection events. The projection ignores attachments. | Remember the edition and completion reference during replay. Reopening the service and retrying must yield one attachment. |
| [Archive provision](../services/archive/src/lib.rs) | Two identical limits appended two capacity events. The effective limit stayed the same. | Prevent duplicate journal entries and protect a later limit against an old retry. |
| [Discovery publish](../services/discovery/src/lib.rs) | Publishing old, new, old restored the earlier descriptor. | Bind publication to an operation and expected version. Keep the current listing on delayed retries. |

## IDS review

- [x] [Submit](../services/identity/src/collections.rs) verifies the current owner signature separately from the caller's permission. The item and revision identify the write. An identical signed record returns its exact reference even with later revisions. Conflicting bytes fail. Recovery still depends on current authority, placement and availability of history.
- [x] Identical [definitions](../services/identity/src/collections.rs), [live grants and withdrawals](../services/identity/src/collections/access.rs) and [final freezes](../services/identity/src/collections/transfer.rs) have duplicate checks. A fresh ordinary backup checkpoint describes the snapshot at the time of the call.
- [x] [Release and suspension](../services/identity/src/collections/public.rs) recover the original signed decision, route and expiry for the same item and expected sequence at the current disclosed placement. An authorized retry under a rotated owner credential can recover evidence. A fresh public query sees the latest decision with its own challenge. See the [public placement scenario](../features/network/public_placement.feature).
- [x] [Staged frames](../services/identity/src/collections/data.rs) are deliberately replaceable until assembly. A bad frame cannot strand a signed revision. Submit verifies the full digest and length. The [personal operator exercise](../features/services/item_data.feature) interrupts after Archive retention and before local receipt installation. Reopening with the saved deposit, supplier and layout recovers the signed receipt without a second retention. This path accepts zero-price terms. It establishes no result for paid placement or a new supplier.
- [x] [Import](../services/identity/src/collections/transfer.rs) recovers the original handoff from the checkpoint and verified package before and immediately after a provider switch. A fresh authorized lookup must resolve the original assignment or the verified immediate successor. [Tests](../tests/integration/identity_resources/import.rs) cover competing packages and recovery without reinstallation. Closing a temporary lookup is durable.

## Continue the audit alongside later phases

- [x] Apply the same regression cases to attachment, edition publication, provisioning and discovery publication.
- [x] The [directory tests](../services/directory/src/retries.rs) recover original enrollment, registration, first assignment and signed handoff. Peer import and withdrawal retain their source revisions through suspension and later decisions. Node startup publishes only the initial registration automatically.
- [x] In phases 3–6 the [delegated writer](../tests/acceptance/resource_access/trial.rs) recovered the Friday edit after restart and lost replay access on withdrawal. In the [routed trial](../tests/acceptance/resource_access/trial/routed.rs) the read-only circuit refused a retry that the Friday editor recovered. The [checked-edit fixture](../tests/acceptance/tn/notes/edits.rs) stopped Jo's retry at the host. [Desktop recovery](../tests/application-runtime/notes.py) inspected the pending item without another record signature or submission.
- [x] In phases 7–9 the [batch tests](../services/identity/src/collections/contributions/tests.rs) recovered the original receipt at the retry deadline. One second later, identical and changed submissions both returned unresolved and left the writer cutoff at 2. The [handoff tests](../services/identity/src/collections/contributions/transfer/tests.rs) retained the closed stream's cutoff after removing expired receipts. In the [station exercise](../tests/acceptance/contributions/move_log.rs), the expired reading stayed unresolved after the move. Only a newly granted stream could add a reading.
- [x] In phase 10 [Publisher](../tests/application-runtime/reader_services.py) exited after the IDS replied and before local confirmation. The streamed release and suspension reconciled at sequences 1 and 3 without changing Archive inventory. For the inline edition, the CLI repeated the interrupted suspension and release at new sequences 6 and 7. Both restarted profiles reported their original decisions at 4 and 5 as unconfirmed. Lee independently saw 6 and 7. A matching current state alone cannot confirm the earlier decision.

On 2026-12-22 all nine IDS contribution tests and the [desktop reconciliation test](../applications/tn-app/src/desktop/publications/decisions.rs) passed. IPC `spec` passed all eight [contribution](../features/services/contributions.feature) and two [public placement](../features/network/public_placement.feature) scenarios on `e26411085fc7f605`. IPC `apps publications` passed on `bbb8c2c1f3a3ee18`.

**Cases checked after code review.** The following tests cover reply loss and restart.

- [x] [`tn network invite home --once`](../applications/tn/src/invitation.rs) saves the offer before dispatch. The [restart scenario](../tests/acceptance/devices.rs) disconnected the CLI before approval, found one signed decision with the original expiry and refused changed terms or recovery after withdrawal. All 7 [device scenarios](../features/network/devices.feature) passed under the IPC launcher.
- [x] [`tn vault rotate personal`](../applications/tn/src/private/passwords.rs) keeps the expected version across agent restart and unlock. The [rotation scenario](../tests/acceptance/passwords.rs) recovered version 2 after fresh confirmation with an unchanged keyring. A delayed retry returned 2 and left 3 in use. All 5 [password scenarios](../features/applications/passwords.feature) passed under the IPC launcher.
- [x] [Archive zero-price reads](../docs/services/archive.md#retry-a-zero-price-read) counted 16 dispatched bytes for one eight-byte read after reply loss. The [restart test](../tests/integration/archive_range/retries.rs) saves the operation and exact quote for direct delivery, advertised stock and manifest purchases. Concurrent retries recover the original dispatch, a fresh instruction gets a distinct dispatch and expiry stops recovery. The [pool check](../tests/acceptance/block_market/merkle.rs) retries an uncached manifest across supplier restart.
- [x] [Scoped IRS reliance](../services/directory/src/retries.rs) and [community seats](../services/keydesk/src/community.rs) replay the original signed decision after restart and removal. A status query still reports the removal. The CLI refuses to replace its latest decision with an older receipt.
