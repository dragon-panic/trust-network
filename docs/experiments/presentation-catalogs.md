# Two ways to translate the same six messages

23 December 2026 · [Independent renderers and localized applications](../../plans/presentation-and-localization.md) · [Host authority](../decisions/0084-presentation-bindings.md)

A translator dropped the destination from “Post publicly to {feed}?” and left “Post now”. The [small typed table](../../experiments/local-applications/localization/table.mjs) rejected the catalog when it loaded. The [Fluent adapter](../../experiments/local-applications/localization/fluent.mjs) returned “Post now” without an error. When the translator kept the destination but wrote “Save privately to {feed}”, **both accepted it**. Checking the arguments can catch missing facts. Only the authority asking for approval should supply the review.

For the English and Spanish trial, I recommend the typed table with whole sentences and named arguments. Its loader can check every required slot in every form before a participant encounters it. It has no recursive references or translator-selected formatting functions. Keep syntax out of the guest interface so richer catalogs can be tried independently. Fluent gives translators more control over grammar. Revisit that tradeoff for languages needing additional plural categories, agreement or inflection. The table prototype handles only the two forms exercised here.

## What matched

The [shared input and checks](../../experiments/local-applications/localization/trial.mjs) produced 18 identical UTF-8 results, including the directional isolation around inserted values. The [recorded results](../../experiments/local-applications/localization/results.json) preserve all strings and input digests.

- Reader counted 0, 1, 2 and 12,345 unread posts. Spanish used “publicación” for one and “publicaciones” for the other counts.
- The Spanish sentence put the feed before the author. The literal test value `Orchard {author} 🌹` survived in the sentence, the copy hint and a three-sentence public review. This tests interpolation with an arbitrary string. The service's feed naming rules are a separate constraint.
- A price kept its provider and currency. English placed Harbor before USD 12,345.50. Spanish displayed 12.345,50 USD before Harbor. Both used the same exact half-dollar fraction. Arbitrary decimal precision remains untested.
- Both localized 23 December 2026 at 03:05 UTC with the same time zone. The accessible hint is text only. The trial did not exercise speech, signatures, the desktop or any service.

Both loaders rejected a duplicate message and an incomplete required entry. An unknown argument and a self-reference failed during Fluent lookup and during table loading. The Fluent adapter throws on lookup errors. It checks inventory coverage because a malformed entry can disappear during parsing. A shared check rejected a string in place of a count and output over 4,096 bytes. This check runs after expansion. A pack loader still needs to bound work before expansion.

## Offline cost

The [runner](../../experiments/local-applications/localization/run.sh) alternated execution order in 11 pairs of fresh Node processes on Linux, AMD Ryzen AI 7 350, Node 20.20.0 and ICU 77.1. Times and memory are medians. The results file gives minimum, median and maximum in that order.

| Measurement | Fluent 0.19.1 | Typed table |
| --- | ---: | ---: |
| English + Spanish source | 479 + 529 bytes | 409 + 459 bytes |
| Adapter source | 892 bytes | 1,763 bytes |
| Additional installed npm packages | 1, 139,443 bytes | 0 |
| Cold load and first 18 resolutions | 17.54 ms | 11.23 ms |
| Warm resolution including argument and size checks | 1.36 µs | 0.67 µs |
| Heap growth after collection | 496,568 bytes | 106,864 bytes |
| Resident memory growth | 16.98 MiB | 8.13 MiB |

Cold timing starts just before importing the adapter and includes both catalog reads and first formatting. The process and shared harness are already running. File caches stay warm. Memory compares the process before import and after first use, with garbage collection at both points. It includes the formatter and any ICU pages touched. Each warm measurement timed 36,000 lookups after 4,500 warmups. The installed package count sums file lengths including declarations and documentation. The [lockfile](../../experiments/local-applications/localization/package-lock.json) pins the sole additional dependency. Both implementations use Node's existing ICU data. Measure Rust binary and locale data costs separately before applying these numbers to a desktop installation.

## Repeat

Use Node 20 with English and Spanish ICU data and npm 10. Populate the cache once with `npm ci --ignore-scripts --no-audit --no-fund` in the trial directory if needed. From the repository root, the offline run is

```sh
cd experiments/local-applications/localization
npm ci --offline --ignore-scripts --no-audit --no-fund
bash run.sh
```

The runner prints JSON after checking all 22 runs. Compare output, failures and digests before comparing timings. The catalog files are [English Fluent](../../experiments/local-applications/localization/en-US.ftl), [Spanish Fluent](../../experiments/local-applications/localization/es-ES.ftl), [English table](../../experiments/local-applications/localization/en-US.json) and [Spanish table](../../experiments/local-applications/localization/es-ES.json).
