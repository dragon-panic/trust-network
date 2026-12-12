# Kerux experiments before planning the service

The decision was whether the existing file-sharing lab could support a paid screening, survive a catalog exit, and explain a viewer's bill. The season and its participants are fictional at Dragon's request. The protocol runs use real signatures, provider-local journals, pipes and encrypted bytes. The example offers use the prices in the Kerux economics paper. [Kerux economics](../../../kerux/docs/economics.md) · [Executable scenarios](../../features/services/screening.feature)

| Experiment | Acceptance criterion | Result |
| --- | --- | --- |
| Interrupted screening | Reconcile exact batch positions in either order. Resume at another host, withstand replay, and enforce one allowance across simultaneous reports. | Recovered 6,000 logical units across two encodings. The two hosts accrued fees on 4,096 and 8,192 stored bytes. The author earned the agreed 900 cents once. |
| Discovery and exit | Dead lists earn zero. A successful introduction earns one referral. A conflicting introduction holds only the contested amount. A fresh player can redeem its membership after studio exit. | The successful catalog accrued 90 cents. Under conflicting evidence the projection held 90 cents and left the author 810 cents. A new reader process recovered the cut from a public listing and existing membership. |
| Two prices | Reprice identical delivery, distinguish paid membership, buffer and local replay, and vary evidence of an inducement. | The sample household owed $20.99 on subscription or $17.32 metered, each including an explicit $5 supporter payment. |
| Conditional season and fallback | Close a fictional funded season and a near miss. Compare on-time completions in randomly assigned pairs of titles and include the cost of operator time. | 254 valid commitments funded the season. At 249 all pledges lapsed. In the seeded availability run, the estimated incremental cost was $0.87 per additional on-time screening. |

## What earns a payment

