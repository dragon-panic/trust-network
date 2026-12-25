# 9. How data is organized

[Reference implementation](README.md) · [Protocol](../internals/data.md) · [Previous · Federation](federation.md) · [Next · Private data](privacy.md)

Mira has directions for Friday, a packing list for Saturday and three invitations that refer to [Friday’s note](../../../GETTING_STARTED.md#save-fridays-note). She changes the meeting place. Which invitations now point to the north gate? Which still refer to the old directions? Could she find every reference someone else has made to her note?

## Find the item

Follow the [Rust types](../../../crates/trust-protocol/src/resources.rs) from the outside in. Here is what Mira’s notes collection looks like after her edit.

```text
Collection { subject: Mira’s GUID, collection: notes GUID }
  ├─ Item { key: SHA-256("Friday"),   … }
  │    ├─ revision 1    Meet at the orchard
  │    └─ revision 2    Meet at the north gate
  └─ Item { key: SHA-256("Saturday"), … }
       └─ revision 1    Bring gloves
```

`Collection::item` combines both GUIDs with a 32-byte key. Each item has its own revision sequence. Mira can edit Friday without knowing whether someone has changed Saturday. The [assignment](../../decisions/0005-collection-resolution.md) covers the entire collection. If Mira moves it to another Identity Data Service (IDS), both items go together and keep their addresses. If she wants to move the packing list independently, she should give it a separate collection.

## Decide what belongs together

A collection’s immutable `Definition` names one to 32 distinct versioned schemas. One collection can hold several types, such as watchlist entries and ratings. A list grant can expose both, including the bodies. A schema filter helps a player display just the entries. It gives the owner no assurance about what a caller with list authority can learn.

For the first ordinary `tn put`, [the CLI](../../../runtime/tn/src/edit.rs) builds a `Record` with Friday’s item, schema `personal/note/1`, revision 1 and `Content::Value` containing the UTF-8 bytes. Mira signs this statement under `ids/record/2`. The outer version tells other implementations how to read the record. The inner name tells Jo’s application how to interpret those bytes.

Two applications might disagree about what a note contains. Mira can include a [signed schema document](../../decisions/0010-portable-schemas.md) in the definition. Each live value under that schema then uses `Content::Document` and pins the signed document by digest. [`Schema::check`](../../../crates/trust-protocol/src/resources/schema.rs) checks the pin, name, signature, declared relations and any specified JSON shape. An accepted string can still give Jo the wrong directions.

## Follow the bytes

Look at the [wire representation](../../../crates/trust-protocol/src/resources/data.rs) before writing another client. For Friday’s note, serialization adds an `inline` field containing the length and SHA-256 digest of the value. The decoder checks both. Larger items can use [streamed data](../../decisions/0032-ids-stream-references.md) with a signed length and digest, letting the IDS change how it delivers the bytes.

The [SDK’s `submit`](../../../crates/trust-client/src/resources.rs) wraps that signed record in a `Submission`. It names the provider, the assignment revision and the expected **previous item revision**, zero for creation. On success the client checks the returned `Exact` against the signed proposal. The [verification evidence](signed-statements.md) travels with the accepted value in a `Stored` bundle.

## Look up references in reverse

Suppose an invitation is a signed document with a relation named `directions`. On every append, [`State::append`](../../../services/identity/src/collections.rs) updates two indexes in the invitation’s collection.

| Index | Key | Value |
| --- | --- | --- |
| `by_key` | Invitation’s item key | Positions of its accepted revisions in order |
| `by_target` | Friday’s full item address | Keys of current records linking to Friday |

Replacing the invitation removes its former links from the reverse index and adds its current ones. Both [stable and exact links](identifiers.md#pin-one-revision) to Friday use the same target item. Inspect the returned relation to tell them apart. A stable link follows the correction. A pin to revision 1 still selects the original and can fail if the service only supplies revision 2.

Mira can send a `Query` with `linked_to` set to Friday’s item in each collection she can list. For snapshots and change notices, [`Target::links(collection, item, schema)`](../../../crates/trust-protocol/src/resources.rs) applies both the target and schema filters. Each request reveals the target to that provider. An invitation in Jo’s private collection can remain invisible to her. [ADR 0011](../../decisions/0011-resource-links.md) explains why a backlink search has this boundary.

## Try a filtered query

From the repository root with the [offline test programs](../../../CONTRIBUTING.md#choose-checks) ready, run

```sh
"$HOME/.local/bin/tn-ipc-test" spec features/services/identity_resources.feature
```

Find [the watchlist scenario](../../../features/services/identity_resources.feature) and trace [`mixed`, `query` and `both`](../../../tests/acceptance/identity_resources.rs). Mira stores two entries and a rating. The query asks for one entry per page. The service filters current records in bytewise key order. `Page::next` supplies the last returned key for the next request’s exclusive `after` bound. Expect two pages with both entries exactly once and no rating. Then find the removal scenario. `Content::Removed` preserves the revision history while leaving the item out of the current list.
