# 7. Authorization

[How the Trust Protocol works](README.md) · [Previous · Requests](requests.md) · [Next · Federation](federation.md)

Jo leaves the irrigation class on Thursday. On Friday he can still read Mira’s directions. He cannot open the class discussion or list Mira’s notes. How does each service know what to allow?

**Authentication** establishes who is calling. **Authorization** asks whether that caller may perform a particular operation on a particular resource now. The same identity can receive a different answer for each request.

## Four decisions behind one read

Jo has enrolled on Home. To follow Friday’s link, he needs four decisions in his favor. The names in the table come from the [service profiles](services.md). Each row gives the meaning of a decision, with names standing in for identifiers.

| Who decides | Operation | Decision for Jo |
| --- | --- | --- |
| Network Circuit Service, `ncs/1` | `Permit` | Jo may contact the IRS. |
| Identity Resolution Service, `identity-directory/1` | `PermitLookup` | Jo may learn where Mira’s notes collection is assigned. |
| Network Circuit Service, `ncs/1` | `Permit` | Jo may contact the assigned IDS. |
| Identity Data Service, `ids/2` | `Grant` | The provider accepts Mira’s permission for Jo to read Friday. |

The first and third decisions each concern a caller and a service. The second concerns a reader and a collection. The fourth concerns a particular operation on one item. A permission to look up a collection can tell Jo which provider to ask without revealing the list of notes. Revoking lookup access cannot make him forget the provider’s address.

## What Mira signs

A **grant** is a signed statement of authority. Mira issues a grant under schema `authorization/grant/2`. Here are its fields in signing order.

| Field | Mira’s decision |
| --- | --- |
| `issuance` | A fresh GUID distinguishing this grant from another with identical terms |
| `network` | Home’s GUID and public key |
| `subject` | Jo’s individual identity, identified by his GUID on Home |
| `service` | The assigned storage provider’s GUID |
| `profile` | `ids/2`, which defines the meaning of the permission |
| `scope` | The reference for Mira’s Friday item |
| `rights` | One direct permission, the query `Read` |
| `through` | The last valid Unix second, according to the provider’s clock |

The **scope** identifies the resource. The [item scope rule](../../protocols/authorization.md#address-an-identity-resource) derives a reference from the owner’s GUID, collection GUID and item key. It leaves out the revision. Saturday’s list has a different scope. A correction to Friday’s directions keeps the same scope. If Mira moves the collection to a different provider, the address survives but the grant still names the original service.

Mira sends the target and signed grant to the IDS under her own identity. If the IDS accepts it, the response gives the digest of the signed grant. When Jo asks to read, the IDS checks any [circuit limit](connections.md#limit-the-conversation) and looks for current authority covering his identity, the operation and the scope. An active grant follows Jo’s GUID when Home recognizes a replacement signing key.

The [IDS permission table](../../protocols/authorization.md#delegate-access-to-identity-resources) distinguishes reading one item, listing a collection, submitting an edit and following changes. A subscription alone can return change notices. Receiving the contents needs the corresponding read or list permission as well.

## Delegate delivery of a signed edit

Mira wants an assistant to deliver a correction while she is offline. She grants the command `Submit` for Friday and signs the exact edit in advance. The assistant opens a circuit under their own identity. The IDS checks two different people.

- **Who wrote it?** The recognized owner’s signature must verify the proposed revision. The assistant cannot substitute new directions under their own signature.
- **Who delivered it?** The caller must still be authorized to submit this item, even on a retry. A copy of Mira’s signed edit alone gives a courier no right to submit it.

A successful submission must also meet the [revision rules](consistency.md). An edit prepared before somebody else corrected the note may already be out of date.

## Give the job to whoever is on duty

The **Collection service** offers the separate profile `collection/1` for signed editions. It supports grants to direct group members. Mira wants Jo to submit editions while he belongs to Editors and to keep reading after he leaves. She requires grants for reading and issues two grants for the same collection.

| Subject | Rights |
| --- | --- |
| Direct members of Editors | Editor role, version 1, covering the command `PublishEdition` and subscription `EditionPublished` |
| Jo personally | Query `GetEdition` |

A **role** bundles permissions. Mira’s first grant includes the signed role definition. Revising that definition later leaves this grant unchanged. Jo still acts under his own key. A grant to the group’s own identity would require the group to act.

The service can honor Jo’s personal query without telling the roster provider that he asked. For publication, it checks the relevant grant and asks the [group service](../../protocols/authorization.md#check-a-group-before-delivering-an-edition) whether Jo qualifies. A positive answer counts for that request alone. An unavailable roster supplies no authority. The Collection service checks the exact grant and its deadline again before accepting Mira’s signed edition.

Removing Jo stops later membership checks from succeeding. An operation that already passed its check can finish. If Jo rejoins, a still-active group grant can cover him again.

## Withdraw one right

Mira can end Friday’s grant early. She signs `authorization/revoke/1` with one field, `grant`, containing the exact signed grant’s digest. She sends the collection and signed withdrawal to the IDS using `Withdraw`. Once recorded, it stops subsequent reads relying on that grant, even on the same circuit. The service signs `authorization/revoked/1` over the profile and grant digest.

Mira checks the receipt against the expected service, profile and grant. If the reply goes missing she can repeat the same withdrawal. A separate grant remains usable. An earlier reply can still arrive. Jo keeps any copies he saved.

[Delivery matters](../../protocols/authorization.md#deliver-a-withdrawal). Filing a signed withdrawal as a note preserves a copy. Only the service that relies on the grant can change its answer to the next request.
