# How the Trust Protocol works

[1. Concepts](../../concepts/README.md) · **2. Protocol and specifications** · [3. Reference implementation](../implementation/README.md)

Mira writes “Meet at the orchard” in Notes. Publisher puts a link to those directions in her public feed. Jo opens the feed in Reader and sees the announcement. When he asks for the directions, the storage service refuses.

How can Jo verify Mira’s announcement without being able to read her note?

## What the programs exchange

A [Trust Network](../../concepts/networks.md) decides whose identities it recognizes and which connections it permits. The **Trust Protocol** gives independently written programs common ways to identify the participants, address resources, make requests and check the answers. The same exchanges can take place [on one computer or across several](../../concepts/computers.md).

A **[schema](data.md#what-is-a-schema)** describes a kind of data. It tells a recipient how to interpret the bytes, which fields to expect and what they mean. A **[service profile](services.md#what-is-a-service-profile)** describes an interaction. It tells a caller which operations a service offers, what each request concerns, who can authorize it and what counts as success.

| Question | Friday’s example |
| --- | --- |
| Whose statement is this? | Mira’s identity owns the note. The network recognizes a signing key for her. |
| Which resource? | One item in Mira’s notes collection. Its address stays the same when she corrects it. |
| What does the value mean? | `personal/note/1` identifies a text note. `tn/publication/1` identifies a document with entries and links. |
| What did Mira sign? | An `ids/record/2` statement binds the item, its value schema, a revision and its contents. |
| Which service can act on it? | The assigned Identity Data Service offers the `ids/2` profile. Jo asks it to `Read` one item. |

Each name ends in its own version number. Mira can save revision 8 of a version 1 note using version 2 of the storage profile.

## What a signed note contains

Here’s a readable outline of the first revision. Names stand in for identifiers and the text is shown decoded. The [signed representation](signed-statements.md) specifies the bytes.

```text
Signed record
  issuer       Mira’s identifier and public key
  body
    item       owner Mira  /  collection notes  /  item key for Friday
    schema     personal/note/1
    revision   1
    content    “Meet at the orchard”
    inline     length and digest of the text bytes
  signature    Mira’s signature on this statement
```

To save it, Mira sends the signed record with the intended provider, the current assignment revision and the previous item revision she expects, initially zero. That lets the provider reject an edit that arrived after another writer changed the note. Keeping the provider outside Mira’s signed record lets the original signature survive a move.

## Which service does what?

| Service and profile | Operations in this example | Decision |
| --- | --- | --- |
| **Identity Resolution Service (IRS)** · `identity-directory/1` | `Register`, `Assign`, `Resolve`, `ResolveCollection` | Which key does the network recognize for Mira? Which provider currently holds her notes? |
| **Network Circuit Service (NCS)** · `ncs/1` | `Permit`, `Connect`, `Check` | May this caller communicate with this service on this network? |
| **Identity Data Service (IDS)** · `ids/2` | `Define`, `Submit`, `Grant`, `Read`, `Withdraw` | What can the collection hold? Which signed revision can it accept? What may this caller read now? |

These are responsibilities. The operator can supply all three or arrange for a separate provider to keep the records. The [operation guide](services.md) distinguishes decisions made by the operator, requests sent by participants and evidence a service returns.

## Follow Friday’s note

Jo has the address, permission to connect to both services and permission to look up the collection. His first read fails at the last step.

```text
Jo’s client                    IRS                            IDS
     │                          │                              │
     ├── locate Mira’s notes ──►│                              │
     │◄── signed assignment ────┘                              │
     ├── read Friday ─────────────────────────────────────────►│
     │◄── permission refused ──────────────────────────────────┤
     │                                                         │
     │              Mira grants Jo a read of Friday ──────────►│
     ├── read Friday again ───────────────────────────────────►│
     │◄── signed record, original lookup, answer and receipt ──┘
```

The diagram shows the requests inside [authorized circuits](connections.md). Each service checks admission under the network’s rules. The IRS can disclose where to ask without disclosing the directions. The IDS can honor a grant to read Friday while refusing to list the collection.

Jo checks two different directory answers. Today’s answer locates the provider. The answer retained with the record identifies the key and provider recognized when the IDS accepted it. The provider’s receipt ties that earlier answer to this particular signed record. That is how Jo can verify a note Mira wrote before she changed keys.

Mira changes her signing key, then corrects the note to “Meet at the north gate”. Jo’s stable link follows the correction. A link pinned to revision 1 rejects the new record even though it carries a valid signature.

Now withdraw the grant. The IDS refuses Jo’s next read once it accepts the withdrawal. His saved copy still verifies. The [public feed](applications.md) is another resource with its own release decision.

## Reading paths

| Question | Chapters |
| --- | --- |
| How do I name something and verify who signed it? | 1. [Addresses](identifiers.md) · 2. [Cryptography](cryptography.md) · 3. [Signed statements](signed-statements.md) · 4. [Identity and recognition](identity.md) |
| How do two parties communicate and decide what to allow? | 5. [Circuits](connections.md) · 6. [Requests and replies](requests.md) · 7. [Authorization](authorization.md) · 8. [Federation](federation.md) |
| What can I store and recover? | 9. [Schemas and records](data.md) · 10. [Private values](privacy.md) · 11. [Consistency and failure](consistency.md) · 12. [Recovery](recovery.md) |
| How can independent programs work together? | 13. [Finding a service](clients.md) · 14. [Service profiles and operations](services.md) · 15. [Applications and publications](applications.md) · 16. [Interoperability examples](interoperability.md) |

## Specifications

Use these references when two parties need to agree on exact fields, signing order, access rules or the outcome of a retry.

| Exchange | Specification |
| --- | --- |
| Identify a service and name an operation | [Service profiles](../../protocols/service-profiles.md) · [Permission inventory](../../protocols/permission-inventory.md) |
| Verify a lookup, record, grant or receipt | [Directory answers](../../protocols/authorization.md#directory-evidence) · [Signed records](../../protocols/authorization.md#signed-bytes-and-references) · [Authorization](../../protocols/authorization.md) |
| Publish and verify an edition | [Publication proofs](../../protocols/publications.md) · [Merkle editions](../../protocols/merkle-archives.md) · [Application releases](../../protocols/application-releases.md) |
| Share private history | [Private collections](../../protocols/private-collections.md) · [Channels](../../protocols/channels.md) · [Activity](../../protocols/activity.md) |
| Change providers or recover records | [Collection handoff](../../protocols/authorization.md#verify-a-collection-handoff) · [Contribution transfer](../../protocols/contribution-transfer.md) · [Recovery](../../protocols/recovery.md) · [Backups](../../protocols/backup.md) |

[Next · Names, identities and addresses](identifiers.md)