The clearing stream opens on an issuer-signed authorization for one viewer, release, payee, provider list, catalog list, byte allowance and tariff. The viewer signs a batch commitment to a salted list. The host can verify the private list before dispatch. The host and reader independently sign the positions they sent or verified. The projection joins the two by full request reference and position. It credits the provider for matched stored bytes, unions half-open coverage ranges for the creator and computes the referral against the resulting royalty. The archive keeps its existing dispatch debit. A host can spend bandwidth on a block that earns zero automatic delivery credit. [Clearing implementation](../../services/metering/src/lib.rs) · [Kerux exchange](../../../kerux/docs/exchange.md#two-party-delivery-receipts-and-disputes)

In the interrupted run the first host wrote both 4,096-byte blocks to a pipe and the reader closed after decrypting the first. The first reports named different positions of equal length, earning zero. When the host also filed position zero, the statement credited 4,096 stored bytes and 4,051 logical units. The reader recovered the suffix from a second encoding and read the overlap. At $0.01 per decimal GB the two hosts accrued 40,960 and 81,920 picodollars. Deferring rounding preserves both claims. A concurrent-report test leaves one winner for the last 4,096 bytes. A later incompatible signed length raises a dispute and preserves previously credited bytes. The clearing figures are accrued obligations. The experiment does not post them to cash accounts.

Three signed dead shortlists earned zero. A signed batch naming the second catalog's answer and a matched delivery established a claim to the referral. While the viewer’s filed acknowledgment still lacked a matching catalog report, the node accrued its whole fee and the author accrued $8.10 of the $9. When the answer and acknowledgment arrived, the second catalog qualified for $0.90. A second substantiated claim to the first introduction held that $0.90 for judgment. These are revisable accruals before final payment. A filing deadline, ruling and final posting would be separate decisions. The tracker and reader file their own reports against the signed lookup. Either can arrive first and duplicate filings preserve the result. [Kerux referral rules](../../../kerux/docs/exchange.md#author-referrals)

### Cost of signed evidence

Each benchmark batch has a viewer-signed order and two signed reports. Five runs per size use fresh release-build journals. The timer covers signing, serialization, verification, journal replay and three durable appends. The byte counts cover compact signed JSON and the corresponding journal event files. The model excludes media transport, the private address attachment, filesystem allocation, replication and the initial authorization. [Raw measurements](../../experiments/network/screening-cost.csv) · [Benchmark](../../tools/trust-bench/src/screening_cost.rs)

| Stored block | Positions | Payload | Median signed evidence | Median journal bytes | Median time |
| --- | ---: | ---: | ---: | ---: | ---: |
| 4 KiB | 1 | 4 KiB | 2,304 B | 2,344 B | 327 µs |
| 4 KiB | 64 | 256 KiB | 8,130 B | 8,170 B | 389 µs |
| 256 KiB | 1 | 256 KiB | 2,299 B | 2,339 B | 330 µs |
| 256 KiB | 64 | 16 MiB | 8,377 B | 8,417 B | 387 µs |

At the paper's equal $0.01/GB delivery and $0.01/GB-month retention prices, keeping one copy of one small-block journal for one month costs about **57%** of its delivery fee in modeled storage alone. At 64 small blocks per batch the ratio falls to **3.1%**. At 64 large blocks it is **0.05%**. I would support incremental receipts inside a batch and choose its size by payload and acceptable loss exposure. Requiring a newly signed request for each 4 KiB block would price the bookkeeping into quiet screenings before paying anyone to run the service.

## What the departing studio needs to leave behind

The original file-sharing ticket includes the secret. The new membership path gives the catalog a publisher-signed root and the viewer a publisher-signed Grant limited to one member GUID, key service, release and expiry. The key service checks the presented Grant against the authenticated caller and returns the share over its encrypted circuit. The archive still checks its own delivery allowance. A publisher that wants members to survive its departure has to deposit the share with a surviving issuer as well as arrange retention. The fresh-client test removes the first catalog and the publisher's private signing wallet before retrieval. A second catalog holds the same public signed bytes, and an observer cannot use the copied membership. In this experiment the catalogs distribute listing files and the surviving collection service hosts the key desk. [Key issuance](../../services/keydesk/src/lib.rs) · [Proposed studio exit](../../../kerux/docs/media-service-functions.md)

## What the viewer can see on the bill

For the fictional 32-hour month, jazz accounts for 16 delivered hours including one hour of abandoned buffer. History accounts for eight. An access membership already covers eight more hours of creator compensation. A local replay adds zero delivery. The 72 decimal GB cost $0.72. With the $2 service allowance, the $15.99 subscription leaves $13.27 for ordinary eligible creators. The metered offer pays $0.40 for each of the 24 eligible hours, or $9.60. Both statements then add an explicit $5 of support. Allocations use integer microdollars and distribute rounding remainders deterministically. [Household projection](../../applications/kerux/src/household.rs)

In a second month the jazz and history payees each receive half of the $13.27 pool. A willing jazz audience and a rebated audience can produce identical quantities. An automatic rule freezing every 50% beneficiary would hold $6.635 of legitimate jazz earnings in the fan example. With a documented induced allocation, the sample offer excludes that weight and distributes the pool to the remaining eligible work. The $0.72 delivery charge remains. Steering half a pool captures $6.635 per recruited viewer, leaving $3.635 after a $3 rebate before operating costs. The recruitment payment alone breaks even at 22.61% of this pool. The pricing code accepts the eligibility finding as input. A delivery counter has no evidence for producing it. I would start the pilot with metered screenings and explicit support, then give subscribers a statement and review process before enabling automatic creator pools. [Eligibility rules](../../../kerux/docs/exchange.md#subscription-rebates-and-collusion)

## The fictional Lake Street Film Society

The society programs three films. It quotes $1,800 in rights, $900 for the curator and $300 in fixed support costs. A $15 monthly pledge leaves $12 after $3 per-member expense. The deadline is day 15. A duplicate pledge adds no member, a timely withdrawal releases the pledge and a late pledge misses the closing. At 254 confirmed members the society collects $3,810 and has $48 after costs. At 249, it collects zero and all 249 pledges lapse. These are two executions of the conditional offer. [Season simulation](../../experiments/network/season.py)

For availability the same simulation assigns one of each pair of comparable titles to paid fallback and keeps volunteers available for all titles. Its 100 titles each receive ten attempts. Assumed volunteer success is 70% or 90% by pair. Paid fallback has a 95% reachability probability and, when reachable, a 95% chance to finish before the deadline. In the seeded run, 400 of 500 control attempts and 486 of 500 treatment attempts finished on time. The treatment incurred $2.00 retention, $2.18 paid delivery and 176 minutes of operator time at $24/hour. That is $74.58 for an estimated 86 additional on-time screenings. Within treatment, volunteers alone completed 384 and fallback rescued 102. The difference between 86 and 102 is the imbalance in volunteer outcomes under random assignment.

Across seeds 0 through 99, the same assumptions produced 66–126 estimated additional on-time screenings and a median cost of $0.76 per additional screening (range $0.55–$1.10). This varies assignment and attempts while holding the underlying availability and wage assumptions fixed.

The operator's $70.40 is the largest modeled cost. I would instrument escalations and operator minutes from the first pilot, alongside bytes and deadlines. The conditional offer's $48 surplus would fall short of this $74.58 **if** the society added fallback as a separate expense to that same season. Quotes, real demand, renewal and willingness to pay for faster restoration remain field questions.

## Reproduce

```sh
cargo test --locked --offline --test spec -- --input features/services/screening.feature
cargo run --release --locked --offline --example screening_cost
python3 experiments/network/season.py --seed 2718
```

Run the following after the README's ordinary file publication, using the same wallet folder and ticket. A fresh client needs the signed listing, its membership, its own wallet and the public attachment. The publishing-side ticket stays with Mira.

```sh
"$bin" member-pass "$work/village" "$work/ticket.json" "$work/release" "$work/member-pass"
"$bin" member-read "$work/village/attachment.json" "$work/village/wallets/reader.json" \
  "$work/release" "$work/member-pass" "$work/member-copy" -- "$bin" serve "$work/village"
cmp "$work/cut.bin" "$work/member-copy"
```

The local wire profile uses the lab's JSON signatures and encryption. The interruption fixture pads real encrypted blocks to the Kerux example sizes. Its second encoding stands in for an alternate rendition of the same logical interval. The clearinghouse trusts the authorized reader's coverage attestation and never sees the secret index. Formal Kerux Wire v1 interoperability, a player rendering video and independent verification of coverage remain separate work.
