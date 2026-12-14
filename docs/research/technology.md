# What to reuse for an application runner

[Report and recommendations](README.md) · [Platform evidence](platforms.md) · [Applications](applications.md) · [Experiments](experiments.md)

This is an implementation assessment as of 13 December 2026. It proposes a small profile for testing. Nothing here registers a TN service, reserves a format or changes the SDK.

## Execution and authority

**Start with the [single-component estimator](README.md#how-to-build-an-app).** The trusted runner can use the [public Rust SDK](../../src/lib.rs). Guest authors need a binding generator, the app interface and a preview host. The [Webxdc development server](https://github.com/webxdc/webxdc-dev) is a useful precedent for simulating a host API. Previewing an app cannot establish isolation in a production runner.

The importer below explores an additional feature for larger inputs. A host can lend a component a single selected resource instead of copying the entire document into every call.

A core WebAssembly module supplies linear memory, functions and imports. A component supplies typed interfaces and composition through a canonical ABI. WIT describes a world of imports and exports, including host-managed resources. WASI supplies particular system interfaces. A component need not import a filesystem, sockets, a command environment or even WASI. [WIT reference](https://component-model.bytecodealliance.org/design/wit.html) · [Component Model versions](https://component-model.bytecodealliance.org/reference/faq.html)

For example, give an importer the following **illustrative** world. The host creates one source from a file the user chose. It retains the resource and lends it for a call. The guest returns proposals. There is deliberately no commit operation.

```wit
package garden:importer@0.1.0;

interface inputs {
    resource source {
        read: func(limit: u32) -> result<list<u8>, string>;
    }
}

world importer {
    import inputs;
    use inputs.{source};
    record entry {
        external-id: string,
        minor-units: s64,
        currency: string,
    }
    export parse: func(file: borrow<source>) -> result<list<entry>, string>;
}
```

The type describes neither the maximum response nor the currency's scale. The host needs a bounded input size, read budget, EOF rule, limits during canonical lifting, duplicate detection and trusted review before posting. An owned resource transfers responsibility for its lifetime. A borrow limits the handle's use to the call. Neither prevents the guest from remembering returned bytes. An error string can contain the whole document. Keep it out of telemetry. Long-lived work needs an explicit operation and cancellation model.

### Host choices

| Environment | Practical starting point | What to measure or constrain |
| --- | --- | --- |
| Linux desktop or personal server | [Wasmtime](https://github.com/bytecodealliance/wasmtime) embedded in a Rust worker process, one store and handle table per instance | Compile time and cache size, cold RSS, memory/table growth, guest work, interruption latency, host-call cost and crash recovery |
| Browser or PWA | [jco transpilation](https://github.com/bytecodealliance/jco/blob/main/docs/src/transpiling.md) to core Wasm and JS bindings in an isolated execution context, host supplies mapped imports | Generated glue is executable. Build it from verified inputs, pin the toolchain, inspect shim imports and compare outputs with native runs |
| Embedded or tightly constrained device | [WAMR](https://github.com/wasm-micro-runtime/wasm-micro-runtime) interpreter or ahead-of-time mode, also [Wasmi](https://github.com/wasmi-labs/wasmi) as a Rust core-Wasm control | Test the exact features and memory envelope. A core module and custom adapter may be cheaper than supplying a component runtime. Account for the second ABI |
| Managed cluster | A dedicated process per trust domain, or [wasmCloud v2](https://wasmcloud.com/docs/runtime/) for an operator already managing workloads | Compare per-tenant idle cost, upgrade effort and observability with ordinary services. A host plugin gains substantial trust |
| Headless agent | Same broker as a person with a separate delegate, no interactive fallback | Bound work per task, refuse missing approvals, preserve an attributable result and expose no persona picker |

[WASI 0.3 was ratified in June 2026](https://bytecodealliance.org/articles/WASI-0.3). Async functions, futures and streams are part of the component ABI. The [jco documentation](https://github.com/bytecodealliance/jco) and [browser shim](https://github.com/bytecodealliance/jco/blob/main/packages/preview2-shim/README.md) distinguish interface versions. Start with synchronous custom WIT and test one streaming 0.3 import independently. A published standard and a successful build using a particular language, browser and runtime are separate acceptance tests. Pin [runtime releases](https://github.com/bytecodealliance/wasmtime/releases/) and bindings together.

### Who can do what

1. **Runner supervisor.** Verify release, allocate private instance state, create a disposable worker and choose an import table. Give it no inherited user directories, environment secrets, signing socket, raw circuit or general network client. Separate persistent volume, ephemeral scratch and deliberately exported documents.
2. **Broker.** Keep a host-side mapping from instance, persona, network pin, release and local policy generation to concrete operations and resources. Derive the caller from the worker connection. Never accept an app's own assertion of which window or account it represents. Invalidate handles on close, grant change or upgrade. Make re-entry and cancellation explicit.
3. **Agent and service.** The trusted client asks the agent only for supported typed actions. The service derives scope and authorizes the effect. For unattended business use a separately enrolled, narrowly granted delegate where that profile supports it. A local user's permission to parse a file offers no service authority.
4. **Operator.** Bound worker memory, CPU, processes, handles, storage and outbound traffic at the OS or tenant level. Wasmtime's [resource limiter](https://docs.wasmtime.dev/api/wasmtime/runtime/limits/trait.ResourceLimiter.html) and [fuel and epoch mechanisms](https://docs.wasmtime.dev/api/wasmtime/struct.Config.html) cover different guest costs. Count compilation, decompression, host work, result sizes, in-flight calls, blocked I/O, rendering and retries independently. Fuel is an engine-dependent scheduling tool. Meter commercial units where the resource is supplied.
5. **Failure.** A worker can be killed and its local handles dropped. An accepted remote order can survive both. Save the original intent and provider reference before dispatch. Reconcile before another attempt. Charge against one durable limit across tabs, processes and devices if a service promises a common spending cap.

[Wasmtime's isolation model](https://docs.wasmtime.dev/security.html) is one layer. A host bug, compromised account, misleading confirmation or permitted export to an overly broad destination can still cause loss. For mutually distrustful tenants compare process isolation with a VM per tenant. Formal guarantees for a kernel or component interface would still leave the broker policy, application semantics and external agreements to check.

### Local calls and remote commitments

A local handle can denote an object that eventually asks a remote service. A remote peer cannot dereference a local table index. The broker must translate a method into a versioned request to a named provider, with independent authentication, scope, deadlines, cost semantics and interpretable evidence. A service address can be public. A bearer reference belongs in protected storage. [Tahoe-LAFS's distinct capability URIs](https://tahoe-lafs.readthedocs.io/en/tahoe-lafs-1.19.0/specifications/uri.html) illustrate why giving someone verification material, access to plaintext and mutation power are three different choices.

[Cap'n Proto RPC](https://capnproto.org/rpc) can pipeline calls on promised objects. [wRPC](https://github.com/bytecodealliance/wrpc) can map component interfaces onto a transport. Neither decides whether a delayed acceptance still earns money. [wasmCloud's v2 migration guide](https://wasmcloud.com/docs/migration/) is unusually instructive. The v1 [distributed provider model](https://wasmcloud.com/docs/v1/hosts/lattice-protocols/rpc/) used NATS. The newer approach favors in-process plugins and workload-local calls, with explicit distributed messaging where needed. An interface can look the same on a local and remote host and have radically different cost, latency and failure behavior. Let the user see that difference before committing.

## Presentation and interaction

A useful portable interaction is “review these five proposed entries against ledger revision 41.” It has a stable action, typed arguments, data provenance, required rights, a preview, validation errors, a freshness condition and a result. A visual layout supplies one way to conduct it. A terminal can list changes, a screen reader can navigate labeled rows, a phone can present details one at a time and an agent can submit a proposal. None should have to simulate clicks to recover the meaning.

| Technology | What crosses the boundary | Where it fits and what it costs |
| --- | --- | --- |
| [A2UI 1.0](https://a2ui.org/specification/v1.0/schemas/) | Surfaces, data models, component catalogs, actions and negotiated capabilities | Good candidate for remote forms, including agent-generated ones. Use a closed local catalog with typed bindings, reject unknown critical fields and cap tree size. The [version table](https://a2ui.org/roadmap/) identifies 1.0 as current. Test the actual renderer subset |
| [Shopify Remote DOM](https://github.com/Shopify/remote-dom) | A remote tree and mutation messages, properties, events and callable methods | Good when developers already build interactive JS views inside a worker or frame. Each exposed component or callback expands authority. Fine-grained mutation traffic needs batching and a reconnect snapshot over a WAN |
| [Adaptive Cards](https://learn.microsoft.com/en-us/adaptive-cards/schema-explorer/adaptive-card) | Versioned JSON cards, inputs and actions with fallback behavior | Useful for a notification, receipt or simple approval request. [Host behavior](https://learn.microsoft.com/en-us/adaptive-cards/rendering-cards/implement-a-renderer) varies. A missing control must never silently change what is accepted. Rich editors and media need another view |
| HTML, CSS and browser Wasm | A web document or trusted shell plus isolated logic | Strong baseline for forms, accessibility, media and phone reach. A foreign page has its own origins, navigation, storage and network interactions. Limit [frame rights](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/iframe) and [content policy](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Content-Security-Policy/sandbox). Bind a narrow channel to the intended session |
| [Blitz](https://github.com/dioxuslabs/blitz) | A modular Rust DOM, CSS and layout stack under host control | Promising for native HTML-like previews with AccessKit. Its simple HTML frontend documents limited interaction. Evaluate the exact editing, international text, accessibility and resource-loading behavior needed |
| [Slint](https://docs.slint.dev/latest/docs/rust/slint_interpreter/) | Declarative components and callbacks, with native compilation or an interpreter | Attractive for a trusted native shell. The [web backend](https://docs.slint.dev/latest/docs/slint/guide/platforms/web/) renders to canvas and documents missing screen-reader and interpreter support. Budget a separate web path |
| [Qt Quick and QML](https://doc.qt.io/qt-6/shared-security-model.html) | Native object bindings, declarative trees and executable expressions | Mature toolkit for trusted shells. Qt assumes trusted QML and JS. Render validated data into locally authored components only |

**Protocol sketch.** A provider returns a typed preview carrying an operation reference, input revisions, proposed effects, price and expiry. A view can suggest layout and labels. The host renders the authoritative recipient, currency, upper bound and irreversible effects from verified terms in a reserved surface. A local confirmation binds the exact request. Any change invalidates it. After disconnect, fetch a fresh snapshot and reconcile the operation separately. Ignore late UI patches for an older view. An AI-generated label or remote widget cannot create authority.

The small semantic layer fails for real-time painting, text selection, timelines and accessible media controls if every gesture needs a network round trip. Keep latency-sensitive interaction and media decoding near the user. Let a specialized editor consume a versioned domain model. Standardize a few useful verbs only after two independent clients can interpret them. Test keyboard order, focus restoration, screen-reader names, localization and error recovery on actual devices.

## Release, discovery and installation

```text
publisher subject + channel ──signed release statement──► exact manifest digest
   curator + scope ──────────endorsement of digest──────► local decision
   auditor + test conditions ─report on digest──────────►      │
                                                              ▼
HTTP / local file / registry / peers ──verified bytes──► isolated staging
                                                              │
                            compatibility + consent + state trial
                                                              ▼
                                              pinned instance + data
```

* **Name and find.** Publish a versioned signed resource linking a stable application name to an exact manifest. Search a selected catalog, receive a direct link or import a file. Show the recognition network, publisher, release, tested host and provenance of any recommendation. A trusted curator for accounting may know nothing about a media codec. Allow competing lists, negative reports, correction and expiry. Keep subscriptions private where possible. An index can suppress competitors and learn interests even when all results verify.
* **Separate authority.** Pin a release authority under explicit local rules. Use [TUF](https://theupdateframework.github.io/specification/latest/) for rotating update roles, threshold decisions, version checks, expiry and consistent metadata. Persist trusted metadata across restarts. Specify how the first root is authenticated, what happens without reliable time and how to recover from root loss. A new TN signing credential must not silently replace a separately pinned package root. A publisher signature establishes attribution. It cannot show that a release is suitable for payroll.
* **Move bytes.** An [OCI artifact manifest](https://github.com/opencontainers/image-spec/blob/main/manifest.md) can describe typed blobs by digest and length. Use a local directory or HTTPS mirror first. A digest commits to bytes, not retention or a release channel. [IPFS pinning](https://docs.ipfs.tech/concepts/persistence/) or Hypercore seeding can add sources. [Public routing metadata](https://docs.ipfs.tech/concepts/privacy-and-encryption/) can disclose an interest in a package. Keep confidential state outside public distribution. Forbid implicit dependency downloads during install.
* **Describe the contract.** Include entry points, WIT world and supported versions, artifact kinds, size bounds, requested and optional imports, supported views, state schema, migration program digest and required rollback conditions. Keep voluntary support outside the app and quote resource-consuming services separately. A mutable tag or recommendation never grants an import.
* **Upgrade safely.** Download to staging with size limits, verify all dependencies, compare requested authority, test migration on a copy and compare inventories and semantic invariants. Switch code and state together. Preserve a restorable pre-upgrade pair. A rollback cannot undo an externally accepted posting. Reconcile those effects before restoring. For offline use distinguish continuing an already accepted installation from trusting new stale metadata. Publish a policy for emergencies and for owners declining future updates.

## Deployment limits

A Linux package, a signed macOS host and a mobile store listing have different distribution costs. [Apple's macOS notarization workflow](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution) concerns the distributed software. An application-level digest does not replace it. On mobile, [Apple guidelines 2.5.2 and 4.7](https://developer.apple.com/app-store/review/guidelines/) restrict downloaded functionality and specify conditions for certain mini apps, including API exposure, consent and indexing. [Google Play](https://support.google.com/googleplay/android-developer/answer/16559646?rd=3) distinguishes downloaded executable code from specific interpreted or VM contexts with indirect platform access. A Wasm label alone settles neither review. Check the concrete distribution channel, payment flow and region before relying on store acceptance.

A [PWA](https://developer.mozilla.org/en-US/docs/Web/Progressive_web_apps/Guides/Offline_and_background_operation) can cache a shell and queue drafts. Service workers have limited lifetimes and [browser storage can be evicted](https://developer.mozilla.org/en-US/docs/Web/API/Storage_API/Storage_quotas_and_eviction_criteria). Test cold offline start, transfer out of the origin and recovery after eviction. A host delivering fresh JavaScript can change tomorrow's key-handling code. For high-value actions use an independently installed verifier or a trusted client origin separate from the compute host. A phone displaying a host's own web page cannot independently attest to that host's behavior.

## Reuse inventory

Numbers are proposed dispositions for a trial. **1** adopts an existing interface or format directly. **2** wraps a library behind a narrow adapter. **3** interoperates with a separately operated service. **4** borrows a pattern. **5** avoids a specific dependency or commitment. License labels describe the linked source, with separate checks needed for the exact release, bundled dependencies, assets and redistribution channel. Maintenance evidence for the nine platforms is in the [investigations](platforms.md).

| Candidate and source | Implementation and dependency | Disposition and limit |
| --- | --- | --- |
| [WIT](https://component-model.bytecodealliance.org/design/wit.html), [Wasmtime](https://github.com/bytecodealliance/wasmtime), [license](https://github.com/bytecodealliance/wasmtime/blob/main/LICENSE) | Rust, Apache-2.0 with LLVM exception for Wasmtime, compiler and host bindings | 1 for typed local interfaces, 2 for the engine. Keep stores and handles private |
| [jco](https://github.com/bytecodealliance/jco), [WAMR](https://github.com/wasm-micro-runtime/wasm-micro-runtime) | JS/Rust Apache-2.0 and C Apache-2.0 with LLVM exception respectively | 2 for browser bindings, 4 for the constrained-device comparison until feature parity is measured |
| [wRPC](https://github.com/bytecodealliance/wrpc/blob/main/Cargo.toml), [wasmCloud](https://github.com/wasmcloud/wasmcloud) | Rust, Apache-2.0 with LLVM exception for wRPC, Apache-2.0 for wasmCloud, deployment-specific transport | 2 for remote invocation trials, 3 for cluster hosting, 5 for mandatory cluster infrastructure |
| [OCI client](https://github.com/oras-project/rust-oci-client), [manifest](https://github.com/oras-project/rust-oci-client/blob/main/Cargo.toml), [tough](https://github.com/awslabs/tough) | Rust OCI client Apache-2.0, Rust TUF client Apache-2.0 or MIT, HTTP and local metadata | 1 for existing artifact and update formats, 2 for clients. Verify supported spec versions and offline behavior |
| [A2UI](https://github.com/a2ui-project/a2ui), [Remote DOM](https://github.com/Shopify/remote-dom), [Adaptive Cards](https://github.com/microsoft/adaptivecards) | Apache-2.0 multi-renderer project, MIT JS, MIT source and npm with separate Microsoft binary terms respectively | 2 for restricted renderers, 5 for executing arbitrary view code in the trusted shell |
| [Blitz](https://github.com/dioxuslabs/blitz), [Slint terms](https://slint.dev/pricing), [Qt terms](https://www.qt.io/development/open-source-lgpl-obligations) | Rust MIT/Apache with component exceptions, Slint license options including GPL and commercial terms, Qt C++ module-specific LGPL/GPL or commercial terms | 4 until accessibility, packaging and licensing are tested on the selected targets |
| [Automerge](https://github.com/automerge/automerge), [conflict semantics](https://automerge.org/docs/reference/documents/conflicts/) | MIT Rust and JS, storage and network adapters via [Repo](https://automerge.org/docs/tutorial/network-sync/) | 2 for collaborative drafts. Simultaneous scalar writes need inspection. Avoid merging exclusive allocations |
| [OpenMLS](https://github.com/openmls/openmls), [MLS architecture](https://www.rfc-editor.org/rfc/rfc9750.html) | MIT Rust with cryptography provider and persistent group state | 2 for a separate messaging profile. Delivery, device identity and recovery remain application work |
| [Geth](https://github.com/ethereum/go-ethereum) | Go, library LGPL-3.0 and commands GPL-3.0, consensus client for an independent node | 3 through [RPC](https://ethereum.org/developers/docs/apis/json-rpc/), 5 for base ledger dependency |
| [Holochain](https://github.com/holochain/holochain) | Rust conductor, CAL-1.0, Lair and compatible zomes | 4 for validation separation, 3 for existing hApps. Review autonomy obligations before embedding |
| [Freenet](https://github.com/freenet/freenet-core), [licensing](https://raw.githubusercontent.com/freenet/freenet-core/main/LICENSE.md) | Rust node AGPL, stdlib LGPL, Wasm contracts and delegates | 4 for private delegates, 3 for an experimental public board via node API |
| [Sandstorm](https://github.com/sandstorm-org/sandstorm), [license](https://github.com/sandstorm-org/sandstorm/blob/master/LICENSE) | Linux, C++/Cap'n Proto and JS shell, Apache-2.0 plus third-party notices | 4 for object-sized grants, 3 for existing SPK hosting |
| [Goblins repository move](https://gitlab.com/spritely/guile-goblins), [manual](https://files.spritely.institute/docs/guile-goblins/latest/) | Guile Scheme, Apache-2.0, Fibers and version-sensitive OCapN | 4 for facets and eventual sends. Avoid freezing the current wire version |
| [Hypercore](https://github.com/holepunchto/hypercore), [Autobase](https://github.com/holepunchto/autobase) | MIT Hypercore, JS ecosystem with peer networking and persistent drives | 2 for a separately packaged replication adapter, 5 for implicit update trust |
| [Urbit](https://github.com/urbit/urbit) | MIT OS repository, Hoon, separate runtime and identity machinery | 4 for cold moves, 5 for an obligatory OS or scarce identity |
| [Community Solid Server](https://github.com/CommunitySolidServer/CommunitySolidServer) | MIT TypeScript on Node with configurable auth and storage | 3 for an HTTP projection with pinned profile and access mechanism |
| [Earthstar](https://github.com/earthstar-project/earthstar), [Willow](https://willowprotocol.org/specs/index.html) | LGPL-3.0 main Earthstar repository, separate beta and Rust implementation tracks | 4 for selective reconciliation. Recheck beta package terms and wire coverage before embedding |

[Trace these choices through six applications](applications.md)
