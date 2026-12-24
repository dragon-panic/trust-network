---
title: A desktop of your own
date: 2026-12-20
status: proposal
tags: [trust-network, personal-computing, applications, workspaces, authority]
---

# A desktop of your own

*Companion to [The Trust Internet](trust-network-design.md), [A network of your own](trust-network-relationships.md) and [Communities, markets and services](trust-network-communities.md).*

Jo sends you a recording. Halfway through the piano solo you leave his letter to check the seating plan. The music stops.

A few years of using computers have taught us to expect this sort of thing. Imagine trying to explain it to the pianist.

You'd like to keep listening, open the seating plan for Friday, send Jo the photograph of the bridge where the musicians should turn left and check whether the workshop can lend the club a projector. Half a dozen people and institutions may be involved. How much of their internal organization should you have to learn to get through the afternoon?

[Try the desktop](../../site/desktop/index.html) from a checkout. Open the file in a browser and choose **Prototype guide** for the exercises. The people, permissions, providers and transactions live in the page. The music plays locally. The [prototype plan](../../plans/desktop.md) pairs each exercise with a design question.

## Where the operating system ends

An operating system lets several programs use the same disk without requiring each author to write a disk driver. It also decides which program may read which file. The owner of the machine can give it that job.

Extend the desk across a valley. I own the laptop. The film society owns the projector. A cooperative operates the radios. My neighbor has a spare drive. She might gladly hold a spare copy of the film overnight. Ask her to keep the machine running for a year and she wants to talk about the electricity bill.

There is no one to whom all five of us have handed the job of allocating our property. We can still give an application a familiar way to ask for storage, offer terms and say how much it may spend. [Agreements and markets](trust-network-communities.md) do some of the work a scheduler does inside one computer. Anyone we hire to coordinate a particular job has authority only under that arrangement.

