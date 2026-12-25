# Trust Network

Jo puts the River Trio on his Friday jazz list. You send the recording to a friend at the film society. She's been looking for someone to play live over a silent film.

The jazz club knows the musicians. The film society has a room and a projector. Neither club can afford the show alone.

**How small can a group be and still afford to organize something like this?**

Trust Network explores how people can find an audience, earn a living and work together while keeping a say in who runs the services they rely on. The aim is to bring down the cost of cooperation far enough that a musician, a neighborhood association or a small business can afford to choose its own arrangements.

Each club can run its own **Trust Network**. The club decides which identities it recognizes and who may contact its services. It can run those services itself or hire others. Members choose the applications they use to work with shared resources, from Jo’s Friday list to the club’s recordings.

[1. Concepts](docs/concepts/README.md) · [2. Protocol and specifications](docs/guides/internals/README.md) · [3. Reference implementation](docs/guides/implementation/README.md)

[Which computer runs what?](docs/concepts/computers.md) · [Try the workshop map](site/concepts/index.html)

This repository contains a Rust reference implementation, a public client library, services, [native participant programs](runtime/), [signed Wasm applications](applications/) and a lab you can run on one Linux machine.

[Run your own network](GETTING_STARTED.md) · [Build an application](docs/guides/application-development.md) · [Contribute](CONTRIBUTING.md) · [Read the design](docs/design/trust-network-design.md) · [Browse the docs](docs/README.md)

