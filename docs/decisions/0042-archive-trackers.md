# 0042. Scope Archive tracking to the reader's chosen disclosure

Accepted on 2026-12-16.

Mira makes the same encrypted recording available through two hosts. Jo asks a neighborhood Archive to find the opening through the first host. Lee requests the same opening through the second. A single purchase can satisfy both readers. Publishing the first purchase at both hosts would disclose a relationship that neither the operator nor Jo necessarily approved.

## Decisions

- Give the [assigned IDS](0032-ids-stream-references.md) an optional versioned tracker hint on an authorized Archive item reply. Choose it at read time. Exclude it from the persona's signature, stored backing, checkpoint and transfer package. The IDS never needs a successful tracker call to serve an item.
- Give a tracker a separate registered credential, process, admission policy and work limits. Use the local storage and signed records of the [record Directory](0033-record-directory.md) under a distinct local-only profile. Bind each availability key to the preferred tracker's GUID even at a common fallback. Suppliers renew their own records. A tracker neither replicates nor forwards them.
- Let the reader explicitly disclose the preferred GUID to one selected [Archive](0031-stream-shares.md) before the first index request. This can identify the host. Keep [adjacent address disclosure](0040-archive-group-disclosure.md) and stream linkage separate. Send no item address, grant, key or reader identity upstream.
- The [operator](0039-archive-intermediaries.md) approves lookup and publication independently, resolves registered profiles through the IRS and chooses eligible fallback services. A hint cannot confer [spending authority](0041-archive-payment-evidence.md). Share cached bytes and serialize purchases by hash, but scope discovery and signing by approved context. Only explicitly provisioned stock or a verified fill in that context can become a listing.
- Allow bounded retries after overload or transport failure. Authenticate portable overload evidence against its issuer, network, scope and deadline. A permission refusal ends that route. A local timeout affects only the observing operator. Use a common distance order for buyers and sellers, and limit recovery probes across callers.

## Consequences

A quiet host can handle all coordination. A new mirror can remain empty until the next renewal even when every byte exists nearby. Different operators can observe different failures. Stock checks, per-block verification and the final signed item commitment remain necessary. Operators pay for independent admission, journals, renewals and discovery. A reader can decline these disclosures and still use a known supplier.
