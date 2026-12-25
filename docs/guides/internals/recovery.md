# 12. Recovering after loss

[How the Trust Protocol works](README.md) · [Previous · Consistency](consistency.md) · [Next · Clients](clients.md)

Mira loses every device. A friend has a genuine backup in which Jo can still read Friday’s directions. Did Mira withdraw the grant after the backup? Her friend can return the exact bytes she deposited and still be unable to answer.

Three decisions matter. A recovery provider decides whether to release a copy. Mira checks what survived and how recent it is. Each network decides which keys it recognizes now.

## Prepare for an absent directory

The missing directory might itself be in the backup. A **recovery agreement** gives Mira a way to reach a provider directly. She verifies the provider’s signed endpoint in advance and saves the network and service credentials she expects. This endpoint accepts only the [recovery profile](../../protocols/recovery.md), `recovery/1`.

| Operation | Who asks? | What the provider does |
| --- | --- | --- |
| `DescribeRecovery` | A prospective customer | Offers terms including retention, size limits, attempt lifetime and required evidence. |
| `EnrollRecovery` | The customer, who becomes the agreement administrator | Accepts an agreement ID, terms, one writer and one or more recovery authorities. Each role has a separate credential. |
| `StoreSnapshot` | The writer | Checks the next upload version, previous ciphertext digest, length, digest and encrypted bytes. Signs a receipt naming the agreement, version, predecessor, digest, length and retention deadline. |

The [participant backup format](../../protocols/backup.md#words-and-card) keeps two things apart. The recovery card records the backup signer, a signed minimum checkpoint, provider routes, agreements and terms. The recovery words let Mira authenticate the card and recover the keys for this kit. Check the card before using an address. The words and decryption keys stay with Mira.

## Ask for a copy

Mira opens a circuit to a provider on the card. She can do this without contacting her lost network. For each new operation the caller signs a request containing a fresh request ID, the provider credential, agreement ID and action. The provider signs a reply containing the request digest, agreement ID and outcome.

| Request | Caller and inputs | Reply |
| --- | --- | --- |
| `GetStatus` | A recovery authority for this agreement | Latest receipt if present, availability and the caller’s pending attempts |
| `BeginRecovery` | That authority names an available version and a fresh recipient credential. | Signed challenge naming the agreement, attempt, authority, method, version, recipient and deadline |
| `SubmitEvidence` | The same authority checks the challenge and signs a request with its digest. | Approval or a pending decision if the terms require further review |
| `RetrieveSnapshot` | The approved recipient proves control of the fresh key and names the attempt. | Receipt and encrypted bytes for the selected version |

An exact retry of a signed command recovers its original decision. If an operator must approve a pending attempt, submit the evidence under a **fresh request ID** after the review. Each retrieval is a query. The provider checks that the attempt is still authorized and within its deadline, even on an existing circuit.

The administrator can use `RevokeRecovery` to stop attempts through one authority or `TerminateAgreement` to close the entire agreement. Neither action can erase a copy already delivered.

## Compare copies

Mira verifies the provider signature, requested version, length and digest before relying on the returned bytes. Inside the encrypted copy she finds a signed **manifest**, an inventory describing the backup.

| Field | What Mira checks |
| --- | --- |
| Generation | Which backup did the signer create? |
| Ancestors | Are the signed manifest digests for all earlier generations present in order? |
| Components | Does each named part have the promised byte length and digest? |

Mira appends the current manifest’s digest to the ancestor list. If the card names generation 3 as the minimum, the third digest must match the card. A good signature on generation 2 cannot satisfy that check.

Upload versions belong to individual agreements. Provider A might hold its fifth upload and provider B its first, both containing Mira’s fifth backup. Compare the [signed manifest histories](../../protocols/backup.md#copies). If one extends the other, Mira can identify the later copy. If they diverge, choosing the larger number would hide a conflict. An unavailable provider could still have a newer copy.

## Decide who can write tomorrow

Recovering a list of credentials does not recover the corresponding private keys. Check which keys Mira included. An encrypted collection can verify perfectly and remain unreadable without its content keys. A surviving network’s IRS still decides whether it recognizes a recovered signing key.

Resuming the old network’s authority takes more evidence. A planned retirement can establish a final cutoff signed by the network and its IDS. Verify both signatures, the corresponding histories, the original credentials and the retirement of the old writers before resuming that authority. A signed cutoff cannot disable a second copy of a key.

After an unplanned loss, keep the recovered history separate while authority is uncertain. A new network can enroll participants and issue fresh permissions. Jo’s grant in the old backup supplies no authority there.
