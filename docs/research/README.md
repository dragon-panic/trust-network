# A browser for Trust Network applications

**Research proposal · 13 December 2026** · [Documentation map](../README.md) · [Wider architecture comparison](#comparative-matrices)

The [local application plan](../../plans/local-applications.md) used the screening experiment to test a generic terminal list and local video playback. It includes a screen mockup, separate Wasm and decoder boundaries, and acceptance tests. The estimator below illustrates a later form-based application.

The [reference desktop](../trust-network-desktop.md) runs Home as an ordinary application. The [platform trial](../experiments/local-applications.md#portable-desktop-trial) covered two Homes and two editors, then repeated the editor interaction on an independent host. Start with the [pre-release host contract](../architecture/host-interface.md) and the [Linux application sandbox](../decisions/0060-application-sandbox.md) for implementation. The alternatives below remain research.

## Executive summary

**Define a small, optional contract between a WebAssembly app and its runner.** A developer writes the application once. A desktop runner, browser client or headless agent can supply a compatible host. The same package works wherever the contract is implemented. The Trust Network (TN) already has mechanisms for identifying publishers, signing releases and authorizing services. It need not prescribe an execution engine.

Start with a complete local app that imports **no system services**. The runner passes in the saved document and an event. The app returns a new document, a description of the screen and any proposed external action. The runner owns the files, presentation, permission decisions and connections. This gives a developer useful defaults without requiring them to operate a server or implement a sandbox.

Publish the app like an article. Readers can pass it along or follow and support its author. Each installation decides which releases it will run. Only optional services that consume provider resources need usage charges. The app never has to learn who contributes.

## Publish locally and send a link

The developer experience should be **Build → Publish on my network → Copy link**. No deployment account, domain, app store submission or separately configured server. The [personal node](../applications/tn-node.md) already runs a directory and an IDS. The proposal is to make sharing a public release an ordinary action on that node.

Mira sends Jo a link to her photo editor. Jo opens it in his own runner, checks the publisher and chooses **Try on this photo**. The runner obtains the signed bundle, verifies it and keeps a local copy. Once Jo has the bytes, Mira can shut her laptop. Jo can open another photo tomorrow without contacting her. If he chooses to share the release with Lee, his copy can supply the very same bytes under Mira's signature. Neither photo travels with the app.

Use a [link to an exact revision](../decisions/0011-resource-links.md) for **Share this version**. Offer **Follow updates** separately using the stable item address. Attach enough information to identify the recognition network and help locate a source. Treat suggested sources as delivery hints. A link from a stranger does not by itself establish whose signing key to trust. Report a new or unverified publisher honestly. Opening the link must neither enroll the recipient in the developer's personal network nor expose its other collections.

The first download is the hard case. A link identifies bytes. Someone reachable must have them.

| At the time Jo opens the link | What the runner can do |
| --- | --- |
| Mira's node is reachable | Fetch just the published release under her sharing policy |
| Mira is offline and a willing peer has a copy | Retrieve it from that peer and check the same signed release |
| Nobody reachable has a copy | Keep the request pending. When sharing, offer to include the bundle as an attachment through the chosen messenger |

The same constraint applies to locating the first peer. Reuse an existing connection or a network's rendezvous service where available. An unreachable device may need a relay. A community can provide this at no charge to the developer. Replication and relay use should be explicit choices with storage and bandwidth limits. Receiving an app should never silently turn the recipient into a public host.

**Current gap.** The [implemented connection method](../architecture/transport.md) uses local IPC. A cross-device link needs a reachable transport and a way to fetch just the published object. The [CAS recovery trial](../architecture/cas-swarm-walkthrough.md#paid-recovery-with-the-publisher-offline) demonstrates retrieval from provisioned peers. It does not establish that a stranger can resolve a fresh link to a personal node. [Test the handoff](experiments.md#share-a-release-from-a-personal-network) with the original publisher offline.

## What one developer ships

Imagine a cabinetmaker's estimating app. The developer supplies the calculations, editing behavior and a description of the form. The runner supplies input controls, a way to save projects and an optional connection to a supplier. The developer can close the laptop and go on vacation.

A WebAssembly component can itself be the bundle. The developer should be able to publish it as a [signed resource](../services/identity.md#what-is-signed) and have their Identity Data Service (IDS) store and serve it directly. The same abstraction should work for a photo or a film. A publisher can also arrange mirrors or use content-addressed storage (CAS). The application interface should work with any of these choices.

**Separate the size of a resource from the size of a message.** A directory listing can return a signed description of a film without transferring the film. The IDS could serve its bytes in bounded parts tied to one exact revision. A storage provider can set capacity and delivery terms. A runner can independently limit what it will load and execute. Neither decision needs a universal maximum resource size.

The [current Rust implementation](../services/identity.md#open-a-collection) limits inline values to 32 KiB. It can record a digest of larger content, but a digest alone supplies no way to retrieve the bytes. Serving a large resource directly from the IDS would require a transfer mechanism. That work belongs to resource handling and applies equally to apps and media.

### What belongs in a common profile?

| Boundary | What independent implementations should agree on | What stays local |
| --- | --- | --- |
| Release | Publisher, stable app name, exact artifact, host interface version, state format, required features and optional service requests | Packaging tool, source language, distribution and ranking |
| App and runner | Typed events, views, state transitions, effects, denial, cancellation and restart behavior | Engine, widgets, operating system, storage and scheduling |
| Runner and service | Existing TN profile, provider identity, operation, scope, evidence, price and retry rules | Which provider to trust, which persona to use and whether to approve |
| Runner assurance | Observable restrictions, failure behavior and common test cases | Process boundaries, runtime limits, audit and update practices |

The first two rows are the useful new work. An app that only calculates estimates needs no TN client inside the guest. An app requesting a live lookup needs no signing code either. The runner can use the [public SDK](../../src/lib.rs) through a trusted adapter. A TN [service profile](../protocols/service-profiles.md) matters when two participants need to agree on an external operation. A local function call does not need a circuit or a network identity.

## Open with, pick and share

The useful mobile pattern works in both directions. Select an item and ask which apps can use it. Or start in an app and ask the system for an item of a suitable type. In both cases the **runner owns the chooser**. A photo editor need never know which library, directory or device supplied the picture.

[Android intent filters](https://developer.android.com/guide/components/intents-filters) match actions and data to handlers. Its [document picker](https://developer.android.com/training/data-storage/shared/documents-files) lets the user choose across storage providers, and [temporary URI permissions](https://developer.android.com/training/secure-file-sharing) grant access to a selected file. Apple's [NSItemProvider](https://developer.apple.com/documentation/foundation/nsitemprovider) lets an item offer several representations on demand. Borrow these as separate mechanisms. A declaration that an app accepts photographs makes it a candidate in the chooser. Anyone can make that declaration.

| User action | What the runner resolves | What the chosen app receives |
| --- | --- | --- |
| Open with… | A viewer for the selected type | A read handle for one revision |
| Choose photo… | A user-selected item from eligible sources | A handle to the agreed representation, with no right to enumerate siblings |
| Edit… | A handler for a named operation with an expected result | The selected input and a way to return a proposal. Replacing the original needs separate authority |
| Share a copy… | A destination and an export format | The selected rendition. A recipient can retain it |
| Share a link… | A [stable or exact reference](../decisions/0011-resource-links.md) | An address. The recipient may need an independent [item grant](../decisions/0025-item-readers.md) and, for private data, decryption material |

Suppose Mira taps **Attach photo** while drafting a message. The composer requests one image. She picks a private original, chooses **Edit** and crops it. The editor returns a recipe. The runner renders a preview and offers a flattened image without the original metadata. Mira approves saving that rendition as a private service resource. The composer can request the saved rendition under its own authorization. Sending it to a recipient is a further decision. Passing the original plus a crop recipe would disclose everything outside the crop.

The common request needs an action, accepted input and result types, item count and intended access. A profile operation can name a specialized action such as `photography/1 · Develop`. Generic actions such as **Pick** can stay local to the runner. The caller should be able to ask for a result without naming an app. The runner can remember a preferred handler while asking for a fresh item each time.

Use temporary handles inside one instance. At an [application boundary](../decisions/0034-sandbox-storage.md) the host checks the receiving application's authority to open the selected service resource and issues its own fresh handle. A private draft stays in its originating sandbox until the participant saves it to a service. That service may be local. Closing a picker without choosing returns cancellation and discloses nothing to candidate apps. Closing a handle stops further reads but cannot erase a copy. A durable grant to a remote participant is a separate choice.

## Let an application handle a profile action

The [local action catalog](../protocols/service-profiles.md#offer-actions-locally) already answers a useful question when someone selects a record. What can I do with this? Try the following with the [participant client](../applications/tn.md).

```console
$ tn actions --schema media/photo/1
photography/1  {"Command":"Develop"}  →  ["photography/development/1"]
  inputs ["media/photo/1"]  optional ["photography/development/1"]
  photo editor and permission to store a development recipe
  external client required
```

The last line is where a local application can fit. A photographer could choose among several independently published editors. A service provider could recommend one, and a third party could supply another without changing the service profile or recompiling the client.

**Start with a separate signed application declaration.** Have the app publisher identify an exact bundle, the runner interface it needs and the actions it can handle. For each action, reference the recognized profile definition, interaction pattern and operation name. Distinguish what the bundle **offers** locally from any service operations it **requests**. Here is the relevant fragment for an offline editor, using illustrative fields.

```json
{
  "handles": [
    { "profile": "photography/1", "permission": { "Command": "Develop" } }
  ],
  "requests": []
}
```

The runner can read the input and output declarations from the selected profile. The app need not repeat them. A binding to an independently published profile should pin the definition or its accepted issuer so a matching name cannot substitute another contract. [Current profile records](../../crates/trust-protocol/src/authorization.rs) reject unknown fields. The separate declaration also lets several developers compete without asking the profile author to list them.

1. **Discover.** Match the selected schema against profiles and then actions against locally accepted declarations. The [current matcher](../../crates/trust-protocol/src/profiles.rs) uses built-in profiles. The [menu](../../applications/tn/src/actions.rs) knows its adapters in code. A local registry could supply additional handlers. Preserve [discovery without execution](../decisions/0012-action-execution.md). No candidate gets to inspect the photo while the user is choosing.
2. **Run.** After selection, give the editor read access to the chosen photo revision and, if selected, its prior recipe. It returns a proposed crop. No access to the album, signing agent or network is necessary.
3. **Commit.** The trusted host checks the proposed crop against the actual image bounds, pins the source revision and lets the user choose where to save the [linked recipe](../../applications/trust-share/src/photo.rs). Saving a signed IDS record is a separate authorized action. Another editor can open the same photo and recipe later.

The same mechanism can offer a viewer for query results or a dashboard for subscription events. The host opens an authorized subscription, checks the declared event type and passes selected events to the app. A command prepared by the app still goes to the authority responsible for accepting it. For example, a local client can compose a reservation request. It cannot reserve someone else's inventory by returning a well-formed receipt.

**The remaining interface gap is between schema matching and invocation.** The lists of required, optional and produced schemas tell the runner which actions to suggest. They do not specify the complete argument encoding, how to bind multiple items of one type, who signs a result or what a retry costs. Begin with a host adapter for the photo action. Try a second independently authored editor before generalizing the binding. Standalone apps can still open with no selected item.

## How to build an app

Use the [WebAssembly Component Model and WIT](https://component-model.bytecodealliance.org/design/wit.html) to describe the local interface. A WIT **world** names the functions a component imports and exports. The following illustrative world explores a specialized estimator. For the portable text and intent trial, use the [shared world](../../applications/guest-kit/wit-host/host.wit) and [turn rules](../architecture/host-interface.md#one-turn).

```wit
package example:local-app@0.1.0;

world estimator {
    variant event {
        open,
        edit(tuple<u32, string>),
        activate(u32),
        declined(u32),
        stock-result(tuple<u32, u32>),
    }
    variant control {
        label(string),
        field(tuple<u32, string, string>),
        button(tuple<u32, string>),
    }
    record stock-request {
        request-id: u32,
        part-number: string,
    }
    record frame {
        document: list<u8>,
        controls: list<control>,
        lookup: option<stock-request>,
    }
    export step: func(document: list<u8>, input: event) -> result<frame, string>;
}
```

**Walk through one call.** The runner opens a blank document. The app returns a field labeled “Panels” with ID 7. Mira enters 3. The runner sends `edit(7, "3")` with the last saved document. The app returns the revised document and a new total. The runner checks the response, saves it and renders the controls. A terminal can ask for a number where a phone shows a numeric field. A headless client can submit the same event without simulating a tap.

Mira then presses “Check stock.” The app proposes one part number. The host chooses a permitted supplier, shows the actual data and cost in its own trusted interface, and either returns a refusal or performs the approved query. The local request ID correlates the answer. The host generates a separate durable operation reference for any paid dispatch. Reopening the document must never repeat the purchase.

A general version would move stock lookup into an optional typed extension and define unavailable, pending and failed outcomes. Keep free-form URLs, arbitrary signed messages and unrestricted service calls out of the common interface. For a large document, compare passing a bounded working set or lending a [WIT resource](technology.md#execution-and-authority) with copying the entire document on each edit. Test drawing, media and rich editing separately. A form vocabulary may be too restrictive for them.

### What the developer kit should do

1. **Scaffold.** Supply a starter project, a pinned WIT world, generated bindings and a sample document. A Rust author can use [wit-bindgen and the wasm32-wasip2 target](https://component-model.bytecodealliance.org/language-support/building-a-simple-component/rust.html). Wasmtime provides [host binding generation](https://docs.wasmtime.dev/api/wasmtime/component/macro.bindgen.html). Inspect the actual component imports because a language runtime can introduce dependencies the author never requested.
2. **Preview.** Run against an in-memory document and simulated services. Let the author replay a refusal, timeout, interrupted save and restart without a network, keys or provider accounts.
3. **Check.** Compare the artifact's imports and exports with the declared world. Check state round-trips, supported view types, quota failures and compatibility with saved examples. Reject undeclared dependencies. A guest that imports WASI filesystem or network interfaces cannot run under the first profile.
4. **Publish.** Produce the exact artifact, release metadata and test vectors. Sign through a trusted publisher tool. The developer never has to bundle a wallet, updater, payment system or native installer.

These are proposed kit responsibilities. The repository does not yet ship this toolchain.

## What the runner must enforce

```text
   isolated worker                  trusted runner                      provider
   ┌─────────────┐          ┌───────────────────────────────┐
   │ Wasm app    │◄─────────│ document + user event        │
   │             │─────────►│ validate proposed frame       │
   │ no imports  │          │ save locally + render          │
   └─────────────┘          │ review optional stock request │
                            │ authorize one operation       │──────────► supplier
                            │ record outcome, deliver event │◄────────── receipt
                            └───────────────────────────────┘
```

* **Before launch**, verify the release and check compatibility. Require an explicit open action. A signature authenticates the publisher and bytes. It provides no evidence that the program behaves well. Refuse an unsupported required feature before exposing data.
* **During execution**, try a [Wasmtime sandbox](https://docs.wasmtime.dev/security.html) inside a disposable, OS-restricted worker. Supply no inherited files, sockets, environment secrets, clipboard, agent connection or general WASI access. Bound compilation, CPU, memory, output sizes, storage, outstanding requests and host work. The [runtime controls](technology.md#who-can-do-what) cover different costs. Validate every frame before committing anything. After a trap or invalid result, keep the last accepted document.
* **At the UI**, use host-owned controls. Treat labels and errors as untrusted text. Allow no executable markup, remote assets or app-drawn authorization prompts in the trusted area. Bind events to the current instance and view revision. Reject obsolete actions. Prevent a repeated proposal from opening an endless series of prompts.
* **At the boundary**, separate storage by publisher, application, local persona and instance. Never trust an app-supplied name to choose another document. Keep identity and signing outside the worker. The [agent recognizes the host executable](../decisions/0013-participant-signing-agent.md). The host must distinguish its guests and the [service must enforce its own grants](../decisions/0003-authorization-intent.md).
* **On upgrade**, check changes in requested authority and state format. Migrate a copy before switching. An app that gains an outbound channel can disclose old data. Require a fresh decision about granting that access to an existing document.

**Even a component with no imports can leak data if the host forwards its output.** A part number can encode information about a customer's order. Prefer a host-managed regional price table refreshed independently of any project. The local app can then price a thousand jobs without sending a single query. Reserve outbound calls for work such as checking live stock where a provider really has something to contribute.

A common interface makes incompatible behavior testable. It cannot force a dishonest runner to protect a user from its operator. A trusted local runner and an operator hosting the same component remotely have different access to plaintext. A desktop host, a browser running [transpiled components](https://github.com/bytecodealliance/jco/blob/main/docs/src/transpiling.md) and a server each need their own isolation review.

### Why start with Wasm instead of a whole web page?

[Webxdc](https://webxdc.org/docs/spec/format.html) shows how inexpensive it can be to package an entire web application. [Delta Chat's audit account](https://delta.chat/en/2023-05-22-webxdc-security) also shows the effort required to constrain a browser engine. A Wasm component with host-rendered controls makes the initial set of available operations small and explicit. The tradeoff is developer effort for interfaces that need more than those controls. Compare the same estimator against a [Webxdc-style bundle](https://webxdc.org/docs/spec/api.html) before expanding the component interface. Keep the HTML option separate so a runner supporting only the restricted profile can decline it.

## How the developer gets paid

Mira's estimating app saves her an hour on every cabinet job. She wants the developer to keep improving it, so she clicks **Support the developer** in the runner and chooses a monthly amount. She sends a copy to Jo. He uses it for free. Later he pays for a live supplier lookup because he needs confirmed stock before he quotes a job. The developer never has to know how many cabinets either person priced locally.

```text
Publisher ── signed bundle ──► IDS, mirror or friend ─────────► local runner
Supporter ── voluntary contribution ──────────────────────────► developer
App user  ── approved request and fee ────────────────────────► service provider
```

Put three actions in the trusted runner, outside the application.

* **Follow** subscribes to release announcements. A copied bundle carries the publisher's signed identity so a new user can find the author without the original catalog.
* **Support** opens a one-time or recurring contribution to a recipient identified by the publisher. Show the verified recipient, amount, frequency and cancellation terms. Keep the payment instruction with the user's chosen payment provider. The app needs neither a wallet handle nor a list of supporters. Changing the recipient requires fresh approval.
* **Use a service** shows the provider, data disclosed, billable unit and price or spending cap. Charge only for the agreed remote work. A supporter may use a different supplier. A non-supporter may buy the same service.

Stopping support ends future contributions. It leaves the app, saved work, public updates and separately purchased services alone. The runner can offer the same support action for an author publishing software, films or essays. No app-specific checkout or license database is needed.

### Who pays for delivery?

The publisher's IDS could include delivery in its hosting terms, a club could sponsor a mirror, or Jo could copy Mira's file. A charge for delivering bytes ends with delivery. The public release record binds the publisher, application name, edition, exact package digest, length and requested powers. Verify the recovered bundle against that record regardless of who provided it.

The [CAS trial](../architecture/cas-swarm-walkthrough.md#paid-recovery-with-the-publisher-offline) recovered a file with the publisher offline. The current [Archive](../services/archive.md) offers ciphertext by hash under provider terms. For a publicly shareable app, distribute the decryption information with the release or let a mirror serve the verified bundle. Keep the publisher's signing key private. Making the contents public does not confer a right to spend a host's bandwidth.

## When should the developer run a service?

If the work uses only the user's inputs and published rules, ship it. If many users need the same updated table, publish another signed data object. If an answer depends on pooled private information, a secret model or an inventory decision binding the supplier, buy just that answer remotely. Anything shipped to the user, including compiled Wasm, should be treated as inspectable. Keep secrets on the side that must retain them.

Updates are new offers of code. Show changes in authority, keep the working edition available and stage data migration on a copy. An upgrade that adds communication to an app holding years of private records merits fresh consent even if the publisher is unchanged. Price-feed expiry should leave stored estimates readable.

## First test

**Build one component and run the same bytes under two independently written hosts.** Compare document results, displayed information, denied requests and crash recovery. Then test voluntary support and one paid service call independently. [Detailed acceptance tests](experiments.md#one-component-two-runners)

The current checkout has CAS, signed resources and service examples. The shared browser, package conventions and contribution controls described here are proposals. [Current TN connections](../decisions/0023-connection-methods.md) use local IPC, so a multi-process trial on one machine cannot establish Internet deployment.

## Wider research

| Chapter | Question |
| --- | --- |
| [Nine platform investigations](platforms.md) | What does each system make fundamental, who can change it and what happened in practice? |
| [Execution, presentation, distribution and reuse inventory](technology.md) | Which existing implementations, protocols and patterns should we try, and where do their guarantees end? |
| [Six comparative application exercises](applications.md) | How would each of the nine platforms and TN handle the same six jobs? |
| [Prioritized experiments](experiments.md) | What small result would change the recommendation? |

**Method.** The platform chapters use specifications for intended semantics, implementation and release records for available mechanisms, and operator accounts for deployments and costs. A release is evidence of maintenance. A vendor case study establishes a reported use, with less evidence about renewal, margins or exit. The application designs, alternatives, cost illustrations and trial thresholds are proposals. Existing TN results link to their recorded trials. The [architecture decisions](../README.md#architectural-decisions) and current guides remain authoritative for the implementation.

## Comparative matrices

Read across a row to find the obligation a project takes on. Read down a column to see what that obligation costs. The platform names link to the evidence for both matrices.

| System | Foundational unit and coupling | Identity and authority | Execution, state and privacy | Composition and exit |
| --- | --- | --- | --- | --- |
| [Ethereum](platforms.md#ethereum-and-conventional-dapps) | Ordered chain, EVM and gas tightly coupled | Address, wallet, contract logic, allowances | Public replicated execution, local or hosted front end | Atomic calls on one chain. Wallet portable, liquidity and contract state tied to chain |
| [Holochain](platforms.md#holochain) | Agent chain plus DNA-specific validation network | Agent key, cell grants and membership | Local conductor, private entries and distributed validation | Zome calls and bridges. Changing integrity rules can require a network migration |
| [Freenet](platforms.md#freenet-the-current-architecture) | Code-addressed mergeable state | Contract rules and private delegates | Peer Wasm and browser UI, public replicas, secrets on executing peer | Contract references and messages. Code changes can change addresses and strand secrets |
| [Sandstorm](platforms.md#sandstorm) | OS-isolated grain and shell | Account, share link, roles, Powerbox | Linux host, browser client, operator sees grain state | Object-level connections. Restore compatible grains and rebuild external relationships |
| [Goblins](platforms.md#spritely-and-goblins) | Actor, reference and vat | Possession of capabilities, attenuating facets | Local or remote actors, host sees process, local turns | Promises and introductions. Persistence and locator continuity determine exit |
| [Pear](platforms.md#pear-and-hypercore) | Signed log, optional higher layers | Manifest, writer and peer keys | Local JS and replicated blocks, encrypt sensitive payloads | Streams and derived views. Take complete feeds, schemas, keys and seeds |
| [Urbit](platforms.md#urbit) | Persistent ship with common OS and network | Ship, ownership and networking keys, app policy | Local or rented event-driven computer, operator trust | Messages and subscriptions. Whole ship easier to move than a single app |
| [Solid](platforms.md#solid) | Web resources with interchangeable clients | WebID, issuer, resource policies | HTTP pods, client or service logic, provider sees clear data | Linked data across servers. URLs, shapes and permissions can bind to host |
| [Earthstar](platforms.md#earthstar-and-willow) | Replica and share, new Willow generation | Author and share secrets or scoped capabilities by generation | Offline local writes and eventual sync, protect payloads separately | Shared conventions. Retain replica and membership, test format transitions |

### Operational and economic comparison

The figures are approximate GitHub **stars on the particular linked repository** observed during research, included as a coarse indication of developer attention. These measure neither active maintainers nor people running software. Project age, repository moves, language communities and split repositories distort comparisons. For Goblins the maintainers publish implementation and demo evidence on other infrastructure. A comparable active-user series or audited provider margin series could not be established.

| Project and repository reach | What a developer or operator must learn and run | Who sustains it and who gains leverage | Interoperability and first reuse |
| --- | --- | --- | --- |
| [Geth, 51.5k](https://github.com/ethereum/go-ethereum) | Contract tools, wallet UX, RPC or full node pair | ETH fees and staking, foundation research, app fees. Builders, interfaces and liquidity providers matter | Mature RPC and ABI ecosystem. Optional settlement |
| [Holochain, 1.4k](https://github.com/holochain/holochain) | Rust HDK, conductor, bootstrap and relay infrastructure | Agents fund resources, foundation and ventures fund tools. App membership and DNA maintainers matter | Strong inside a DNA. Borrow validation split |
| [Freenet core, 3.1k](https://github.com/freenet/freenet-core) | Wasm state laws, delegates, gateways and peer capacity | Grants, donations and donated resources. Gateways and successor signers can steer use | Active alpha. Borrow private operations |
| [Sandstorm, 7.1k](https://github.com/sandstorm-org/sandstorm) | Linux, DNS, packaging and bridge adjustments | Self-hosts and community maintenance after Oasis. Default catalog and update keys have influence | Port existing web tools where feasible. Borrow chooser |
| [Goblins, two implementations](https://www.spritely.institute/goblins/) | Guile or Racket, actor debugging, persistent locators and relays | Nonprofit support and application hosts. Long-lived references favor stable operators | Protocol in development. Borrow authority discipline |
| [Hypercore, 2.9k](https://github.com/holepunchto/hypercore) | JS modules, feeds, NAT traversal and seed availability | Sponsors and peers. Release signers and reliable seeds are scarce | Mature building blocks with version coupling. Optional mirror |
| [Urbit OS, 3.6k](https://github.com/urbit/urbit) | Hoon, runtime, desk updates and pier operations | Identity economy, sponsor hierarchy and managed hosting | Integrated ship, unusual external stack. Borrow move test |
| [Community Solid Server, 614](https://github.com/CommunitySolidServer/CommunitySolidServer) | Web tooling plus RDF, identity and policy configuration | Institutional contracts and open source. Issuers and vocabulary owners shape access | HTTP reach, semantic integration cost. Optional projection |
| [Earthstar, 923](https://github.com/earthstar-project/earthstar) | Local stores, sync adapters, conflict and version testing | Grants and peer resources. Invitation and replica operators can become hubs | Small-group fit, beta transition. Trial selective replication |

**Where the differences matter.** Ethereum spends resources to agree which of two trades won. Earthstar and Freenet let people continue working before replicas agree. Holochain asks peers to validate individual histories. Goblins gives one object authority to say yes. Those are different answers to who can commit an effect. Select per operation. A catalog, a bid and the final sale may belong to three different models in the same application.

## Reference architecture

This proposal has five separable responsibilities. A reader can follow the arrows from the same user intention to two very different deployments.

```text
4  Interaction      desktop / phone / terminal / accessible view / agent
                            │ typed intent, preview, explicit decision
3  Execution        trusted app ── or ── guest → narrow host handles
                            │                 │
                      trusted client and local policy broker
                            │ public SDK, selected persona
1  TN contracts     recognition · signed records · grants · circuits
                            │ named service and versioned semantics
2  Optional work    storage · editor · mailbox · merchant · settlement
                            │ results, receipts and change notifications
5  Deployment       each box can have a different operator and location
```

### 1. Foundational protocols and existing infrastructure

Use [recognition and placement](../decisions/0005-collection-resolution.md) for a subject **in a selected network**. The Identity Resolution Service (IRS) recognizes the signing credential separately from the Identity Data Service (IDS) assigned to each collection. The IDS hosts [signed, typed resources](../decisions/0004-profile-resources.md). [Signed schema documents](../decisions/0010-portable-schemas.md) constrain structure. [Stable and exact links](../decisions/0011-resource-links.md) separate an evolving name from a particular value. An exact link still needs retained bytes.

[Authorization](../protocols/authorization.md) supplies scoped intent. Each service chooses issuers, evidence and ordering. [Withdrawal](../decisions/0007-service-revocation.md) requires delivery to each relying service and can leave some decisions pending. [Federation](../decisions/0026-scoped-federation.md) can transfer a specific recognition without transferring membership or granting access. These distinctions should survive every adapter. They rule out an “authorized everywhere” badge.

An offline standalone app can use a file. A disconnected participant needing fresh authoritative TN writes can operate a [personal network](../decisions/0015-personal-network.md). Pending edits against a remote assignment remain provisional. Treat a directory outage as a visible condition. A cached key does not silently become fresh recognition.

### 2. Optional application and service protocols

| Need | Existing starting point | Candidate additional agreement |
| --- | --- | --- |
| Find software | Signed IDS record, schema digest, relationship and exact link | Release metadata, publisher succession, supported interfaces and curator evidence |
| Compose providers | [Service profiles](../protocols/service-profiles.md), signed descriptors and [local action discovery](../decisions/0012-action-execution.md) | Operation-specific deadlines, status lookup, idempotency, price and cancellation |
| Support an author | Signed publisher records and [custodian accounting](../../services/payment/README.md) | Optional contributions, recipient changes and cancellation independent of app use |
| Buy a service | [Orders, reservations and postings](../architecture/service-composition.md) as working examples | Resource consumed, billing unit, ceiling, failure, retry and refund rules |
| Protect and move data | [Private collections](../protocols/private-collections.md), checkpoints and handoff | Application export inventory, key requirements, semantic compatibility tests and pending work |
| Collaborate or communicate | Signed editions, grants, circuits and subscriptions | Draft reconciliation, device membership, session encryption, delayed delivery and abuse policies |
| Resolve a disagreement | Signed observations and named [arbiter](../../services/arbitration/README.md) | Admissible evidence, remedy, deadline, appeal, indemnity and which custodian will act |

A new profile can introduce a vocabulary without forcing every participant to implement it. Test contracts with a second client. The current [pre-release policy](../decisions/0006-pre-release-compatibility.md) permits coordinated breaking changes. Independent developers need a supported compatibility window and conformance fixtures before they can maintain software across releases.

### 3. Execution and capability interfaces

Place the broker in an application using the [public SDK](../../src/lib.rs), consistent with the [workspace boundary](../decisions/0001-workspace.md). The existing [runner](../../services/file-inspection/README.md) decides paid file inspections. It is a service provider. A general guest host would have different duties.

Separate publisher, exact release, installed instance, participant persona and any remote delegate. A local instance can be just a private identifier. Enroll a service identity when another party needs to recognize its decisions independently. [Persona selection](../decisions/0014-personas.md) binds to a local program. If two guests run under that program the agent sees the broker. A guest must receive only its operation-specific handles. Do not pass through the broker's agent connection or an already introduced circuit. [Execution design and WIT example](technology.md#execution-and-authority)

### 4. Presentation and interaction

Expose domain actions, typed previews, receipts and errors. Render controls locally and confirm sensitive effects in an independent surface. Prefer ordinary web or native components first. Compare a restricted A2UI catalog for remote interactions. Keep specialist editors and playback paths available. An unattended agent needs a preauthorized limit and an explicit refusal path when it runs out. [Presentation options](technology.md#presentation-and-interaction)

### 5. Deployment and hosting

```text
Local only        file → importer → reviewed local journal
Hybrid            trusted device → encrypted records → storage operator
                                  → selected extract → accountant
Hosted            phone → web session → rented worker → named services
                     └→ independent approval client ──→ exact commitment
Cooperating peers draft replicas ↔ merge locally → signer → accepted edition
```

A personally owned server can fill the rented worker's role. A headless worker can use a scoped delegation instead of a phone session. A hosted editor reading plaintext must be trusted with that plaintext. When the same operator supplies the phone's code it can also change what the user sees. Separating storage from compute helps only when the operator actually loses access to a resource.

**A concrete implementation gap comes first.** The [connection decision](../decisions/0023-connection-methods.md) currently supports attachment through a shared local IPC directory. A phone, a commercial host and independent Internet peers cannot simply use that adapter across machines. Simulate distinct roles locally. For real remote operation compare an ordinary web front end to a separately specified transport adapter with pinned network identity. Document where the authenticated session terminates. No claim of WAN readiness follows from the local trials.

### Alternatives that could win

* **No general runner.** Publish ordinary clients and service profiles. If a second client and a hosted web service solve the problem with fewer support hours, keep the package broker limited to small extensions.
* **A managed personal server.** Offer an integrated shell, backups and browser sessions behind one bill. It can win for groups that value reachable services and one person responsible for repair. Require cold export, independent approval where needed and a priced exit drill.
* **Application-specific peer networks.** Choose a replication model for a garden or a media catalog that genuinely benefits from it. Compare availability, power consumption and operational burden against an inexpensive hosted copy. Reserve common settlement for parties who actually require a common ordering authority.

### Paying for a hosted service

Consider a bank connector that maintains a hosted feed and pays for upstream access. The following is a proposed use of the [existing order pattern](../architecture/service-composition.md). A local importer never needs the authority to renew the subscription.

```text
Importer       Trusted broker       User or delegate       Seller       Custodian
   │ ask for feed    │                     │                  │              │
   ├────────────────►│ fetch signed terms  │                  │              │
   │                 ├─────────────────────┼─────────────────►│              │
   │                 │◄────────────────────┼──────────────────┤              │
   │                 │ show price and term │                  │              │
   │                 ├────────────────────►│                  │              │
   │                 │◄── exact approval ──┤                  │              │
   │                 │ persist intent, reserve under stable order reference  │
   │                 ├─────────────────────┼──────────────────┼─────────────►│
   │                 │◄────────── signed reservation or refusal ─────────────┤
   │                 │ present reservation and acceptance     │              │
   │                 ├─────────────────────┼─────────────────►│              │
   │                 │◄──── feed access or status by order ───┤              │
   │◄── feed handle ─┤                     │                  │              │
```

The seller promises access for a term. The custodian reserves funds and posts only under the agreed evidence rule. A lost reply after acceptance calls for a status query. A refusal before acceptance calls for release or expiry of the hold. If the seller fails after posting, the buyer needs a defined refund or claim. The user can stop future renewal without making past imports unreadable. Changing connector companies may require new bank consent even when every ledger entry migrates perfectly.

## Economic architecture

[Mises on exchange](https://mises.org/online-book/human-action/chapter-iv-first-analysis-category-action/4-action-exchange) suggests comparing the purchase with what this person gives up. A host charging ten dollars to save an evening can be cheap. The same offer can be intolerable if the price includes disclosure of a client's books. [Hayek's knowledge problem](https://www.econlib.org/book-chapters/chapter-the-use-of-knowledge-in-society/) shows up in placement. The user knows the sensitivity, the operator knows idle capacity and a film club knows which obscure edition is worth retaining. A menu of intelligible terms lets those judgments meet. A universal “decentralization score” cannot price them.

[Coase's question about organizing transactions](https://onlinelibrary.wiley.com/doi/full/10.1111/j.1468-0335.1937.tb00002.x) cuts against excessive decomposition. If every playback requires selecting a directory, key seller, index, insurer and twenty block vendors, an integrated service can beat it on the cost of arranging the purchase alone. Let a cooperative quote one package and assume responsibility for failures. Preserve the ability to replace a supplier at renewal. [Rothbard's discussion of demonstrated preference](https://cdn.mises.org/Toward%20a%20Reconstruction%20of%20Utility%20and%20Welfare%20Economics_3.pdf#page=2) suggests watching what someone pays to keep after an export succeeds. Renewal under lock-in tells us less about the value of the next year of maintenance.

| Specialist | What people fund | Evidence and competitive pressure |
| --- | --- | --- |
| Developer or packager | Ongoing development, maintenance and specific improvements through voluntary support | Signed releases and a public explanation of what contributions fund. Every copy can lead another user back to the author |
| Host or cooperative | Capacity, availability, managed recovery and human support | Uptime record, incident response and restore drill. Quote exit assistance and data transfer up front |
| Storage, relay or seed operator | Retention term, mailbox, delivery allowance or bandwidth reservation | Sampled custody, expiry and delivery evidence. Separate possession from actual receipt |
| Aggregator, curator or recommender | Filtered catalog, sponsored placement or private ranking subscription | Disclose conflicts, export follows and permit competing indexes. Query logs have resale value even without content |
| Auditor or insurer | Scoped assessment or indemnity under named terms | Publish methodology and exposure limits. The buyer chooses whose evidence counts and can challenge it |
| Arbitrator or settlement provider | Resolution under agreed rules, custody or final posting | Name the parties bound, fees, appeal and enforcement before funds are held |

**Can supporters sustain development?** The [Krita Fund](https://fund.krita.org/about/) invites recurring contributions to maintain a freely available application. The [Blender Development Fund](https://fund.blender.org/funding-policy/) accepts individual and organizational contributions while reserving project decisions to the project.

Suppose a solo developer needs $5,000 per month. At $5 net per monthly supporter, that takes 1,000 supporters. If one user in fifty contributes, the corresponding audience is 50,000. If twenty workshops each contribute $100 net per month, the developer needs another 600 individual supporters at $5. These are illustrative assumptions. A niche tool may depend on a few businesses whose savings justify large contributions. Budget for the loss of a major sponsor. Keep third-party service costs in a separate calculation so every new installation need not increase the developer's bills.

A bundle can hide a second monopoly in the default catalog, update root, recovery operator or reputation aggregator. Offer direct installation, competing curators and independent recovery. Avoid promising that relationships are owned like files. A reader can keep an address and signed introduction. The other party remains free to decline the next message. A useful exit measure records which relationships still work, which require consent, what was forfeited and how many hours it took.

## Open research questions

| Decision level | Question and consequence |
| --- | --- |
| Potentially foundational | Can two independently governed networks preserve an application's recognizable lineage after a key dispute? Test conflicting recognition and explicit successor acceptance before proposing a common continuity primitive |
| Potentially foundational | Can existing scoped grants express the independent delegation chains real services need? If several unrelated profiles need the same missing attenuation or withdrawal semantics, consider a shared vocabulary. A local forwarding handle alone cannot settle this |
| Potentially foundational | What evidence suffices for continuity when the only authoritative writer disappears? A verified prefix cannot prove absence of a later edit. Witnesses or quorum cutoffs buy assurance at ongoing availability and coordination cost |
| Service-specific | Who can fence a scheduler, bound aggregate spending, order a group removal or accept a refund? Test at the service capable of refusing the effect. A universal consensus layer would leave physical fulfillment unresolved |
| Interoperability | Which meanings survive two independent implementations and an upgrade? Structural schema checks cannot enforce balanced books, units, attribution or retention |
| Privacy and governance | Which operators can correlate persona use, catalog queries, timing and payments? How does a participant contest a false endorsement or compromised release without a mandatory censor? |
| Economics and adoption | Will enough people support the maintainer when copies and updates circulate freely? Will an operator accept the burden of a competing app's support calls? Who funds emergency patches after the publisher leaves? |
| Defer to implementation | Exact runtime, rendering library, package mirror, database, network topology and deployment manager. Revisit only where a measured incompatibility changes a user's options |

The [experimental roadmap](experiments.md) starts with a portable component, then separates voluntary support from resource charges. The remaining trials examine specific questions about extending that model.
