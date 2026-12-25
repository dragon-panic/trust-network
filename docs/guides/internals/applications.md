# 15. How applications share resources

[How the Trust Protocol works](README.md) · [Previous · Service profiles](services.md) · [Next · Interoperability](interoperability.md)

Mira’s note, the feed that links to it and Jo’s follow are separate records. Which ones have to change when Mira corrects the directions?

| Application | Owner and resource | Value schema | What the value says |
| --- | --- | --- | --- |
| Notes or Quill | Mira’s note | `personal/note/1` | Meet at the orchard. |
| Publisher | Mira’s feed | `tn/publication/1` | Here’s Friday’s announcement and the address of the directions. |
| Reader or Gazette | Jo’s private follow | `tn/publication-follow/1` inside an encrypted value | Check this feed and remember which entries I’ve seen. |

## What does Publisher put in the feed?

Here is the decoded value of a short publication. The address uses example identifiers. The [address rules](identifiers.md) apply to each reference.

```json
{
  "title": "Field notes",
  "description": "News from the orchard",
  "form": "feed",
  "entries": [{
    "id": "friday",
    "references": [{
      "name": "directions",
      "address": "ids://07070707-0707-0707-0707-070707070707/00010203-0405-0607-0809-0a0b0c0d0e0f/ab5aa970-74c4-54a0-6320-57e704220d9a/e21f3f372a46d4be7b49f6809fc91baefeadae004af06485518e124a142c0271?schema=personal/note/1"
    }],
    "title": "Friday pipe repair"
  }]
}
```

The entry ID identifies this announcement within the feed. The reference name tells the reader what the link is for. The address identifies a resource with a different schema and its own access rules. Anyone who gets this edition can learn that the two resources are related.

For a small inline publication, Mira signs a record containing the document bytes and indexed links. A reader checks that the links agree with the document. The reader can make this check without requesting any target.

## Save, disclose and release

1. **Save.** Under `ids/2`, Mira submits a signed revision of the feed. The IDS confirms the exact record it accepted. A later saved draft can coexist with an earlier public edition.
2. **Disclose the placement.** Mira authorizes the IRS to make the publications collection’s assignment public. That reveals a provider and endpoint. The assignment for her notes is a separate decision.
3. **Release.** Mira asks the IDS to make an exact edition public. The decision names the assignment and advances the release sequence. A later suspension advances that sequence again.
4. **Read.** Jo checks the IRS observation of the disclosed placement and the assigned IDS’s observation of the release. He verifies the exact edition, including the publisher’s signature and the provider’s acceptance receipt. For a fresh answer both observations must match his challenge. See [publication proofs](../../protocols/publications.md#addresses-and-statements).

Jo now knows that Mira announced Friday’s repair. To learn where to meet her, he needs a [separate read of the note](requests.md). The feed’s public release gave him no grant to present to the notes provider.

## What does Reader remember?

A follow belongs to Jo. It names a network and a stable source item. Jo’s [private collection](privacy.md) can also hold his labels, notification preference, maximum observation age, latest verified edition, seen entry IDs and the evidence needed to recognize an older public answer.

Saving that follow requires no registration with Mira. Refreshing it asks for a publication and can reveal Jo’s interest to the service he contacts. If Jo switches readers, the new reader can use his saved history with his permission.

## What changes on Friday?

| Change | Effect on Jo’s next visit |
| --- | --- |
| Mira changes the note to “Meet at the north gate”. | The stable reference leads to revision 2. The feed can stay at revision 1. A link pinned to the first note would detect the difference. |
| Mira corrects the feed title and releases a new edition. | The new edition still contains `friday`. Jo has already seen that announcement. |
| Mira announces another repair with a new entry ID. | Jo’s next refresh can identify a new entry, even if it points to the same directions. |
| Mira withdraws Jo’s note grant. | A fresh note request fails. The feed remains public and Jo keeps any copy already saved. |

A class discussion makes a different choice. Under [`channel/1`](../../protocols/channels.md#verify-a-workshop-decision), a workshop defines the audience, each author contributes to a separate signed stream and readers combine the streams. Publisher, Chat and Reader can present that discussion differently while relying on the same signed events and membership decisions.
