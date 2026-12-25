# 14. Service profiles and operations

[How the Trust Protocol works](README.md) · [Previous · Finding a service](clients.md) · [Next · Applications](applications.md)

Jo can ask the storage provider to read one note. The provider can also list a collection and accept a correction. All three operations concern the same kind of note. Only one of them falls within the permission Mira gave Jo.

## What is a service profile?

A **service profile** is a versioned agreement about what a service does. It defines the operations, the requests and replies, the authority each requires and what changes when an operation succeeds. It also tells the caller how to interpret a refusal, a repeated command or a gap in a subscription.

| Name | Kind | What the name tells Jo |
| --- | --- | --- |
| `personal/note/1` | Value schema | Interpret these bytes as a text note. |
| `ids/record/2` | Signed statement schema | Check a record with an item address, value schema, revision and content. |
| `ids/2` | Service profile | Use the operations and permission rules for identity data. |
| `Read` | Query in that profile | Ask for the current value of one specific item. |

Mira can switch from Notes to Quill because both understand the same [value schema](data.md#what-is-a-schema). She can change storage providers because both offer the same profile and can [hand over the collection](consistency.md#change-providers). A provider’s identity tells Jo whose answer he is checking. Several providers can offer the same profile.

## Which service makes each decision?

These are selected operations from the [permission inventory](../../protocols/permission-inventory.md#admission-lookup-and-publication). The names describe permissions and responsibilities. Some decisions belong to the operator. Others take several messages to carry out.

| Authority | Request or decision | Result |
| --- | --- | --- |
| IRS · `identity-directory/1` | `Register`, `ChangeKey`, `SetStatus` | Recognize a key, replace it or change participation status. These decisions have separate evidence. |
| IRS | `RegisterService`, `WithdrawService`, `Resolve` | Maintain and look up the signed ways to reach a known service. |
| IRS | `Assign`, `Switch`, `PermitLookup`, `ResolveCollection` | Place a collection, move it or decide who can learn its current provider. |
| NCS · `ncs/1` | `Permit`, `Connect`, `Check` | The operator permits a caller and destination. The network checks admission. The destination signs the welcome for an accepted connection. |
| IDS · `ids/2` | `Define`, `Submit` | Accept the collection’s schema rules, then check each signed revision against its assignment and expected predecessor. |
| IDS | `Read`, `List` | Return one item with its evidence or a page of records under separate authority. |
| IDS | `Grant`, `Withdraw` | Accept a permission or record its withdrawal and return a signed withdrawal receipt. |
| IDS | `ItemChanged`, `CollectionChanged` | Supply change notices for the authorized item or collection. A notice can prompt a separate read. |
| IRS and IDS | IRS `Disclose` and `ObservePlacement`, IDS `Release` and `Public` | Disclose where a collection lives, then publish and inspect a decision about one [exact edition](applications.md). |

An operation can have several request forms. Under `ids/2`, a caller with item read access can request the record with `Read` or just its signed schema document with `Schema` when available. A subscriber can use `Snapshot`, `Continue` and `Poll` under one change permission. [Requests and replies](requests.md) shows what goes into a message.

## What does a profile declaration contain?

The signed declaration under `authorization/profile/2` gives programs a common vocabulary for permissions. Here is the body of the [printer example](../../../interop/identity_resources.json), spaced for reading.

```json
{
  "name": "printer/proofs/1",
  "subjects": ["Identity"],
  "resources": [{
    "resource": {"Reference": "Proof"},
    "key": {"sha256/raw-bytes/1": {"input_schema": "printer/proof-bytes/1"}}
  }],
  "operations": [{
    "permission": {"Query": "ViewProof"},
    "resource": {"Reference": "Proof"},
    "event_schema": null,
    "requires": [],
    "optional": [],
    "produces": ["printer/proof-bytes/1"]
  }]
}
```

Read it from the printer’s point of view.

- **Who can receive a grant?** The `subjects` field allows an individual identity.
- **Which proof?** The resource rule identifies the proof by the SHA-256 digest of its original bytes. A corrected map has different bytes and therefore a different scope.
- **What may the caller do?** `ViewProof` is a query about one proof. No event schema applies. A subscription would name the kind of event it delivers.
- **What data does the operation exchange?** The declaration names no required or optional input schemas. The request still has to identify the proof. The declared output uses `printer/proof-bytes/1`.

The declaration lets two parties agree on the meaning of a grant. The accompanying [operation specification](../../protocols/service-profiles.md#specify-observable-behavior) still has to say how to request the proof, how the printer checks authority, what comes back and how failures behave. A printer that advertises this profile has yet to accept an order to print anything.
