# 0047. Mirror signed public records through the Directory

Accepted on 2026-12-17.

Ten thousand readers can share one recording yet still make ten thousand calls to the grower's Identity Data Service (IDS) to check for a new edition. Resolving the publisher's credential afresh on every cache hit moves that load to the Identity Resolution Service (IRS). Readers need to know which questions a mirror can answer and how long they can rely on the answer.

## Decisions

- Keep the [network credential pinned at attachment](0024-invitations.md). Verify public network statements against that pin independently of the mirror. A credential served by the network's own IDS cannot establish or replace the pin. Keep endpoint approval separate. On a key mismatch, retain the pin, show both fingerprints and stop affected operations pending independent confirmation.
- Use the [record Directory](0033-record-directory.md) to mirror explicitly public, signed references and recognition evidence. Let [Archive](0043-merkle-editions.md) distribute immutable objects by hash. Keep the public reference stable across supplier and IDS changes. A mirror may relay signed bytes. Only the responsible authority can issue a new decision or extend its validity.
- Separate three questions. A historical read verifies a particular signed edition against the original acceptance evidence. A cached lookup returns the newest verified observation available within the reader's and issuer's freshness limits. A fresh lookup requires the authority's answer bound to this request. Preserve fresh checks for new circuit introductions, writes, grants that require current recognition and placement changes under [ADR 0005](0005-collection-resolution.md) and [ADR 0035](0035-irs-service-registration.md).
- Make public mirroring an explicit distribution choice. Keep private placements, [recipient-specific recognition](0026-scoped-federation.md), restricted shares and grants off the public path. Preserve the assigned IDS check for ordinary [item requests](0032-ids-stream-references.md). Give a request for a public copy its own meaning in the SDK so it cannot silently satisfy a request for current authority.
- Keep authority over key recognition, conflicts, recovery and assignments with the IRS even if the network stores its decisions as resources in its own IDS. Its bootstrap and admission path must work with every mirror down and without calling itself for permission.

## Consequences

The publisher can pay for an authoritative copy and seed a small number of mirrors. The operator of a mirror can share upstream checks across its readers. A lookup still discloses interest to the parties consulted. Public copies and keys can outlive a withdrawal.

An old signature can remain valid through a rotation. A publisher-supplied date cannot prove that a signature preceded compromise. Historical verification relies on the IDS's signed acceptance of the exact record under the recorded IRS decision and on the network's trust in those authorities. It establishes no universal timestamp. Cached answers can miss later changes, including withdrawals. Where that risk is unacceptable the reader must obtain a fresh answer or report it unavailable.

The [admission window](0048-public-query-admission.md) limits reuse of established circuits. The [reader trials](../experiments/publications.md) exercise this boundary. [ADR 0049](0049-irs-resource-store.md) records the storage comparison.
