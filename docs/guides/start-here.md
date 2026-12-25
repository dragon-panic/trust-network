# How people work together on a Trust Network

[Short illustrated explanations](../concepts/README.md) · [Try the decisions on a map](../../site/concepts/index.html) · [Word list](../concepts/glossary.md)

Mira has an orchard. Every time she waters the upper rows, half the water runs down the road. Jo knows how to fix the line. He could use a hand pruning his trees this winter.

If they lived next door to each other, they might settle the whole thing over the fence.

Until three weeks ago, they’d never met.

A neighborhood workshop runs a Thursday class on irrigation. Mira teaches it. Jo joined the class. One evening she shows everyone a picture of the wet road. Jo asks to see a picture of the dry end of the pipe. By the end of the evening, they’ve arranged to meet at the orchard on Friday. Jo will bring his tools. Mira will help him prune in January.

The workshop gave them a place to meet, a reason to talk and a chance to see how the other thinks. What would it take to give them some of that same freedom online?

## Who runs the workshop?

The people who teach, learn and help one another make up a **community**. They’ve agreed that anyone can come to an open evening, instructors choose the material for their classes, and only the treasurer can spend the workshop’s money.

They want to carry on between meetings. They need a way to recognize people, keep the class discussion private and share things they make. They also need to decide who can change those arrangements.

A **[Trust Network](../concepts/README.md)** puts those agreements to work online. The workshop recognizes Mira and Jo under their own **identities**. They use **applications** like Notes and Chat to work with **resources** like directions and class messages. The workshop arranges the **services** that let them find each other, connect and keep those records.

The workshop can run a network of its own. One person can run a personal network. A growers’ association with members in six countries can run one too.

The **operator** is whoever runs the network on the community’s behalf. The workshop asks Lee to do it. If a student loses a phone, Lee can suspend that student’s access to the workshop network. Now somebody calls from a new number and asks Lee to let them back in. How should Lee decide whether to believe them?

Lee leaves a computer running in the workshop office. When Mira and Jo bring their laptops to class, all three computers can talk over the workshop’s local network. A visitor can use the same Wi-Fi. To join the workshop’s Trust Network, the visitor needs an invitation and Lee’s approval.

Two independent Trust Networks can even share a computer. To tell where one ends and the next begins, ask who gets to make these decisions. [See which programs run on each computer](../concepts/computers.md).

## How does Mira know it’s Jo?

There are two people called Jo at the workshop. Only one of them offered to crawl under the fence with a wrench.

An **identity** gives people a way to refer to the same participant again and to say things about them. It starts with an **identifier**, a long name a computer can use to tell the two Jos apart. Over time, different people make **claims** about that identity.

- Lee says, “This is the Jo I enrolled on Thursday.”
- Mira says, “Jo belongs to my irrigation class.”
- Jo says, “I can be there at eight.”

Each statement has a different source. Lee can vouch for the enrollment. Mira knows who belongs in her class. They’ll find out about eight o’clock on Friday.

There’s a practical problem here. Anybody can type “Jo” under a message. How can Mira’s computer check who sent it?

Jo’s software makes a pair of **keys**. These are two related pieces of information. Jo keeps one private. His software uses it to make a **digital signature** for a particular message. Other people use the public key to check the signature. Change “eight” to “nine” and the check fails.

When Jo joins, Lee checks whom he’s dealing with and approves the public key for Jo’s identity. The pairing of an identifier and a public key is a **credential**. Mira relies on the workshop to tell her which key it recognizes for Jo.

Now suppose it’s Jo who lost his phone. Lee might ask him to come by the workshop in person. Once Lee is satisfied and the agreed recovery steps are complete, the workshop can recognize a new key for the same identity. Mira can keep referring to the Jo she knows.

Jo can use a separate identity at work. He might call one “workshop” and the other “business” on his own computer. Those local choices are his **personas**. He can decide which one to use when he opens a program.

The workshop itself needs an identity too. So does the business that agrees to store its records. People need to know whose promise they’re relying on.

## Where do the directions live?

Mira opens Notes, types “Meet at the orchard” and saves it on the workshop network. She remembers the turnoff is easy to miss and changes the directions to “Meet at the north gate”.

Notes runs on Mira’s computer. When she presses Save, the **Application Host** asks her to approve the change and the signing agent asks her to sign it. The host sends the signed note to the **Identity Data Service (IDS)** that keeps her collection.

The person or organization running the service is its **provider**. The workshop can provide storage itself or hire someone else. Either way, Mira can close Notes and go home. The IDS can still answer Jo.

Here’s what Mira has made.

```text
Mira
  └── notes collection
        ├── Friday’s directions
        │     ├── First version     Meet at the orchard
        │     └── Second version    Meet at the north gate
        └── Saturday’s packing list
```

A **collection** is a set of related things kept together under one owner. Each thing in it is an **item**. Mira has one collection containing two items.

When you ask a service to do something, the thing you want it to act on is called a **resource**. In “read Friday’s directions” the resource is one item. In “list everything in Mira’s notes” the resource is the whole collection. That distinction lets Mira share the directions and keep the packing list to herself.

Each saved version of an item is a **revision**. The software keeps the words together with details such as which note they belong to and which revision this is. Together they make a **record** that Mira can sign.

