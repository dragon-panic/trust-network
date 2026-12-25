# What makes a Trust Network?

**1. Concepts** · [2. Protocol and specifications](../guides/internals/README.md) · [3. Reference implementation](../guides/implementation/README.md)

A **[Trust Network](networks.md)** is a set of participants and services that rely on a common authority to recognize identities and decide who may connect to whom. Participants choose the applications they use to work with their resources.

You can run a network for yourself on one computer. At the neighborhood workshop, the members ask Lee to run theirs. Mira teaches irrigation there. Jo reads her weekly field notes. This Friday he’s going to help her fix a pipe at the orchard.

| Part of the network | At the workshop |
| --- | --- |
| [Identities](identity.md) tell us **who** is acting. | Mira signs her work. Jo asks to read it under his own name. The workshop and its storage provider have identities too. |
| [Resources](resources.md) are **what** people work with. | Mira keeps directions in a note and announces Friday’s repair in her public feed. Jo keeps his own list of things to read. |
| [Applications](applications.md) are the **tools people use**. | Mira writes in Notes and edits her feed in Publisher. Jo opens the feed in Reader. |
| [Services](services.md) **do work for those tools**. | They identify the participants, let them connect, store the signed records and check each request. |

## From Notes to Publisher to Reader

![Mira uses Notes for her directions and Publisher for a feed that links to them. Jo uses Reader to read that feed and save a follow of his own.](../../site/concepts/pictures/applications.svg)

Mira writes “Meet at the orchard” in **Notes**. When she saves it on the network, the [Application Host](applications.md) on her computer gets her approval, asks her signing agent to sign the note and sends it to the service that keeps her notes. She can close Notes now. The note has its own address.

In **Publisher** she announces “Friday pipe repair” and includes a link to the note. She releases this edition of her feed publicly. Anyone who can reach it can see the link.

Jo opens the feed in **Reader**. He can switch to **Gazette** and read the same edition because both programs understand the publication format. When he follows the feed, his software saves its address in his own encrypted reading collection. He can check for new entries whenever he likes.

**So which gate should Jo use?** He still has to ask for Mira’s note. His follow, her feed and her directions are three separate resources with separate access rules.

## How the workshop answers Jo

Jo uses the workshop identity he enrolled with. His software already knows how to reach the workshop and check its answers. The network arranges [three services](../design/trust-network-design.md#infrastructure-service-profiles) that work together on his request.

| Question | Who answers |
| --- | --- |
| May Jo contact this service? | The **Network Circuit Service (NCS)** checks whether Jo may open a secure connection, called a circuit. This check applies to both the directory and the storage service below. |
| Which key does the workshop recognize for Mira, and who keeps her notes? | The **Identity Resolution Service (IRS)** is the workshop’s directory. If Jo may look up the collection, it tells him which storage provider to ask. |
| May Jo read this particular note? | The **Identity Data Service (IDS)** keeps Mira’s signed records. It checks Jo’s permission before returning the directions. |

Mira lets Jo look up her notes collection. He finds the right provider and gets turned away. She gives him permission to read just Friday’s note. Now he can read “Meet at the orchard”. Saturday’s packing list stays between Mira and her storage provider.

The orchard has three gates. Mira corrects the note to “Meet at the north gate”. Jo opens the same link again and sees the correction. Mira didn’t have to republish the feed or send him a new link.

[Try the invitation on one computer](../../GETTING_STARTED.md) with the command-line client, or [publish a selection on the desktop](../applications/tn-app.md#publish-a-selection).

## Which computers have to stay on?

The workshop can keep its services running on a computer in the office. Mira and Jo each run applications and a signing agent on their own laptops. Once the office computer has accepted Mira’s note and her grant, Jo can read the note while Mira’s laptop is in her bag.

What if the office computer is also somebody’s desktop? In the [three-desktop lab](computers.md), Mira’s machine runs the network services. This time Lee publishes a post and Jo reads it.

![Lee sends his signed post to storage on Mira’s computer. Jo retrieves it from there over a separate connection.](../../site/concepts/pictures/computers.svg)

Lee can switch off his machine after publishing. Mira can close her applications, but the services on her machine must keep running for Jo to fetch the post. [See how the computers connect](computers.md) or [try taking one offline](../../site/concepts/index.html#computers).

## Explore one idea at a time

- **The network** · [Who sets the rules?](networks.md) → [Which Jo?](identity.md) → [What’s in a collection?](resources.md) → [How do applications work together?](applications.md) → [Who keeps the note?](services.md) → [Which computer does what?](computers.md)
- **Working together** · [Relationships](relationships.md) → [Groups](groups.md) → [Permissions](permissions.md) → [Agreements](agreements.md) → [Federation](federation.md)
- **Look up a term** · [Word list](glossary.md)

[Try the workshop map](../../site/concepts/index.html) in a browser. Take Jo out of the class. Can he still find his way to the orchard? Move Mira’s notes to the cooperative. What has to change before Jo can read them there?

[Read Mira and Jo’s story](../guides/start-here.md) · [Administer the workshop](../guides/administration.md) · [Follow the same note through all three levels](../guides/README.md)
