# How services work together on a file inspection

Mira shares a 45 KiB file with a reader. She hires a runner to inspect it for two credits per started KiB. The runner finishes the job. Mira's account still has 120 credits tied up and the runner has received nothing.

The missing fact is whether the reader received the file the runner inspected. The terms require the reader's signed acknowledgment before the clearinghouse can award the fee. Even then, the custodian still has to post it.

## Run the example

After [building the workspace](../../GETTING_STARTED.md#build-on-linux), follow [Run a transfer](../../applications/trust-share/README.md#run-a-transfer) to inspect the balances before and after pickup. To exercise the same handoffs and the cases below, run this from the repository root.

```sh
cargo test --locked --test spec -- --name 'Publish today and collect|The Friday editor|Eligible work and matching pickup|Redelivery cannot post'
```

Expect four scenarios and 28 passing steps. The [file-sharing scenario](../../features/applications/file_sharing.feature) transfers real bytes. Two [accounting scenarios](../../features/services/accounts.feature) separate earning from posting. The [Friday editor scenario](../../features/services/production.feature) changes the price to a fixed fee and tests what happens when the editor and the current edition both change.

## Follow the order

### 1. Mira prepares the file and terms

The [publisher](../../applications/trust-share/src/sharing.rs) divides the file into encrypted blocks. Each block's address is a hash of its stored bytes. A private share contains the root address and decryption key. The archive can retain and serve the ciphertext while the runner and reader use the share to recover the plaintext.

The runner signs an [offer](../../crates/trust-orders/src/lib.rs) naming the order, collection, input root, collector, price, deadlines and providers. Mira signs a purchase grant for Jo. Jo signs an acceptance that references the exact offer. The publisher saves the draft in its outbox before contacting the providers to commit the order. After an interruption, the same ticket path lets it recover the same input, terms and order reference.

### 2. The archive and collection make different promises

The [archive](../services/archive.md) signs a retention receipt identifying the encrypted inventory and how long it will keep it. A buyer can order ciphertext by hash. The ticket supplies the key. The runner and the reader each verify the returned bytes. An audit can consume bandwidth without counting as reader pickup.

The [collection](../../services/collection) accepts Mira's signed first edition. Its current edition can change later. The order still identifies the original root. A reader following a subscription can learn about a new release while a worker finishes the job on the previous one.

### 3. The custodian reserves funds and the runner accepts work

For this file, the offer allows up to 60 KiB at two credits per KiB. The [payment service](../../services/payment/src/lib.rs) sets aside 120 credits and signs the reservation. Another order cannot spend those credits.

The [runner](../../services/file-inspection/src/lib.rs) records Mira's grant. When Jo submits the offer and acceptance, the runner checks his credential, scope, deadline, fee ceiling and remaining delegated budget. It records acceptance and the amount committed under the grant in one decision. The custodian owns the account balance. The runner owns the budget Jo can commit under this grant.

The runner retrieves and decrypts the file, then signs its length, digest and eligible KiB against the order and offer. The publisher checks the digest before issuing the private ticket. If the runner loses archive access halfway through publication, a job and reservation can already exist. Restoring access and retrying the saved draft lets the publisher finish without ordering a second job.

### 4. The reader checks the result

The [reader](../../applications/trust-share/src/reader.rs) verifies the ticket and queries the runner for the signed completion. The runner checks the collector's credential and pickup deadline. The reader reconstructs the file, checks its length and digest against the completion and signs a pickup acknowledgment.

The archive can attest that it dispatched blocks. Only the reader can report what arrived at its end of the connection. A copied ticket alone gives an observer no authority to claim the named reader's inspection fee. Anyone who obtains both the private share and a copy of the ciphertext can decrypt it.

### 5. The clearinghouse calculates the fee and the custodian posts it

The reader sends the order record, reservation, completion and acknowledgment to the [clearinghouse](../../services/clearing/src/lib.rs). It checks the signatures, accepted terms, historical purchasing authority and agreement between the two observations. If the acknowledgment describes different bytes, the clearinghouse refuses to issue a payment instruction.

| Decision just recorded | Credits still reserved | Runner credited | Evidence |
| --- | ---: | ---: | --- |
| Custodian reserves the maximum | 120 | 0 | Signed reservation |
| Runner completes the inspection | 120 | 0 | Signed completion |
| Clearinghouse recognizes 45 × 2 credits earned | 120 | 0 | Signed calculation and instruction |
| Custodian posts the fee and releases 30 credits | 0 | 90 | Signed posting receipt |

The [settlement handler](../../applications/trust-share/src/sharing.rs) submits the instruction to the custodian. The instruction identifies the order, reservation, payee, unit and amount. The custodian can act without seeing the file. It checks the selected clearer, funding limits, holds and prior disposition. Repeating the same instruction returns the original receipt. The reader keeps the evidence, calculation, instruction and posting together for [offline verification](../../features/services/accounts.feature).

## What survives a change of editor?

In the [Friday editor scenario](../../features/services/production.feature), the production reserves **nine credits** for inspecting cut 7. Jo loses the acceptance reply. He resubmits the same terms while his grant is effective and gets the same recorded job. A conflicting submission under the same reference fails.

Mira revokes Jo's purchasing authority. The runner orders the revocation after the first acceptance and refuses a new order. A reviewer can establish Jo's earlier authority from the runner's signed record. Jo's signature on the acceptance alone leaves the timing undetermined.

Mira publishes cut 8. The named reader can still collect the inspection of cut 7 using the saved order reference and her own credential. A first attempt to attach the result to cut 7 now fails. If Mira [already attached it](../../features/services/authorization.feature) while cut 7 was current, an authorized retry recovers that success. The reader acknowledges the original output, and delivering the payment instruction twice produces a single nine-credit posting. The [order tests](../../tests/acceptance/orders.rs) exercise those decisions through separate service calls.

## What survives a change of provider?

An [archive replacement](../../applications/trust-share/README.md#change-archive-hosts) can verify the encrypted inventory, choose a retention term and issue a new receipt. The reader keeps the same private ticket. The reader chooses whether to accept the new host’s delivery terms.

A replacement custodian cannot spend a reservation held by the original one. Even a different clearinghouse that produces a correctly formatted instruction cannot charge it. The funding terms select the parties for this particular obligation. Mira can choose different providers for her next order while keeping the signed records needed to review the first one.

These are two separate tests of [service compatibility](../protocols/service-profiles.md). Can the new provider perform the operation? Which existing agreements give it the authority and resources to do so?