A **link** gives Jo the address of the note. This one points to the current directions. Mira can correct them without sending a new link. A link can also specify one revision so Jo can tell if the words have changed.

## How does Jo hear about Friday?

Jo has been reading Mira’s weekly field notes since before they met. She uses **Publisher** to put out a feed, a list of announcements with links. He uses **Reader** to check it on Thursdays. His decision to follow her lives in his own reading collection. Mira doesn’t have to keep a list of subscribers.

This week Mira adds “Friday pipe repair” and a link to the directions. She [releases the new edition](../applications/tn-app.md#publish-a-selection). Now anyone who reads it can see there’s a repair on Friday and copy the link. Mira has kept the words “north gate” out of the announcement.

## What happens when Jo opens the link?

Imagine the programs asking these questions on Jo’s behalf.

| Jo’s application asks | Who answers |
| --- | --- |
| “Which Jo is using me?” | Jo chooses the identity he uses at the workshop. |
| “May I contact the directory?” | The **Network Circuit Service (NCS)** checks whether Jo can open a secure connection to it. |
| “Who keeps Mira’s notes?” | The **Identity Resolution Service (IRS)**, the same directory that recognizes signing keys, checks Jo’s lookup permission and names the provider. |
| “May I contact that provider?” | The NCS checks this connection separately. |
| “May Jo read Friday’s directions?” | The provider’s IDS checks the permissions Mira gave. |
| “Are these the words Mira signed?” | Jo’s application checks the returned note and the evidence that came with it. |

Mira lets Jo look up the collection. He gets as far as the storage service and is turned away. Mira gives Jo a **grant**, a specific permission to read the note through Friday evening. The storage service accepts it. Jo opens the same link again and sees the north gate. [Try that request as Jo](../../GETTING_STARTED.md#share-one-note-and-withdraw-access) with the command-line client.

Checking which identity is asking is called **authentication**. Deciding whether that identity may do what it asks is **authorization**. You’ve probably done both at your own front door. You recognize your neighbor. You still get to decide whether to lend him the truck.

The storage provider can read this ordinary note. If Mira wants to keep the gate combination secret from the provider, she can **encrypt** it. That means turning the message into something only a person with the right key can read. Jo would then need both permission to fetch it and a key to make sense of it.

## Why have a group?

There are twenty people in the class. Imagine asking every student to keep a list of the other nineteen and to check it before sharing a photograph. Now imagine someone leaves on Thursday.

A **group** gives the class one membership list that others can rely on. The workshop decides who may change that list. It also decides what membership entitles someone to do. Belonging to the class gives Jo a voice in the discussion. It gives him no right to speak for the workshop.

The class has a **channel**, a shared conversation where members can post questions, photographs and replies. The group answers “Who belongs?” The channel gives those people a place to talk. Mira can post a lesson in Publisher, Jo can reply in Chat, and a third student can see both in Reader. The applications work with the same conversation.

The workshop also has an Editors group for its weekly bulletin. The editors can submit issues for publication and receive notices when they come out. Those permissions taken together are a **role**. When a new volunteer takes over, the workshop can put her in the Editors group. She gets the permissions that go with the job and keeps signing her work under her own name.

Jo finishes the class on Thursday. The workshop removes him from the class and changes the keys used for future messages. What happens to Friday?

| What Jo tries | What happens |
| --- | --- |
| Open the class channel again | He’s lost the membership that let him in. |
| Read Mira’s directions on Friday morning | He can. Mira gave him that permission personally. |
| Read Saturday’s packing list | He never had permission to read it. |
| Look at a picture he saved last week | He still has his copy. |

The class is one group in the workshop’s network. Jo still belongs to the network. If Lee suspended his entire identity there, even the orchard note would be out of reach.

## How does trust grow?

Jo arrives at eight. He walks to the dry end of the pipe first. By noon they’ve fixed a split coupling and the road is dry. In January Mira shows up with pruning shears.

Next spring a grower asks Mira whether she knows anyone who can help with a leaking line. Now she has something useful to say about Jo. She can tell the grower what he did, what it cost and whether he came back when he said he would. The grower can decide how much that counts for.

A signature can help the grower check that the recommendation came from Mira. The grower’s experience with Mira gives it weight. And trusting Jo to repair a pipe leaves the question of who can spend the workshop’s money exactly where it was.

Suppose the growers have their own network. They’d like to send a few members to the next class. The two communities can agree that the growers will vouch for visitors and the workshop will decide whom to admit and for how long. This kind of cooperation between independently run networks is called **federation**.

The common rules their programs use to exchange requests and check one another’s answers are called the **Trust Protocol**. They let the two communities use different software and keep their own rules. As more networks make arrangements like these, they form what we call the **Trust Internet**.

## Where to go next

- [A network of your own](../design/trust-network-relationships.md) follows a relationship from reading a grower’s field notes to hiring someone together.
- [The administrator’s guide](administration.md) shows how to give Jo access, change the class roster and check the results.
- [How the Trust Protocol works](internals/README.md) follows the messages and evidence behind Friday’s note.
- [The reference implementation](implementation/README.md) follows the same note through the software.
- [Run your own network](../../GETTING_STARTED.md) lets you try both sides of an invitation on one Linux computer.
