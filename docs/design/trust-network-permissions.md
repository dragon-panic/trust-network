---
title: What can this application do?
date: 2026-12-22
status: proposal
tags: [trust-network, applications, permissions, services, disclosure]
---

# What can this application do?

*Companion to [The Trust Internet](trust-network-design.md) and [A desktop of your own](trust-network-desktop.md). See the [master plan](../../plans/permissions-master.md) and [proposed host decision](../decisions/0072-application-permissions.md).*

I spent the afternoon writing a letter. Did my editor talk to anyone?

On the [reference desktop](../decisions/0087-application-builds.md), Notes runs in a sandbox. The native host can tell which editor proposed a save. The signing agent sees the host. The storage service sees a request under the selected identity. Each one can answer a different part of my question.

I'd like to be able to ask that question after I finish the letter. I don't want to spend the afternoon answering it.

Suppose the editor saved three drafts here, sent the finished letter to my own Identity Data Service (IDS) and asked a spelling service about a word. Which word? Did it send the sentence? Did it send the entire letter? I might be happy to pay for a good dictionary and rather particular about who reads my mail.

A network monitor like Little Snitch gives me a useful place to start. The Application Host can go further. It knows which application asked, which of my identities it was using, what I selected and what it proposed to do. It can refuse the spelling lookup before a single word leaves the machine. It can let me keep the editor.

## A quiet desk

I'd put **Permissions** in the trusted host menu, available even if my chosen Home won't start. Pick an application and see something like this.

~~~text
Reader 1.0.0                         Dragon · Personal

May read publications you choose and remember your place.
Ask before exporting a copy. Background refresh blocked.

Active now       No live subscriptions
Last 30 days     12 refreshes · 1 blocked request

Services contacted                 Last use
  Personal IDS                     Today
  Valley Public Directory          Today
  River Archive                    Friday

Inspect permissions    Review activity    Block network access
~~~

Choose Valley and ask the inverse question. Which of my applications have spoken to this operator? What did I disclose? Which can do it again? Show distinct verified service identities together only when we have grounds to associate them. A familiar display name earns no trust.

There are four useful views of the same relationship.

| Question | What the host can show |
| --- | --- |
| **Could** this release do it? | Its signed requests and the operations the installed host could perform for them. Show missing features and provider choices still open. |
| **May** it do it here? | The local decision for this persona, network, resource and set of terms. Show what still needs approval or a provider's decision. |
| **Has** it done it? | Attempts, refusals, actual contacts, disclosures and outcomes, with the evidence for each. |
| **What's still running?** | Live subscriptions, playback, background work, continuing charges and unresolved instructions. Say who can stop each one. |

Do the same for a resource. From a photograph I want to reach the people who received a copy, the grants still in force and the applications allowed to open it. From a person I want to find the photographs. Keep unknown recipients and gaps in the record visible. Publishing to the world supplies no guest list.

Include purely local capabilities. An application might keep private drafts, open a picker, ask another application to edit a photograph or play a saved recording. **Run Offline** should leave authorized local work available. Show which functions need a connection and what a saved copy can tell me about its age.

## What the application declares

The [portable host contract](../architecture/host-interface.md) already distinguishes required and optional features, actions offered to other applications and permission at use. The [Notes declaration](../../applications/fixtures/notes.json) offers to create and edit text and makes the `text` feature optional. The [runtime](../../crates/trust-app-runtime/src/lib.rs) checks both reading and saving against that feature. Today's [Permissions dialog](../../runtime/tn-app/src/desktop/dispatch.rs) can show the last library request in the current context. The rest of this design is proposed.

Extend the signed manifest to say which operations the release may request. An editor could offer to edit a selected document, request a read of that revision and optionally request a conditional save. Listing every document in the collection would be a separate request. A calculator can require none of them. Inspect the declaration without launching the program.

Three parties contribute different information.

1. **The publisher** declares runtime operations, any service operations the application explicitly requests, resource kinds and limits on scope. Distinguish required support from optional features. Declare a particular provider if the application really requires one. Offering to handle a type of document conveys no authority to obtain one.
2. **The host** describes what its implementation of each operation may need. A selected recording might play locally or require resolution, a key service and several suppliers. Show these alternatives before use. Check the actual steps, including discovery, against that description as the choices become known.
3. **The participant** chooses providers, items, identities, duration and acceptable terms. A profile can have competing providers. A publisher can't silently make its favorite supplier mine.

