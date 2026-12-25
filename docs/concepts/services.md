# What is a service?

[Concepts](README.md) · [Word list](glossary.md)

Mira saves Friday’s directions on the workshop network, closes Notes and takes her laptop home. Jo asks for the directions while her laptop is still in her bag. Who kept them?

A **service** is work a program offers to do when asked. Its **provider** is the person or organization running it. The workshop runs its own directory and storage service. Those programs need to be available when Jo asks. Mira can be out fixing the pipe.

![Jo’s client asks the IRS who keeps Mira’s notes and asks the IDS for Friday’s directions. The NCS checks both connections.](../../site/concepts/pictures/services.svg)

## What happens when Jo opens the link?

1. **Connect.** Jo’s software introduces him to the workshop directory. The **Network Circuit Service (NCS)** checks whether the workshop allows that pair to talk. They open a **circuit**, an authenticated, encrypted connection.
2. **Find the collection.** The directory, called the **Identity Resolution Service (IRS)**, knows which signing key the workshop recognizes for Mira. It also knows who keeps each of her collections. Jo has permission to look up her notes. The signed answer points him to the workshop’s storage service.
3. **Read one item.** Jo’s software opens another circuit, this time to the **Identity Data Service (IDS)**. The NCS checks whether Jo may connect. The IDS checks whether Mira has let Jo read Friday’s directions. If so, it returns the signed note and evidence Jo’s software can check.

The storage provider can read the words in this ordinary note. An [encrypted collection](../applications/private-collections.md) lets the provider store a secret without learning it.

## How does Jo’s software know what to ask for?

A **[service profile](../guides/internals/services.md#what-is-a-service-profile)** tells a program what it can ask a service to do, what to send and what answer to expect. The storage profile distinguishes reading an item from listing a collection. Jo’s program knows how to ask for either. Mira has given him permission to do only the first.

## Who else can do the work?

One person can [run all three services on a laptop](../../GETTING_STARTED.md). A club can also hire other services, such as an [Archive](../services/archive.md) to deliver large recordings.

Suppose a cooperative offers cheaper storage. If Mira [moves her notes](../services/identity.md#move-a-collection-and-reopen-it), the workshop stops taking edits to that collection, the cooperative checks the signed history and the IRS changes its answer. Jo keeps his link. Mira must give him permission at the new IDS.

[Previous · Applications](applications.md) · [Next · Computers](computers.md)
