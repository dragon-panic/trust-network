# What is a resource?

[Concepts](README.md) · [Word list](glossary.md)

Mira wants Jo to know where to meet her on Friday. She’d like to keep Saturday’s packing list to herself. Both notes are in the same place. How can she share just one?

A **resource** is the thing a request concerns. When Jo asks to read Friday’s directions, the resource is one note. When Mira asks to see a list of all her notes, it’s the whole collection.

![Mira’s notes collection holds Friday’s directions and Saturday’s packing list. Friday’s note has two revisions.](../../site/concepts/pictures/resources.svg)

A **collection** holds related things together under one owner. Each thing in it is an **item**. Mira has two items. Saving a correction to Friday’s directions gives that item a new version, called a **revision**.

A **record** keeps the words and the details needed to place them. Here it says that “Meet at the north gate” belongs to Friday’s directions and is the second revision. Mira signs that record. The [Identity Data Service](services.md) keeps it and gives her a receipt.

Mira writes in **Notes**, an application. She saves her work in `notes`, a collection. She can [open the same item in another editor](../applications/tn-app.md#save-a-note-on-a-network) such as Quill because both understand the same **[schema](../guides/internals/data.md#what-is-a-schema)**. A schema tells them how to interpret the saved data. Here the whole value is the text of a note. A calendar event might instead require separate fields for a title and a date. Quill still needs Mira’s permission to read the note.

Mira sends Jo a **link** that tells his reading program which note to ask for. She gives Jo permission to read that item through Friday evening. He can open the same link after her correction and see the new directions.

He can’t use that permission to change the meeting place, read Saturday’s list or find out what else Mira keeps in the collection.

[Previous · Identity](identity.md) · [Next · Applications](applications.md)