Use the [service's own versioned vocabulary](../protocols/service-profiles.md). For example, `collection/1` distinguishes the command `PublishEdition`, the query `GetEdition` and the subscription `EditionPublished`. The subscription exposes events of type `collection/release/1`. Inspect the scope, cursor, deliveries and last event separately from the decision to subscribe. A subscriber gets no general view of the provider's journal.

The manifest bounds what the application may ask for. The host's description bounds how it can carry out the request. An undeclared request fails quietly and appears as a refusal. A guest gets no raw connection simply because it named a service. A required feature the host lacks prevents launch. Refusing an optional feature should leave the rest useful.

### Let the service enforce its own permissions

Start with **Observe**. I want it to show my activity and follow new entries. The host can give it two operations on a reference to my activity collection. The host keeps the connection and credentials, chooses the verified IDS and controls which other services and helpers the guest can reach. The IDS checks the caller's rights when it handles each operation. We can try this without intercepting or decoding channel messages in a second permission layer.

The important question is **who does the IDS think is calling?** If the host uses my owner connection, the IDS sees me. If it uses a delegate shared with my editor, the IDS can honor the editor's grants too. Today's [IDS permission check](../../services/identity/src/collections/access.rs) accepts the owner or any matching live grant. Opening a fresh connection under the same identity doesn't narrow those rights.

In the [IDS trial](../../plans/ids-collections.md#scope-a-grant-to-an-application), try a dedicated delegate for Observe with [two collection grants](../protocols/authorization.md#delegate-access-to-identity-resources) on the assigned IDS. The host binds the approved release to that delegate. The IDS authenticates the delegate and has no independent evidence of which release is running. The [agent reader request](../../src/agent/reader.rs) lets me authorize listing, following or both. With separate grants I can withdraw either right independently. Keep the owner's key and decryption authority separate. Give me this account of the proposed arrangement before I enable it.

| What Observe can do | Who enforces the limit |
| --- | --- |
| Request pages of my activity records | The host binds the activity collection. The IDS checks the delegate's `List` grant, which also permits reading the collection definition. |
| Follow changes | The IDS checks `CollectionChanged` on each poll. I can withdraw it and leave page access intact. |
| Read the contents of sealed records | A trusted reader needs separate key access. The host decides what plaintext reaches Observe. |
| Cannot send edits | The host offers no write operation. The delegate has no submission grant. An owner signature is independently required for every record. |

Once the IDS accepts both withdrawals, it refuses subsequent requests that depended on those grants. Blocking Observe locally stops its use of the host and delivery of pending replies. Earlier copies remain. If I want to review a filtered snapshot without any contact with the IDS, I can still choose the offline viewer.

**The IDS refused the request** and **the request never left this machine** are different promises. A refused request can reveal a target. Public queries may require no private grant at all. Keep the interface narrow enough to prevent unwanted contact. Where a service can't express a limit, show the gap and withhold the unsupported capability. Consider inspecting messages only for a demonstrated gap that remains after trying the service permissions and the host interface.

### Give each circuit only what the caller needs

I'd like to open Observe and Notes as Dragon without enrolling two more identities. I own both collections. Observe needs to follow my activity. Notes needs to save one letter. Under the [restricted circuit contract](../decisions/0075-profile-capabilities.md), the IDS can recognize me on both circuits and enforce a different set of capabilities on each.

| What I open | What I allow through that session |
| --- | --- |
| Observe on my laptop | Display a local view and receive input for that view |
| Observe's connection to my IDS | List the activity collection and receive its change notices |
| The editor's connection to the same IDS | Read and submit revisions of the selected letter |

The application runtime itself offers a local service profile. I can inspect a request to open a file, start a job or contact a service in the same terms I use to inspect an IDS request. The host knows which release is running. It resolves *this letter* to an actual item and asks for only the capabilities the manifest and my rules allow. The service checks that limit alongside its own rules on every use. Opening a local view can stay entirely on this machine.

If I let Notes read a second letter, the host needs a new authorization for that item. If I block Observe, the host closes its session and stops it opening another. I still own my activity. For a separately enrolled reader, I can also withdraw its grant at the IDS. The [implementation plan](../../plans/profile-capabilities.md) compares these choices before extending the model to other services.

### When a release changes

At upgrade, show the difference in ordinary language. **Notes now wants to send selected text to a spelling service.** Let me install without that optional access. Review expansions in the host's implementation too. If playback acquires a new recipient, leaving Viewer untouched hasn't preserved the old arrangement.

The same comparison helps me shop for an editor. One can crop the photograph I select on this machine. Another needs my entire library and a connection to its publisher. The first developer has done extra work to ask for less. The host can make that difference visible before I buy.

## Teach the host once

Borrow the short installation review and the decision in context from phone applications. Borrow the choice of **Once**, **This session** and **From now on** from agent harnesses. Installation is a good time to decline optional background work. The first time I choose a film is a better time to decide who may deliver it.

~~~text
Reader wants Friday at the Gallery from River Archive.
River will learn which recording you requested as Dragon.
Delivery is free.

Allow once
Allow for this session
Always allow free retrieval from River Archive
Always allow free retrieval from any Archive I select
Deny once
Block this provider for Reader
Customize rule…
~~~

The host writes the question from the actual selection and terms. Show the narrowest choice first. One decision can cover the bounded work of playing this film. Another thousand blocks under the same terms need no further conversation. A different recipient, a charge or continuing delivery after I leave may change the bargain.

An ordinary answer creates a rule I can inspect and edit. A pattern is a way of choosing which facts can vary. For example, keep the application, persona, network, operation, selected recording and zero price fixed. Vary the supplier over the approved providers of one profile version. Show the resulting sentence before saving it.

| Match | Examples of choices |
| --- | --- |
| Caller | Exact release, applications by a verified publisher, any admitted application |
| Context | This persona on this network, foreground only, this session, until Friday |
| Destination | One verified service, selected providers of an exact profile version, no network contact |
| Operation | One runtime effect, a named command, query or subscription, a reviewed set of operations |
| Resource | This revision, this item including later revisions, selected items, one collection |
| Terms | Free only, a price ceiling, an independently enforced allowance |
| [Trust requirements](#what-am-i-trusting) | Local processing only, a review of this release by an auditor I recognize, insurance covering this job |

Use explicit wildcards over these fields. An omitted fact or an unknown price cannot satisfy a restriction. Match identities and typed operations, never fragments of friendly names. Show which future providers or applications a broad choice admits. Keep the reviewed operation set fixed across updates. Carry forward applicable blocks. Review fresh authority before extending an allow to changed behavior.

I'd start with a simple order. Enforce the sandbox, declaration and live resource boundaries first. Among matching local rules **Block** wins, then **Ask**, then **Allow**. To make an exception to a block, edit its scope. With no applicable rule, ask at the next deliberate action. Background work that needs a decision waits or fails quietly. Show **Why?** on both allowed and refused actions, with the deciding rule, its scope and the uses it covered. Let me preview which retained decisions a change would have affected.

Recheck before dispatch and before delivering a result. Changing persona, replacing an instance or withdrawing permission can invalidate an outstanding approval. A one-use decision expires with the request. A standing rule permitting purchase proposals still leaves the [exact order approval](../decisions/0064-parts-orders.md), signing policy and supplier's decision in place. A monthly spending limit shared by two devices needs someone who can enforce the total.

## What am I trusting?

I'd happily pay River Archive to keep ten thousand encrypted photographs. Would I send River a readable copy of one of them to restore a faded face?

Give me **Inspect Trust** on the proposed operation. The first question is what I want to be true. Even for the storage job alone, the answers differ.

| What I want | What I'm relying on |
| --- | --- |
| River can't see the picture | Where encryption happens, who can obtain the key and what the application can disclose through other operations |
| I can detect a substituted picture | A trusted reference to the original and the check my reader actually performs |
| I can open it next year | Someone keeping the bytes available and my ability to recover the key |
| Nobody learns when I look at it | What the participants in retrieval can observe, retain and associate with me |
| I can collect compensation if River loses it | The agreement, evidence of loss, ability to pay and means of settling a dispute |

Expand the first row. Do I accept the mathematical assumptions behind the algorithm? Is the algorithm appropriate here? Who reviewed the particular library my editor uses? Which build did I install? Do I trust the host to keep the editor inside its sandbox, the operating system to enforce that boundary and the hardware underneath it? A perfectly good implementation can encrypt a photograph just after the editor sent the original elsewhere.

### What am I trusting the application to do?

Suppose two applications both say **End-to-end encrypted**. One hands my host an edit to a selected note. The host checks the edit and seals the record. The other hands my host a sealed instruction for a service that will do whatever the instruction says. I want to know who chose the instruction and who could check it before it left.

Show the level of control for each operation in **Inspect Trust**. These examples assume I trust the host and its sandbox.

| Level of control | What the host enforces | What I still trust the application to do |
| --- | --- | --- |
| **Local snapshot only** | The activity viewer gets a filtered local copy and display controls. It has no service calls, other application calls or persistent output. | Display the history honestly. The trusted host chooses what to include and handles synchronization separately. |
| **Checked operation and fields** | The host constructs a revision of the selected note, checks the allowed fields and seals it for the approved collection. | Put the intended text in the note. A valid text field can still carry anything the editor knows. |
| **Fixed destination and operation, opaque content** | The host can submit a sealed value to one IDS collection and enforce visible constraints such as size. | Choose the right contents and encryption recipients. The host can't confirm the inner schema or who has the keys. |
| **Arbitrary instruction to a service** | The host can limit the service, traffic and duration. The application and service decide what the sealed message means. | Choose every action the service will accept under the available authority, including any further disclosures. |

Derive the description from the actual host interface and the fields the application controls. A service can call its general-purpose command `Save` and accept arbitrary instructions in plain text too. Treat that ability as a separate permission. If my rule requires a checked edit, refuse a path that can only establish the destination. Show the same limits when I allow every declared operation. In the history, report **Sent an opaque instruction to River** when that's all the host observed.

### Bind an IDS write to one collection

Suppose Notes may edit my letter in **Personal notes**. My medical records live at the same IDS. Even if my signing agent and the IDS would let me change both, this instance of Notes gets a reference to the selected letter. Its proposed call is `revise(letter, text)`. There is no collection argument. For an application allowed to create items throughout Personal notes, give it a reference to that collection with a `create(text)` operation.

The host binds each reference to the live instance, pinned network, subject, collection ID and allowed operation. For an edit it also binds the item and expected revision. The host derives the address, checks the assignment and permitted provider, constructs the record, obtains the owner's signature and dispatches [`Submit`](../../crates/trust-client/src/resources.rs#L117). The [IDS checks the submission](../../services/identity/src/collections.rs#L359) independently. Give a delegate `Submit` for one item when that's sufficient. Collection-wide `SubmitAny` also allows delivery of owner-signed replacements and removals. It cannot express an append-only grant. Keep that distinction visible until the [contribution model](../decisions/0073-ids-contributions.md) is available.

For [private collections](../protocols/private-collections.md), the collection address is visible outside the sealed value. The outer schema is `tn/private/1`. An inner type such as `tn/activity/1` identifies the contents. It cannot select or authorize the collection. If a rule requires a particular inner type, a trusted component must construct or validate that value before sealing it. A collection restriction alone says where the host can write. It says nothing about what a cooperating recipient might do with the bytes.

### What belongs in the protocol

I'd standardize how to describe these dependencies and exchange evidence. Each participant decides how much confidence to place in them. Two customers can agree on every fact in River's offer and choose differently.

Start with the operation in a [versioned service profile](../protocols/service-profiles.md). Let the profile name properties callers can ask about and the evidence they can request. Use [signed claims](trust-network-design.md#claims-and-agreements) for the particulars of an offer. Two operators implementing the same profile may run different software, hire different subcontractors and make different promises.

For each property, identify **who claims what, about which operation and deployment, under what conditions and for how long**. Include the relevant software releases, downstream services, evidence and accepted terms by reference. A processor might promise to delete its working copy overnight. Does that promise cover the company taking its hourly backups?

Keep the sources distinct. The host can report a restriction it enforced locally. I can independently check a returned object. A laboratory can attest to a build it examined. The operator can agree to compensate me. Each answers a different question. My sandbox ends at my machine. Running the same sandbox at River gives River controls over its programs. I still need grounds for believing which controls River applied to my job.

Let me follow an attestation back to its issuer. A reproducible build can connect a reviewed source release to a binary. What evidence connects that binary to the machine handling my photograph? If a hardware vendor vouches for a measurement, show what was measured, when and why my policy recognizes that vendor. Leave gaps visible.

### Let the participant set the level

~~~text
Restore bridge photograph · River

Who can read the original?       River's processor and operator
Software review                  Valley Lab reviewed version 3
Version running at River         Unknown
Working copy                     River agrees to delete within 24 hours
Backup retention                 Unknown

Your rule for private photographs requires local processing.
Sending the original is blocked.

Inspect evidence    Find alternatives
~~~

Use labels such as **Locally controlled**, **Independently verifiable**, **Attested**, **Contractual**, **At the operator's discretion** and **Unknown** wherever they apply. Several can apply at once. A single trust score for River would hide the distinction between checking a picture today and getting it back next year.

I might adopt a photographic society's list of auditors, use a professional association's insurance requirements for client work and make my own exceptions. Show whose recommendation decided a match. Let me compare policies, inspect changes and replace the people whose judgment I rely on. Their recommendations can narrow an existing permission. They can't grant one.

Recheck the evidence a rule requires before relying on it. If the processor upgrades beyond the reviewed release or the auditor withdraws its claim, the old review can still explain yesterday's decision. It no longer qualifies today's job for automatic approval.

**Find alternatives** should compare offers for the same result against my requirements and budget. Perhaps a local editor can restore the face in five minutes. River can do it in ten seconds for a penny and a copy of the photograph. Now I know the price.

## Who can act in my name?

I'd like to start from **Dragon → Applications** and see which programs can ask to act as Dragon. From Notes I'd like to see which of those powers it can use through this host. If I decide to stop Notes signing letters, I'd rather find out *before* pressing the button whether I'm about to disable every other editor on the machine.

Today [tn-agent](../applications/signing-agent.md) recognizes the installed executable. In a desktop session that's `tn-app`. Notes and Quill can look identical from the agent terminal. The host knows which signed package is running, who called it and which item I selected. The agent knows which executable asked, which key it controls and what the exact statement says. The IDS knows whether it accepted the write.

Give these decisions a common place in **Permissions**. For each one show who checks it, what the rule covers, whether it still requires a question and where I can change it. Here is one possible answer for **May Notes save this letter?**

| Check | Decision | Where I can change it |
| --- | --- | --- |
| Notes release | May propose a revision to the selected letter | Inspect or replace the release |
| Application Host | Allow revisions to this item in Personal for this session | Edit the Notes rule |
| Persona | Dragon selected for `tn-app` | Change the host's binding in the agent |
| Agent policy | Allow the host to request a `personal/note/1` record in the notes collection. Confirm each signature. | Review the agent's rule for the executable |
| Personal IDS | Acceptance depends on the current revision and service policy | Inspect the result after submission |

The same model covers a native program talking directly to the agent. Show the verified executable and its available agent operations. Mark subsequent service activity as outside the agent's view. A client can obtain a signed circuit introduction and never send it. Once connected, it can send several requests without asking the agent again.

### One action, several decisions

Consider [saving an edit](../../runtime/tn-app/src/desktop/work.rs). I allow Notes to propose the revision and then decline to sign it.

~~~text
Save letter · Notes via tn-app · Dragon
  Host           Allowed this edit once
  Personal IDS   Checked the collection and read the previous revision
  Agent          Record signature denied
  Host           No revised letter submitted
~~~

If I block the save in the host first, none of those lookups should occur for that save. If I sign and the reply from the IDS goes missing, show **Signed · submission outcome unknown**. An agent approval alone establishes neither delivery of the signature to the host nor acceptance of the revision.

Apply **Could**, **May**, **Has** and **Active** to agent operations too. Include introductions, record signatures, access to private values and reader changes. Keep a live persona handle distinct from a remembered choice of persona. Remembering Dragon answers *who*. It leaves the decision about signing this letter open.

An agent rule can authorize several programs' requests through the same host. Every necessary check must pass. A wildcard in the host can't expand the agent's [typed policy](../../runtime/tn-agent/src/policy.rs). A portable record carries no network or destination, so only the host can enforce a restriction on where it submits that record. If the agent needs a field it can't verify, the rule can't authorize the request.

Offer the same rule editor at the agent. For example, I might allow a calendar program to request introductions to a named provider, ask before each introduction elsewhere and block one provider entirely. Apply these choices within the executable's configured permissions. Use **Once**, **This session** and **From now on** where the agent permits remembering that decision. Show which programs a pattern would affect before saving it.

Ask each question where the answer matters. I can let the host remember routine edits and still inspect the exact signature in the trusted agent terminal. If the agent requires confirmation, **Always allow** in the host must say that confirmation remains. Keep any decision to change the agent's own requirements with the operator. The host can report **Agent denied signature**. Only the trusted agent controls need to explain whether I declined or a rule prevented the request.

### Stop the right thing

| My intent | Effect |
| --- | --- |
| Block Notes from saving | The host refuses new saves by that release. Quill remains usable. |
| End this persona session | Close the selected handle. Show other work using that connection before closing it. |
| Remove Dragon's binding to `tn-app` | Invalidate the program's existing handles and remove remembered access. An interactive program may ask again. |
| Block the executable in agent policy | Refuse future agent requests from that program once the policy takes effect. Show all affected guests. |
| Lock the agent | End agent sessions and stop new signatures. Existing signatures, open circuits and service grants have their own lifetimes. |

Keep the agent's [required decision log](../applications/signing-agent.md#backup-and-recovery) separate from optional host activity. Clearing Reader's history doesn't clear the agent's audit record. The operator can inspect related decisions through trusted controls. Asking the agent to sign gives the caller no directory of my identities, activity feed or reusable identifier for connecting my activities across providers.

## Losing a phone

I want to cross one phone off a list and carry on working from the laptop. What had to be true yesterday for that to work today?

If the orchard service can distinguish the phone’s credential and I gave it a separate grant, I can withdraw that grant. Show me which services have acknowledged the change, which sessions may still work and what remains uncertain. The phone may still hold yesterday’s records.

If I [copied the same signing key](../applications/signing-agent.md#back-up-one-software-signing-key) onto both machines, a signature alone cannot tell the service which one signed. I may have to replace the credential everywhere it is recognized, including on the laptop. Tell me that when I enroll the phone, while I still have a choice.

When I [recover my records](../applications/recovery.md), let me choose the work that belongs on the replacement. Restoring a shortcut to payroll should never be enough to open the books.

## One activity history across programs

I saved a letter in Notes this morning. This afternoon I corrected the address with `tn put`. From the letter I want to see both revisions. From the IDS I want to see both clients. And if I ask what Notes did, it deserves no credit for my spelling correction.

Use one vocabulary for local events across [tn](../../runtime/tn/src/edit.rs), [tn-app](../../runtime/tn-app/src/desktop/work.rs), [tn-agent](../../runtime/tn-agent/src/main.rs) and other participating clients. Give the trusted command line and desktop the same way to inspect the facts available to them. Each program contributes what it can observe.

| Question | Example event | Who can report it? |
| --- | --- | --- |
| **Action** · What started the work? | Save a revision of the selected letter | The client or host that received the instruction |
| **Permission** · Who decided? | The host allowed one edit. The agent independently approved a record signature. | Each decision maker for its own decision |
| **Trust** · What did the decision rely on? | The client checked the selected IDS against the network's signed assignment. | The verifier, with a reference to the evidence it used |
| **Access** · What crossed a boundary? | The editor received the previous text. The client sent a revised record to the IDS. | The host handing over the text and the client sending the request |
| **Outcome** · What came of it? | The IDS acknowledged the expected revision. | The client that checked the reply |

One save may produce all five kinds of event. Collapse them into a single action until I ask for details. A local read from a cache can disclose text to an editor without contacting a provider. A refusal to sign can follow a successful lookup. Both facts belong in the account.

Give each event a source and a local identity. Link it to its action, the step that caused it and the particular attempt where known. Count service contacts at dispatch and confirmed changes by the evidence of acceptance. If a second program later verifies the same revision, show a new check and one accepted revision. If two observations might concern the same request and there's no reliable link, leave them separate. A clock is a poor witness to which of two editors saved first.

An entry in the agent's audit belongs to the agent. An application can report receiving a signature. It can't write an approval on the agent's behalf. Keep the original evidence with its owner and assemble the history locally within the operator's access. With the network disconnected and the agent locked, show only records still authorized and available locally. Say which sources are unavailable.

## Follow one refresh

Reader's [refresh operation](../../runtime/tn-app/src/desktop/publications/reader.rs) is a good reason to look beneath the button. I follow a publication privately. I ask for the latest edition through Valley.

~~~text
Refresh Friday Club
  Personal IDS       Opened private follow
  Valley Directory   Asked about the publication address
  River Archive      Retrieved the public selection
  Personal IDS       Updated the private follow
~~~

This example assumes a streamed selection and a successful update. Opening the list fetches none of the works it names. Valley can learn my interest even when it has nothing new to report. If I block Valley, stop before the lookup. If Valley times out, ask before trying an unapproved alternative. The first request may already have arrived.

Keep the parent action and the actual caller for each step. When Publisher asks Notes to write an invitation, Notes owns its save. Publisher needs independent permission to read the result. Show the whole chain without letting either application inspect the other's history. Identify work the host initiated itself. Distinguish observed contacts from subcontractors a provider says it employs.

Count a refusal before dispatch separately from a service refusal. A request may have escaped before the reply was lost. Keep **Outcome unknown** until matching evidence settles it. A cheap stock query can reveal the part I'm buying. A thousand encrypted blocks might reveal less than that one question.

### When the phone wakes

Suppose I want to hear when the rehearsal moves. I might let a messenger signal that something changed, let Reader check the club’s feed and let the phone display the new address on its lock screen. I might also want the first two and keep the address private. The messenger can learn when to reach me even if it never sees the announcement.

A signal is a reason to check. It supplies neither permission to fetch the post nor evidence of what the club decided. On waking, check the current rule before making contact. Let me stop future checks and see what the host will do if a signal comes late, arrives twice or never comes at all. The [installed Reader](../applications/tn-app.md#publish-and-read-an-edition) currently waits for a manual refresh.

## Name what changes hands

I send Jo a photograph of the bridge. Later I notice the coordinates of my house in the original. What exactly did I send him?

**Send Link** reveals an address and possibly our association. **Grant Read Access** lets Jo request the item under stated conditions. **Send Copy** gives him the rendition I chose. Offer to remove the metadata and preview the actual outgoing copy. A crop recipe with the original can disclose everything outside the crop.

The important moment might come without a photograph crossing the wire. Jo already has encrypted blocks. Today I give him the key. Tomorrow I can use another key for a new version. He can still read yesterday's picture with the material he kept.

I'd retire **Share** and **Unshare** as final decisions. Give the participant a verb, an object and the party or channel affected.

| Control | What changes | What can remain |
| --- | --- | --- |
| **Publish Version** | Release this exact version at the selected public address. | Referenced works keep their own access rules. |
| **Unpublish Version** | Suspend the current release there after checking that it is still this version. | Other publications, mirrors, disclosed keys and downloaded copies. |
| **Start Sending Updates** / **Stop Sending Updates** | Begin or end this outgoing arrangement for this recipient. | Earlier deliveries, work already dispatched and other arrangements. |
| **Start Receiving Updates** / **Stop Receiving Updates** | Start or stop the selected incoming stream or local refresh schedule. | Saved editions and any remote registration still awaiting cancellation. |
| **Withdraw Read Access** | Ask each relying service to stop honoring this grant for future checked reads. | Independent grants, earlier decisions and copies already obtained. |
| **Block Application** | Prevent further local use through this host and end dependent local access. | Accepted orders, remote jobs and activity on other installations. |
| **Delete My Copy** | Remove the named local copy. | Other copies and any continuing right to retrieve it. |
| **Request Deletion** | Send a request to the recipient, where supported. | The recipient controls its copies. Record any reply in its own words. |

Only offer a control where there is a mechanism to carry it out. A [private follow](../decisions/0046-publications.md) can be a bookmark I refresh myself. There may be nobody to unsubscribe from. Use **Save Follow**, **Refresh** and **Remove Follow** in that case. For a live stream, stop local delivery immediately and show any provider cancellation separately. Stopping receipt here says nothing about what another machine is sending.

Saving an edition, disclosing its placement, retaining its encrypted blocks and [releasing it publicly](../decisions/0067-publication-release-recovery.md) are separate decisions. The current suspension operation names a stable address and previous sequence. If version 4 replaced version 3 while I was looking at the screen, refuse to unpublish 3 and show me 4. A [mirror](../decisions/0047-public-mirrors.md) may still have a valid older observation. Even after it expires someone can keep a historical copy.

## What can I still do about Jo's picture?

~~~text
Bridge photograph · Jo

Version 1                 Delivery acknowledged by Jo's client
Version 2                 Sent, no acknowledgment
Future updates            Stopped here
Read grant                Hill Storage confirmed withdrawal
Deletion request          Jo confirmed deletion on December 23

View evidence             View original terms
~~~

Delivery tells me what reached a client. It can't tell me whether Jo looked at it, forwarded it or printed it for his kitchen. A missing acknowledgment leaves me uncertain. [Withdrawal](../decisions/0007-service-revocation.md) takes effect at each service according to its decision. If another service is unreachable, show it as pending.

There is still a great deal we can arrange once a readable copy leaves our hands. A photograph processor might promise to use it for one job, exclude it from training, destroy the original within a day and acknowledge the request. Another might offer a discount for retaining it. Show the terms before sending and keep the accepted agreement beside the disclosure. An audit, a bond or a reputation can give the promise weight. A signed acknowledgment establishes who made the statement. It cannot establish that every copy has disappeared.

## Activity is a private identity resource

My laptop recorded a visit to Valley on Monday. My phone asked Valley for the same publication on Tuesday. I'd like to see both visits on Wednesday even if I've replaced Reader. I can keep the history with my identity and choose where to host it, just as I choose where to keep a private calendar.

For durable history, assume the [proposed IDS collection capabilities](../../plans/ids-collections.md) in [ADR 0073](../decisions/0073-ids-contributions.md). The activity capability in the SDK understands observations and prepares summaries. The IDS accepts contributions, enforces the collection's terms and supplies history and change notices. The viewer explains what happened. This requires no separate Activity Service.

### Who can contribute?

Give each installation a scoped right to submit new records to one private collection. A thin client can deliver Tuesday's observations without the authority to read Monday's, revise either day or choose when to discard them. The phone can sign its account of what happened. My trusted signer signs the exact IDS record containing that account. The IDS checks both the collection identity's signature and the caller's permission to submit it. Filing the phone's account under my name says I chose to keep it. I may still disagree with it.

Use a versioned activity schema such as `tn/activity/1` **inside** the encrypted value. Keep event details, links between actions and private indexes there. The IDS can enforce visible limits on a batch without knowing whether it describes a photograph or a payment. [Private storage](../protocols/private-collections.md#what-remains-visible) still reveals metadata such as when a device contributes and how much it sends.

Keep a separate collection for each participating persona and network. Before I select an identity, observations belong to this installation. Logging in as Nightingale shouldn't quietly file my morning as Dragon under her name. If I choose to combine two histories for comparison, do it in a local view.

### What happens on a train?

The phone can keep a bounded queue while disconnected. Show **Awaiting owner signature**, **Ready to send**, **Outcome unknown** and **Accepted by my IDS** separately. A lost reply calls for checking the same signed batch under its [original operation ID](../decisions/0074-command-idempotency.md). Three attempts may appear in the history. They should add one batch to the collection. If the provider can no longer establish what happened, show that uncertainty. Never put an expired batch back into the collection as new activity just because the phone came online.

Suppose the phone's Tuesday visit reaches the IDS on Friday, after the laptop has summarized Tuesday. Show **Observed Tuesday** and **Accepted Friday**. The [collection order](../decisions/0073-ids-contributions.md#order-within-a-collection) tells us the phone's visit arrived after the summary's cutoff. Count it separately until a replacement includes it. A device clock alone can't tell us whether the visit made it into that total.

An installation can host its own IDS or send sealed batches to a selected provider. A trusted client synchronizes an authorized snapshot and follows changes. Opening the review uses what is already available locally. If the last refresh was Monday, say so. On a thin client with no local copy, offer a separate retrieval before opening the viewer. Publishing activity about every upload of activity would keep the phone busy all the way to Chicago. Account for synchronization separately without feeding its own traffic back into the queue.

### What do I want to remember?

| My choice | What I can ask later |
| --- | --- |
| Session only | Which services did Notes use this afternoon? Nothing goes to an activity collection. |
| Keep 30 days of detail | Which revision did I send Jo last Tuesday? Show the evidence if retained. |
| Keep daily totals for a year | What did delivery cost me in March? Individual recordings may be unknown. |
| Retain selected encrypted segments with an Archive | Can I still retrieve the original detail, under which agreement and at what cost? |

An authorized client with the right keys calculates the totals and identifies the exact range they cover. The IDS can retire that range after accepting the replacement under my chosen policy. The review should label an estimate, an incomplete day and a day with no activity differently. If a device reports a late charge, show it once alongside the summary until the next calculation includes it.

## Who gets to keep the history?

The operator already trusts this host with the letter. Keeping a searchable account of ten years of correspondence is a separate decision. Keep policy local. Give ordinary applications, Home and unrelated services no access to history. A guest receives its own operation result. A separately authorized viewer can work with a filtered snapshot in an isolated instance without network, inter-application calls or persistent output. Keep inspection available in the trusted host. Omit history from portable preferences.

Start with bounded local observation. Let me choose whether to keep a collection, its provider and retention terms. Leave out the words of the letter, credentials, keys and payloads. **Clear This Device** removes the selected local history. **Retire History** asks the IDS to retire a range under the agreement. Show pending uploads, other devices, summaries, backups and Archive commitments separately. Preserve mandatory agent audit, outstanding instructions, receipts needed for recovery and active rules. Say what remains and why.

An editor with permission to read letters and send arbitrary text to a service can combine the two. Flag that combination. Where practical, keep the original behind a scoped reference and let the host send a reviewed rendition. An operation log alone cannot tell us how a program used every word it saw.

Finally, put a date and a boundary on the answer to my first question. **No service contacts observed for Notes on this installation since Monday** is useful if the host covered every route available to Notes during that time. If observation began after lunch, say so.