“Distributed operating environment” describes the experience we want from a [Trust Network OS](trust-network-os.md). Linux can go on scheduling local processes. An independent provider can use entirely different machinery. The [protocol](trust-network-design.md#2-protocol-architecture) concerns what the parties can ask of each other, decide and verify. A provider may refuse. A receipt may arrive tomorrow. Both facts belong in the interface.

A traditional file manager might report “Saved” the instant a local write succeeds. At this desk the editor might show **Draft on this device**, **Waiting for Hill Storage** or **Revision 8 accepted**. If the connection breaks after submission, recovering a receipt for the same write beats asking the musician to guess whether she should publish it twice.

## One screen, two choices

Open **Personal**. There are the directions I haven't finished writing and the photograph I want to send Jo. Now choose **Jazz Club** under **Networks**. I can still find Resources, Applications and Services in the same order. Resources shows the club's music. Services tells me who operates the screening room. I have no business moving the club's storage because I found a better price for mine.

Read the sidebar from the top down. First choose where to work. Then choose what to do there. The heading above the sections repeats the place. The name at the top of the screen tells me who I am there. Collapse the sidebar to icons on a laptop. On a phone the same list opens over the page and gets out of the way after a selection.

An application takes the main view. The sidebar stays within reach. If I open a photograph from Resources, Back takes me to the list. If I leave Music while the trio plays, a small player follows me. It shows the identity and place that started the session. There is a difference between leaving a page and ending a job.

| Responsibility | What I expect from it |
| --- | --- |
| Personal desktop | Keep my places, shortcuts, recent work and preferences together. |
| Resource browser | Visit a person or community, follow a link, inspect a resource and choose an action. |
| Navigation | Show one view, identify its place and persona, and let me return to earlier work. |
| Application runtime | Start, isolate and stop an instance, broker its requests and contain failures. |
| Participant services | Reach providers, protect keys and carry out separately approved jobs. |

## Choose your own Home

I'd ship the reference desktop as a collection of ordinary applications and offer the sidebar as one choice for **Home**. A musician might prefer a set list with a large clock. A workshop might start the day with outstanding orders. I can change my mind about Home without asking the author of my editor to support a different desktop.

Choosing Home answers one question. Which application should the host show first? Every package comes through the same admission checks, runs in the same kind of sandbox and can request the same capabilities. The reference desktop gets no private interface. Even a list of recent documents is information I might withhold. If I decline, the desktop can still show shortcuts I have given it.

The **host** is the trusted program that runs those applications. It draws the active application's verified identity and the participant's chosen context, routes input and owns the controls for choosing, approving, stopping and replacing software. The sidebar can stay visible beside an editor without seeing a single keystroke typed into the editor. The host draws both views separately. I need a way to reach its settings even if Home freezes, lies to me or refuses to leave.

The **application** supplies behavior. Each [reference application](../../applications/) ships as a signed bundle, independently of the [native host](../../runtime/tn-app/). Given its own state and an event, a sandboxed WebAssembly component can return updated state, a description of its view and a request. A terminal host might render a list with a selection marker. A phone might show the same choices as large touch targets. In either case the component can ask to open an item. The host decides whether it may do so and the service still enforces its own rules.

I'd judge the [boundary](../decisions/0057-desktop-intents.md) by a simple experiment. Remove our desktop, choose someone else's and finish Friday's invitation with the same tools. What breaks? If the new desktop needs a secret call to our program, we owe its author a better interface.

## Choose your own host

Now replace the program that runs the desktop. A developer should be able to build a host for Electron, a browser, iOS or Android from the [same published interface](../architecture/host-interface.md) and run the same compatible applications. I'd like to choose my editor once and have it work with a keyboard on the laptop and a touch screen on the train.

Take **Save**. In a command-line interface I might type the number beside it. In a full-screen terminal I press Enter. On the phone I tap. Notes receives the same event. It proposes saving the same text. If the service accepts revision 8, each host can report that result. If the connection drops before the answer arrives, each owes me an honest “Still checking” and a way to find out.

Jo can [install Notes](../applications/application-releases.md) before boarding a train. The host keeps the exact signed bundle and the evidence it checked. A photographer can replace a recommendation while Jo is writing. When the train gets a signal the host can show the new target. Jo still has the editor and the unfinished letter.

The choice of host matters. I trust it with the words I type and the decisions I make. I can ask which functions it supports, which applications it admits and how it keeps them apart. A host can offer text editing while lacking playback. A host that supports playback still needs my permission to open a private recording. A new installation can request my saved work through a service. It inherits no authority from the old one.

On the phone, a survey application might ask for one photograph. The host could offer the camera or let me choose a picture I already have. The camera driver, the system picker and the way the phone isolates programs belong to that installation. The application needs to know what it received and how long it can use it. If the survey requires a fresh photograph, the host must say when it cannot supply one. Sending it to the surveyor takes another decision.

The current [line interface, terminal UI and GTK window](../applications/tn-app.md#open-a-window) share a Linux runner. The [portable interface](../decisions/0058-portable-host-interface.md) gives another host author an editor package and a set of expected results. An [independent headless host](../experiments/local-applications.md#portable-desktop-trial) ran the same editor and caller. The [Linux sandbox](../decisions/0060-application-sandbox.md) also isolates guest code and media decoding in separate processes. A second operating system would have to demonstrate its own confinement and trusted input path.

## Places I keep and places I visit

**Networks** opens a directory of my connections and invitations. The shortcuts below it lead to networks I use regularly. I can inspect the library invitation and save the connection before choosing whether to approach the library as Dragon or Nightingale.

A **workspace** is a local arrangement for an activity. Friday's screening might bring together a club calendar, a rental agreement, a personal playlist and a conversation with the projectionist. Each keeps its own source and authority. Saving the same recording in two places changes neither its address nor its audience.

A **community** decides whom to admit, what membership means and who can act for it. A **network** supplies a context for recognizing authorities and reaching services. A club can operate a network, hire infrastructure, or accept particular decisions from other networks. My workspace may include several such arrangements. Counting icons tells me little about how many institutions I depend on.

Consider what “join” could mean. [Inspect the library invitation](../../site/desktop/index.html?try=membership) and see what you still lack after accepting it.

| What I did | What changed | What remains to decide |
| --- | --- | --- |
| Pinned the club | I saved a shortcut locally. | Whether to contact anyone. |
| Followed Jo's list | I kept a reference and my own record of what I've seen. | Whether to check now and disclose interest to a provider. |
| Accepted an invitation | I checked and saved a network attachment. | Which identity, if any, to present for enrollment. |
| Obtained recognition | That network accepts evidence for an identity under its rules. | Circuit admission, service access and any club membership. |
| Became a club member | The club made a decision under its membership terms. | Which services honor that decision and what else they require. |
| Took responsibility for the projector | The workshop delegated a particular job to me. | Whether I can lend it on Friday and who must approve the loan. |

A community can publish a suggested workspace. I'd like to preview the applications, publications and services it recommends, keep two and discard the rest. A woodworking instructor could sell a particularly useful combination of plans, estimating tools and suppliers. Installing the arrangement should cost me no commitments to the suppliers. The first purchase deserves its own decision.

## Who is acting here?

[Switch personas at the jazz club](../../site/desktop/index.html?try=identities). Dragon listens to jazz. Nightingale performs. The same person controls both identities. The club may have good reason to recognize both and no reason to learn they belong to one person.

Each operation needs a durable answer to four questions. Which application and instance is this? Which persona has the participant chosen? Which network recognizes the credential for this operation? Whose authority is being exercised? The last question matters when [Dragon acts for the workshop](../../site/desktop/index.html?try=workshop). A loan receipt can identify Dragon and the workshop's delegation without handing over the workshop's signing key.

An application may need no identity at all to do its work. Give it only the context its authorized task requires. The participant's private list of identities belongs in the trusted chooser. A malicious page can paint a convincing imitation of the identity selector. A colored badge in a prototype proves nothing about the isolation of a future host.

Choose Nightingale at the club and then visit Workshop. Dragon still has the projector request there. Return to the club and Nightingale is waiting. Each place remembers the last persona chosen there. A change of persona opens Home and starts a fresh navigation history. Drafts, searches and follows stay with their author. Back must never lead Nightingale into Dragon's notes.

The host can remember which persona to suggest. The [signing agent](../decisions/0014-personas.md) identifies the installed executable. If one host runs six packages, the agent sees the host. The host must track which package and instance requested an operation and reconcile that choice with the agent before acting. It must never retarget a pending signature. Recheck the instance, intended subject, issuer, operation and exact input at approval. If the choice or input changes, expire the proposal and ask again.

## The browser manages resources

A recording may turn up in my history, in Jo's column, in a club playlist and behind a link a friend sends me. I'd like to see one work, two introductions and exactly which cut Jo reviewed. I'd also like to know when the reader can't establish that two references name the same thing.

The browser can combine several kinds of information.

- The issuer supplies a signed record with a type and revision. A [stable address](../decisions/0011-resource-links.md) can follow changes. An exact reference identifies a particular revision. Keeping the bytes available is a separate undertaking.
- A publisher selects, describes and links works. The publisher's description belongs to that publisher. My bookmark, annotation and reading history belong to me.
- A provider supplies evidence about acceptance, placement or delivery. An unreachable provider leaves a gap in a search. Show the gap and the last successful check.
- The host matches a type and an intended action to candidate applications. [Discovering a handler](../decisions/0012-action-execution.md) spends no allowance and executes no code.

A context menu is a small vocabulary we can teach once. **Open with** chooses a handler. **Add to** saves a reference in a collection. **Publish Version** releases a particular edition. **Send Link**, **Grant Read Access** and **Send Copy** tell me what the recipient will get. **Inspect** explains origin, history, access and cost. Some types have much better verbs. A recording deserves **Play**.

### Teach the system a verb

I can start with the invitation in Resources and choose **Edit**, or start in Publisher and ask for **Choose text**. In both directions the host has work to do. An **intent** describes the job, the kinds and number of items it accepts and the result the caller can use. A **handler** is an application that offers to do that job. Neither party needs to know the other's name.

Borrow three habits from mobile software. Match [actions and types](https://developer.android.com/guide/components/intents-filters) locally. Let the participant [pick individual items](https://developer.android.com/training/data-storage/shared/documents-files) without exposing the surrounding library. Offer the choice of a handler for this occasion or a remembered preference. I'd keep the following controls in host settings, reachable from any desktop.

| Choice | What I expect the host to remember |
| --- | --- |
| Home | Start with the sidebar on this installation. Let me change it from the host. |
| Default applications | In Personal as Dragon, edit plain text with Notes. Ask each time I send a copy. Leave Nightingale's choices alone. |
| Permissions | Show what each application may do, for which items, under which identity and for how long. Let me withdraw a local grant without losing my choice of editor. |

**Just once** chooses a handler for this request. **Remember** saves the choice for this action, type, persona and network. **Open with** lets me override it. **Always ask** clears the preference. If the selected release disappears, changes or no longer handles that type, show me the alternatives. Choosing Notes to edit a letter gives it no right to read the next one.

### Follow the invitation

1. In Publisher, Nightingale chooses **Write invitation**. The host offers compatible editors. Only the selected editor opens. Cancelling returns to Publisher with its selection intact.
2. Notes keeps the draft privately. Choosing **Save** asks to write a particular revision to Nightingale's library. The service can be running on the same machine. If it declines, the draft stays in Notes.
3. On acceptance the host can offer the saved revision back to Publisher. Publisher needs its own authorization to read it. It receives no access to Notes' drafts or storage. A second editor could open the same saved revision under the same rules.
4. Nightingale chooses the trio's recording and a picture of the hall. Show the exact references, what the audience will learn and whose name will appear. A photograph in Dragon's private library needs its own disclosure decision. Linking the two personas may itself be a cost. Let me choose a different picture.
5. Nightingale signs and submits a specific edition. **Publish Version** asks to release that edition publicly under her own name. Putting it on the club's official program takes the curator's authority. Jo may still need permission to open the recording.

The return from an editor is a result for one waiting caller. A late response after a persona switch has nowhere to go. A save the service already accepted still exists. That distinction lets me recover my work without accidentally giving it to the next person who sits down.

### One photograph, three different decisions

[Try the bridge photograph](../../site/desktop/index.html?try=sharing). The prototype calls the menu **Share**. I know who should get the picture. The host still needs to ask what should travel.

1. A link gives Jo an address. Even the title and the fact that I sent it can disclose something.
2. A read grant can allow Jo to ask the provider for this one item. He may still need permission to reach the service and find the collection. Encrypted material may also require a separate key.
3. A delivered copy is Jo's to keep. If I expose a private original to an editor and ask for a crop, review the exported rendition and its metadata before sending it. Sending an editing recipe with the original could reveal everything outside the crop.

Withdrawing permission stops a future checked read once the provider has accepted the withdrawal. Copies already delivered survive. A pending withdrawal deserves a different display from a confirmed one. A useful test of the interface is whether I can explain what Jo still has after pressing the button.

The [permissions proposal](trust-network-permissions.md) follows the picture through delivery, later updates and withdrawal. It also asks which applications could send it and which services actually received it.

Now [publish the screening note](../../site/desktop/index.html?try=publication). The announcement can disclose that the note exists. Jo may still find himself standing at the wrong end of the bridge. A link to directions is a poor invitation if the guest lacks permission to read them.

## Several applications, one job

A cabinetmaker enters the dimensions of a bookcase. One programmer supplies an estimator. Another has spent ten years getting an extra shelf out of a sheet of plywood. A lumberyard publishes a price list. A bookkeeper has an invoicing program.

They can cooperate if the estimate, cutting list and quotation are understandable outside the programs that created them. A single wrong assumption about inches, millimeters, waste or the validity of a price can eat the entire profit on the bookcase. Agreeing on the meaning of a few records may be harder and more valuable than agreeing on a widget toolkit.

A proposed application contract would let the author describe inputs, outputs, supported representations and optional requests. The runtime supplies presentation, cancellation, private working state and a way to ask for a selected resource or a service operation. The user can refuse the price lookup and finish with a price typed by hand. Preparing an order and placing it are distinct operations.

A shared result becomes a service resource through an approved write. A second application asks for that resource under its own authorization. [Application storage](../decisions/0034-sandbox-storage.md) stays private. Choosing a resource in the browser can initiate the exchange without providing access to another application's directory, wallet or uncommitted draft.

Keep the [application interface research](../research/README.md) open to competing hosts. A useful test would be two developers shipping compatible tools independently and a third replacing the desktop. The desktop vendor need never run a store, determine the ranking of suppliers or collect a fee on the lumber.

## What keeps running?

| Gesture | Local result | What may continue elsewhere |
| --- | --- | --- |
| Leave Jo's list | Show the next page. | The player keeps its own approved session. |
| Leave Music | Keep playback controls under the current page. | Delivery may still consume an allowance. |
| Stop playback | End the session and release its handles. | Pay for delivery already accepted. |
| Leave Activity | Show the selected section. | A separately authorized job continues within its budget. |
| Lock a persona | Stop new signing requests under that policy. | Prior signatures, grants and open circuits have their own rules. |
| Uninstall an editor | Remove its local execution choice. | Shared documents remain at the providers holding them. |

[Try moving the library](../../site/desktop/index.html?try=services). A useful activity monitor answers “What is my computer doing?”, “What am I buying?” and “What have I promised other people?” The same disk can hold my photographs, a cache I can discard and a contracted copy of the film the club is about to show. A button labeled **Free space** needs to know the difference.

Suppose I let a backup agent read Photographs, write encrypted copies to two named providers and spend four credits per month. Who enforces the total when both providers are ready to sell? A local display of the balance is inadequate if the agent also runs on my phone. One custodian could reserve funds, or I could assign separate allowances whose sum fits the budget. The desktop ought to tell me which arrangement I chose. The same questions apply whether the agent is a ten-line schedule or an elaborate model making purchasing decisions.

## Can I take my desk with me?

In Personal, open Access and choose **Prototype guide → Save place**. Grant Jo a read, visit the workshop and choose **Return to Personal** in the guide. Access opens again. Jo still has his grant. A bookmark describes where I left my work. It has no standing to undo a promise I made afterward. The prototype keeps one bookmark in this tab until reload.

On a new machine I'd like to restore my shortcuts, selected subscriptions, bookmarks and application preferences. I should be able to see a missing tool in its old place and choose a replacement. The new host needs its own decision about installed code, local devices and access. Verify a provider again before disclosing a query. Leave paid or irreversible work stopped until the client has reconciled any outstanding instructions.

A saved workspace could itself disclose a pen name or the existence of a private group. Offer a preview before export. Keep credentials, handles, approval history and private caches out of a shared template. [Recovering keys and authoritative history](../applications/recovery.md) is a separate, more demanding problem. A screenshot of a familiar desktop would make a particularly cruel substitute for a backup.

## What can we test?

The [participant client](../applications/tn.md) already selects contexts, opens resources and inspects service choices. The [publication guide](../applications/publications.md) exercises signed editions and private follows. [Files and Viewer](../applications/files.md) use restricted example packages. The [watchlist trials](../experiments/identity-resources.md) show a provider change with fresh authorization. These give us concrete behavior to design around.

The [click-through](../../site/desktop/index.html) asks what a person understands. It runs in one browser page, with no process isolation, signatures, real payments or network authority. Its application choices are examples built into the page. The [application platform plan](../../plans/application-platform.md) tests whether independent packages can actually replace one another. The [terminal desktop](../applications/tn-app.md#install-the-restricted-desktop-fixtures) can switch between two restricted navigation components while keeping the editor open. Shortcuts uses different button numbers from Sidebar. The host resolves the destination from the selected shortcut and keeps text input with the focused editor.

Try giving someone the desktop and a small job. “Send Jo the picture of the turnoff. Let him look at it tonight. Keep the rest of the photographs to yourself.” Then ask what they think will happen if Jo saves a copy, the storage provider changes or they leave the page.

If the answers differ from the decisions the services will enforce, we've found something worth fixing before Friday.

The [signed invitation exercise](../applications/tn-app.md#verify-the-signed-invitation) exposed two decisions that are easy to collapse into a single Publish button. Nightingale signs a selection at her IDS. Releasing that edition to public readers is a separate action. Jo can verify the announcement and still be turned away at the recording. [The activity exercise](../applications/tn-app.md#check-what-keeps-running) draws a similar line between an open view and an ongoing commitment. The player needs its approving instance to stay alive. A test provider can answer for its accepted job after that view closes.
