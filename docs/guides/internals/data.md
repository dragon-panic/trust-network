# 9. How data is organized

[How the Trust Protocol works](README.md) · [Previous · Federation](federation.md) · [Next · Private data](privacy.md)

Mira opens Friday’s directions in a different editor. How does it know which item to request, how to ask for it and what to do with the answer?

| Question | Agreement | Friday’s example |
| --- | --- | --- |
| Which item? | An [address](identifiers.md) identifies the owner, collection and item key in a network. | Mira’s notes collection, Friday’s key |
| How do I ask for it? | A [service profile](services.md#what-is-a-service-profile) defines operations, their permissions and what callers can expect in reply. | Ask the assigned Identity Data Service (IDS) for `Read` under `ids/2`. |
| What do the bytes mean? | A **schema** defines the shape and meaning of a particular kind of data. | Interpret the value of a `personal/note/1` item as the text of a note. |

## What is a schema?

A schema has a versioned name. In `personal/note/1`, the last component names version 1. Notes and Quill agree that the value is UTF-8 text. They can present it differently. If a calendar application expects a title field, a note containing the words “Friday at eight” is still a note.

Mira can put a separate event in her calendar. Here is the body of a signed **schema document** (`ids/schema/1`) for that kind of event, formatted for reading.

```json
{
  "name": "calendar/event/1",
  "encoding": {
    "Json": {
      "type": "object",
      "properties": {"title": {"type": "string"}},
      "required": ["title"]
    }
  },
  "relations": {}
}
```

The value `{"title":"Friday"}` fits. A missing title or a numeric title fails. The empty `relations` map permits no named links on this document. The calendar still has to decide what “Friday” means to a person scheduling a visit.

There are two ways to share a schema.

- **By name.** Applications already agree on the format. The IDS checks that the collection accepts the name. Interpreting the value falls to the applications.
- **With a signed document.** The collection owner includes the document in the collection definition. It specifies opaque bytes or a bounded JSON shape and may declare named relations with expected target schemas. Each live record using that schema includes the digest of the signed document. The IDS checks conformance on submission and import. A reader checks the name, signature, digest, value and links, and can require a particular issuer.

A name alone can hide a disagreement between two calendar publishers. The digest tells Jo exactly which document Mira used. An item reader can ask the IDS for that document without learning what else her collection accepts. See [portable value schemas](../../services/identity.md#portable-value-schemas).

## What does the IDS store?

A **collection** groups items under one owner. The Identity Resolution Service (IRS) assigns the collection as a unit to one IDS. The collection owner gives the IDS a fixed definition with one to 32 distinct schema names and optional descriptive metadata and schema documents. Each **item** has a separate sequence of signed revisions.

```text
Mira’s notes collection
  ├─ Friday’s item
  │    ├─ revision 1   Meet at the orchard
  │    └─ revision 2   Meet at the north gate
  └─ Saturday’s item
       └─ revision 1   Bring gloves
```

Mira signs a **record** for each revision. The signing schema `ids/record/2` defines the outer statement. Its `schema` field names the format of the application value. Here are the fields in signed order for Friday’s second revision.

| Field | Meaning here |
| --- | --- |
| `item` | The collection address (Mira’s subject GUID and collection GUID) and Friday’s 32-byte item key |
| `schema` | `personal/note/1` |
| `revision` | 2 |
| `content` | The value bytes for “Meet at the north gate” |
| `inline` | Length 22 and SHA-256 digest of those 22 UTF-8 bytes |

A [streamed value](../../services/identity.md#read-signed-item-data) can carry length and digest in the signed content while the bytes travel separately. A removal occupies the next revision and retires the key. Neither form includes the inline field. See the [record encoding](../../protocols/authorization.md#signed-bytes-and-references).

## Which service handles each operation?

The network checks [circuit admission](connections.md) to each service. These are the requests for an ordinary collection.

| Service and profile | Request | Successful result |
| --- | --- | --- |
| IRS · `identity-directory/1` | Resolve Mira’s collection under `ResolveCollection` | Signed recognition of her current signing key and the assigned IDS, with separate revisions |
| IDS · `ids/2` | `Define` with the owner’s collection definition | The provider confirms the definition. Repeating the same definition is safe. |
| IDS · `ids/2` | `Submit` with provider ID, assignment revision, expected prior item revision and owner-signed record | Exact reference to the accepted item, schema, revision and signed record digest |
| IDS · `ids/2` | `Read` with the item address | Current live record, original lookup, signed IRS answer, signed IDS receipt and delivery information |
| IDS · `ids/2` | `Schema` with the item address | The signed schema document, when present, under the same item read permission |
| IDS · `ids/2` | `Describe` or `List` with collection authority | The definition or a page of current records |

The digest in an exact reference covers the entire signed record. The digest in `inline` covers just the value. Two items with identical directions can have the same value digest and different signed record digests.

## Which invitations still point to Friday?

An invitation can include a [named link](../../protocols/service-profiles.md#resource-references-and-named-links) called `directions`. A stable link follows the correction. A pin to revision 1 detects that the current answer has changed. The pin cannot compel a provider to supply an earlier copy.

Mira can ask each IDS to `List` the invitations in a collection she may list, filtering by schema and setting `linked_to` to Friday’s item. Both sorts of link match. She checks the returned links to see which invitations pinned the original. Each request reveals the target to that provider. Jo’s own private invitations can remain invisible to her.

A page holds up to six records in bytewise key order. Use the returned `next` key as the exclusive `after` bound for the next page. Each ordinary list request sees current data. To keep one view while people edit, take a [snapshot and follow changes](consistency.md#follow-a-changing-view).
