# Which computer does what?

[Concepts](README.md) · [Word list](glossary.md)

Lee publishes “Bring a wrench on Friday” and shuts down his computer. Jo comes home an hour later, opens Reader and sees the post. Which computer answered him?

## Three computers, one network

Mira, Jo and Lee each use their own computer with its own programs, files, keys and network connections. A computer running these programs is called a **node**.

Mira’s computer does two jobs. She uses it as her own desktop. It also runs the services for a Trust Network called Home. Jo and Lee each have a separate connection to it.

![Lee’s Publisher sends the signed post and feed to services on Mira’s computer over link B. Jo’s Reader gets the feed and post over link A. Each computer runs its own Application Host and signing agent.](../../site/concepts/pictures/computers.svg)

The arrows follow the post. Requests and replies travel both ways on each link.

1. **Lee writes.** Publisher runs on Lee’s computer. His Application Host asks his signing agent to sign the post and the new edition of his feed. His private key stays on his computer.
2. **Mira’s computer stores the records.** Over link B, Lee’s host looks up the provider for each collection in the directory (IRS). The circuit service (NCS) checks each connection. The storage service (IDS) checks and keeps the signed records. Once the service confirms public release, Lee can shut down his machine.
3. **Jo reads.** Jo already has Lee’s feed address. His host uses link A to check the feed and fetch the post he selects. It verifies the records before handing the text to Reader. Jo sees Lee’s words even though Mira’s machine supplied the copy.

Mira can close her own desktop and leave the services running. Turn off her whole computer and nobody can fetch a fresh copy. A workshop that needs those records every evening has a reason to pay for a computer somebody keeps running.

[Try switching off a computer](../../site/concepts/index.html#computers) in the illustrated example.

## How do two computers meet?

A **local area network (LAN)** carries traffic between computers. A **Trust Network** decides which identities it recognizes and which services they may contact. Jo can plug his laptop into the workshop’s Ethernet switch and still have no way to read Mira’s note.

Here’s how the [two-computer setup](../applications/invitations.md#join-over-a-private-lan) works on an isolated LAN. Mira uses the workshop computer to write her note. Jo brings his laptop.

| Step | Workshop computer | Jo’s laptop |
| --- | --- | --- |
| Connect the machines | The operator approves Jo’s laptop as a neighbor and starts listening for requests to the directory and storage service. | Jo supplies his laptop’s public connection details. The private key stays on the laptop. |
| Choose a network | The operator sends an invitation with the network’s public key and service addresses. | Jo checks the fingerprint with the operator independently, then joins. His computer now knows where to call and whose answers to accept. |
| Enroll Jo | The operator checks Jo’s application and approves his identity. | Jo’s signing agent signs the enrollment request with his own key. |
| Read Friday’s note | The operator permits connections to the two services. Mira allows the lookup and grants a read of Friday’s note. | Jo’s client asks the directory where the collection lives, then asks storage for the note and checks the reply. |

Unplug Jo’s cable and his request can’t reach the workshop. Plug it back in and he can try again. Withdraw his grant instead and the service answers him with a refusal. Repairing the cable can only solve one of those problems. [Trace the two connections](../guides/implementation/README.md#from-one-machine-to-two) or [try interrupting a link](../../tests/netlab/README.md#use-the-guest-consoles) in the relay lab.

## Can one computer do all of this?

Yes. A single computer can run both the applications and the services they use. Requests stay on that computer. To let Jo read from his own laptop, the operator needs a way for the two machines to exchange requests and replies. [Compare the three working setups](../guides/implementation/README.md#from-one-machine-to-two).

[Previous · Services](services.md) · [Next · Relationships](relationships.md)