On Linux, run `./desktop` from the repository root to [try all 19 apps](docs/applications/tn-app.md#try-all-the-apps) in **Applications**. Each run starts a fresh local network with automatic permissions for sample data.

## Who gets to decide?

You like Jo's taste in jazz. His views on city politics can wait. You follow his Friday list, and your reader decides where his picks appear alongside the other people you follow. A friend using a different reader might put the same music in a different order.

Suppose the trio wants $180 for the evening and the room costs $60. Each club expects fifteen people. At $10 a ticket either club alone comes up $90 short. Together, with thirty guests, they have $60 left over. Now they have something worth negotiating. Who books the band? Who takes the loss if it rains?

The clubs can hire a ticket seller. If the seller raises its fees after twelve tickets have sold, they have a harder question. Can they switch on Friday and still admit everyone on Saturday? Somebody has to verify the old tickets, account for the money and tell the new seller how many seats remain.

The show and prices are illustrative. In a full checkout, open `site/index.html` in a browser to try the two readers, the concert budget and the choice of ticket seller. The [publishing essay](docs/design/trust-network-publishing.md) follows the same economic question from a grower's first video to her first paying customer.

## How it works

Jo signs his Friday list under his jazz club **identity**. The list is a **resource** with its own address. Jo edits it in Publisher. You can open it in Reader or Gazette. Those **applications** understand the same publication format. You can change readers and keep your follow. Jo can close Publisher and go to the show.

Three [services](docs/concepts/services.md) make that possible. The Identity Resolution Service (IRS) tells your software which signing key the club recognizes for Jo and who keeps his publications. The Network Circuit Service (NCS) checks who may connect to each service. The Identity Data Service (IDS) stores signed records and checks which ones it may return. Reading the list gives you the titles and links. Getting the recording is a separate request.

Where does the list live while Jo’s laptop is off? The club could leave a computer running in the office. Jo’s laptop sends the signed list there. Yours asks that computer for a copy. In the [three-desktop lab](tests/netlab/README.md#try-three-live-desktops) you can sit at all three keyboards on one Linux machine.

The **Trust Protocol** gives participants common rules for identifying one another, making requests and exchanging evidence. The **Trust Internet** grows as independent networks voluntarily recognize particular claims and cooperate on agreed terms.

Suppose Jo wants to help the film society put on the show. Three decisions matter at the door.

1. **Whose word do we accept?** The jazz club can [sponsor Jo’s visit](docs/applications/federation.md). The society decides whether to enroll him with a local key. The club can authorize Jo to book the band.
2. **What may Jo do here?** The society can let him contact its box office over an authenticated, encrypted connection called a circuit. The box office still checks his [authority](docs/protocols/authorization.md) to issue tickets.
3. **Who owes what?** A seller's signed receipt can help the society honor a sale. Collecting the proceeds is a separate job. In the [file inspection example](docs/architecture/service-composition.md), a clearinghouse determines what a worker earned and a custodian holding the funds pays the worker.

These choices have costs. A shared directory can answer repeated requests on a publisher’s behalf. Its operator can also see which publications readers ask about. Moving records to another host takes evidence of where the old host stopped accepting edits.

## What works today?

The Linux lab uses real files, processes and signatures. Payments use test credits. The concert and monthly pledges illustrate possible businesses. The following experiments exercise specific parts of the design.

| Question | What happened in the lab |
| --- | --- |
| Can I follow a publisher who changes hosts? | An [independent reader](features/network/public_placement.feature) kept the original review and found the correction at the same publication address. |
| What does a growing audience cost? | For [100 readers](docs/experiments/publications.md), one shared Directory reduced the initial lookups at each origin from 200 to two. An immediate repeat needed none. Delivering the recording still used bandwidth. |
| What survives a move? | The [watchlist](docs/experiments/identity-resources.md) kept its address and signed history. Jo needed a fresh grant. In a separate recovery case a backup missed a deletion, so the replacement kept writes suspended. |
| Can I finish the film if a supplier leaves? | In the [recorded interrupted screening](docs/experiments/kerux-exit.md), one route delivered 1,050 of 3,000 frames. With three routes Jo finished without buying another membership. |
| Do permissions depend on the route? | In the [virtual network lab](docs/experiments/virtual-links.md#read-one-signed-note), a reader opened a signed note over local pipes and three virtual link types. Withdrawal stopped the next read on the open circuit. |

The software is pre-release. Use disposable data. [Storage and protocol formats can change](docs/decisions/0006-pre-release-compatibility.md). The personal node starts with local communication. A [private LAN reader](docs/applications/invitations.md#join-over-a-private-lan) needs an explicit connection policy.

## Try it yourself

[Explore the proposed desktop](site/desktop/index.html) in a browser. Play the trio, compare two personas at the club, then try sharing the bridge picture with Jo. The [design companion](docs/design/trust-network-desktop.md) explains how places, personas and applications fit together. This prototype runs offline with sample data. For the Rust implementation, choose an exercise below.

- **Run a personal network.** [Invite Jo to a screening](GETTING_STARTED.md). Sign a note, publish a link and see what Jo can read before and after you grant access.
- **Administer a network.** [Manage identities, groups and access](docs/guides/administration.md). Remove Jo from a class while keeping his invitation to the orchard.
- **Follow Friday’s note.** Compare the [protocol exchange](docs/guides/internals/README.md#follow-fridays-note) with the [running implementation](docs/guides/implementation/README.md#follow-fridays-note). See what happens to a signed record when its author changes keys.
- **Hire a service.** [Share a rough cut](tools/trust-share/README.md#run-a-transfer), verify the inspection fee and repeat pickup. Then [change archive hosts](tools/trust-share/README.md#change-archive-hosts) and keep the same ticket.
- **Share a recording.** [Send a private playlist](docs/applications/files.md), [publish a post with a recording](docs/applications/tn-app.md#publish-a-post-and-a-recording-together) or [share with a changing club](docs/applications/communities.md).
- **Take an editor offline.** [Open a signed release](docs/applications/application-releases.md), keep a private draft and choose when to accept a correction. You can also [publish your own application](docs/applications/publish-application.md).
- **Build a Wasm application.** [Make a door counter](docs/guides/application-development.md), test it, run it locally and roll back a change.
- **Build a native client.** [Check whether everyone fits](docs/applications/first-application.md) in a 42-seat room. The calculator adds the group sizes. Your Rust application owns the seating rule.
- **Change the implementation.** [Write a scenario and run the tests](CONTRIBUTING.md). The [workspace map](docs/architecture/workspace.md) shows which package owns each decision.

## Explore the design

[The Trust Internet](docs/design/trust-network-design.md) sets out the economics and protocol. [A network of your own](docs/design/trust-network-relationships.md) asks what you can take with you when you leave. [Communities, markets and services](docs/design/trust-network-communities.md) follows a workshop in Oaxaca that keeps paying to bring the same four minutes of video across the mountains.

The [connectivity](docs/design/trust-network-connectivity.md) and [resource allocation](docs/design/trust-network-resources.md) proposals explore who could carry that traffic and who would bear the cost of promising capacity. Compare them with the [current transport](docs/architecture/transport.md) and [reproducible experiments](experiments/README.md).
