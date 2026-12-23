# Application permissions and disclosures

Proposed on 2026-12-22. Local trials through phase 10 concluded on 2026-12-23. See the [participant feedback](#participant-feedback-on-2026-12-23) and [current guide](../docs/applications/tn-app.md#inspect-this-session). [Design](../docs/trust-network-permissions.md) · [Proposed ADR 0072](../docs/decisions/0072-application-permissions.md) · [Host contract](../docs/architecture/host-interface.md)

## Implementation order

Start with the [master plan](permissions-master.md) for fresh-session instructions, the [phase sequence](permissions-master.md#implementation-order) and the current handoff. This plan covers the participant's activity review, signed declarations and controls.

### Dependency on IDS collections

Use today's revisioned collections through phase 6. Use bounded session observations in phase 2 and disposable records for the permission trials. The [IDS plan](ids-collections.md) adds contributions in phase 7, [pages and notices](ids-collections.md#phase-8-read-and-follow-contributions) for Observe in phase 8, then retention in phase 9. Keep Archive optional. The participant software owns the activity schema, summaries and review.

## Phase 2. Observe a save

**Make the system useful to someone who never changes a permission.** At the end of an afternoon I want to know which applications spoke to whom, what left my machine, what I paid, what's still running and where the host lost sight of the work. I should be able to answer those questions even if I approved everything.

Start with a review I can open when I'm curious. Keep existing permissions, refusals, confirmations, agent audit and recovery behavior intact. Opening the review adds no prompts or background lookups. Reading an available snapshot must work offline. Synchronizing with a provider is a separate action with its own authority and costs.

### Follow one letter

Edit a letter in Notes, then change the same item with `tn put`. Use [one activity model](../docs/trust-network-permissions.md#one-activity-history-across-programs) from the first exercise. Start with the human action and expand it to see evidence. For example, if the service reply never arrived and the host observed dispatch, it might show the following.

~~~text
Notes · Save letter                       Outcome unknown
  Personal IDS     Checked the previous revision
  tn-agent         Returned a verified record signature
  Personal IDS     Submission sent, no reply observed
  Recovery         Check the existing submission
~~~

### One event model for participant programs

The local exercise passed on 2026-12-22. See [the decision](../docs/decisions/0077-local-activity.md), [session review](../docs/applications/tn-app.md#inspect-this-session) and [offline checks](../tests/application-runtime/README.md#compare-the-session-review-with-independent-evidence). The [SDK](../crates/trust-client/src/activity.rs) derives the profile from the typed recipient. It uses a source, random session and sequence for event identity. The [review tests](../crates/trust-client/src/activity/review.rs) import an observation twice, reject conflicting IDs and report unknown details as gaps. A full session drops its oldest evidence. A failed optional writer leaves a gap when a report can still be returned. A completely lost report has no recovery source.

- [x] Define a versioned local event with a common header and typed details for action, permission, trust, access and outcome. Include source, source-local event ID and sequence, observation time, action and parent IDs, attempt where relevant, and the known network and subject. Distinguish the reporting program, verified caller, host-attributed guest and remote recipient. Make missing context explicit for startup, refusal and unknown peers.
- [x] Use stable operation names and structured fields. Record scope, rule or reason for a decision, the claim or property checked and evidence used for trust, direction and data category for access, and the observed result or uncertainty. Use exact profile, operation and event schema where applicable. Preserve unknown variants as coverage gaps. Redact at the source before recording, including on errors. Exclude command lines, paths, document bodies, keys, handles and raw errors.
- [x] Provide one opt-in observation interface through the [SDK](../src/lib.rs). Let each trusted caller supply an observer for its own actions. Carry context explicitly through [resolution](../crates/trust-client/src/routing.rs), [IDS operations](../crates/trust-client/src/resources.rs) and [agent requests](../src/agent.rs). Record an attempted call separately from confirmed dispatch. Instrument a shared step once. Leave rendering and persistence to callers. Preserve [tn's SDK-only boundary](../docs/decisions/0008-participant-client.md).
- [x] Link replies to requests on the actual connection. Map the agent's own redacted decisions into the common vocabulary under its existing access rules. Where no reliable cross-process link exists, keep separate observations. If needed, test an agent-issued local reference returned with a reply. It conveys no authority and never travels to a provider. Neither timing nor a caller-supplied ID proves an agent decision.
- [x] Share one encoder, decoder and set of examples for the local events. Test the same grouping, filtering and counting rules in both clients. For the first trial use a bounded session buffer in the desktop and a command-scoped capture in `tn`. Compare them offline in the test harness without changing ordinary CLI output. Use the test harness to compare captures across restarts. Durable cross-device history follows in phase 8.
- [x] Interrupt each writer separately. A failed optional recording leaves a visible coverage gap without changing a service result. A failed mandatory [agent audit](../tools/tn-agent/src/main.rs) withholds the reply. A failed pending-write journal must still prevent dispatch of the new record. No fallback writer may weaken these guarantees.

### Exercise the same write through both clients

The [Friday trial](../tests/application-runtime/notes.py) confirmed revision 2 in Notes and revision 3 from the CLI with separate signatures, exact digests and a watch cursor. Host refusal, agent refusal and journal failure produced zero submissions. The [SDK reply loss](../tests/acceptance/tn/notes/retry.rs) recovered one accepted revision after two sends. The interrupted desktop recovered by reading. The new session knows only its own inspection. [Roundtrip](../tests/application-runtime/roundtrip.py) checks attribution and persona isolation in the simulated library. The review belongs to the host and has no guest interface.

- [x] Start in [the library](../applications/tn-app/src/desktop/library.rs), [dispatch](../applications/tn-app/src/desktop/dispatch.rs) and [the real notes adapter](../applications/tn-app/src/desktop/work.rs). Follow list, invoke, read, save, return and reconciliation. Mark where each can disclose information, including collection resolution before a read. Identify the narrowest point that knows the actual service and operation before sending.
- [x] Follow [tn put](../applications/tn/src/edit.rs) and [tn get](../applications/tn/src/records.rs) for the same note. Compare the phase 0 request list with observed lookups, circuit limits and actual operations. Preserve the two clients' different approvals and lookup sequences. Link desktop recovery to the existing journal entry. Do not invent an equivalent pending write for the CLI.
- [x] Expand one `tn get` into the parent's agent and IRS requests, the child's IDS read, local output and cleanup. Mark the lookup closed before the child starts. Show a refused read and an output failure separately. A successful write to stdout cannot establish who received a redirected copy.
- [x] Derive two views from those records. Permissions → By application → Notes shows attempts and outcomes. Selecting a service shows its callers. Attribute Resources' listing separately. Show missing coverage, session start and truncation. Label simulated operations and local draft changes. Never infer a service call from a button or configured provider.
- [x] Extend [roundtrip](../tests/application-runtime/roundtrip.py) and [notes](../tests/application-runtime/notes.py). Compare counters or independent provider observations with displayed activity. First complete a successful save. Then interrupt a real save after acceptance. Check that the history contains no letter text, credentials or transferable handles.
- [x] Trace [persona signing](../src/agent.rs) inside the same save action. First refuse in the host before the save begins. Then allow an edit and refuse the record signature in the agent. Account for the collection checks and prior read before signing. In both cases verify zero submissions. Distinguish losing a reply from losing the host after acceptance. A pending journal entry alone leaves dispatch uncertain.
- [x] Repeat [both phase 1 failures](command-retries.md#first-exercise) with recording enabled and disabled. For a lost reply show two submissions of the same instruction and one accepted revision. For host loss show a submission and a recovery read. Count the agent's signature separately. Compare the evidence with the provider and show unknowns where a session capture is missing.

**Exit check.** Two successful edits yield two accepted revisions attributed to the correct callers. Reading them back, importing the same observation twice or reconciling a submission adds no accepted revision. A denied read has zero dispatches for that read. An interrupted save stays unresolved across restart until checked. The new session identifies recovered work without inventing earlier activity. Neither replacement Home nor another principal can browse the original history.

### Show a session across applications

Coverage is bounded to the [listed adapters](../docs/applications/tn-app.md#inspect-this-session). Verified cold, warm and independent playbacks reported 1,048,576, 0 and 1,048,576 supplier bytes against the market journal. The simulated order desk reported 1, 2, 0, 2 and 49 credits for the five verified decisions. A local outbox write cannot establish collection by the desk. The [service subscription](../features/services/authorization.feature) remains a separate service exercise. No background poll starts from the review.

- [x] Group observed calls by the action that caused them. Let me start from an application, a service or a resource and reach the same evidence. Keep separate totals for human actions, attempts, distinct recipients and confirmed charges. A retry can add a contact without adding a purchase.
- [x] Show **Active now** separately from past use. Include the responsible party, last observation and unresolved work. Distinguish **Stopped here** from **Provider confirmed cancellation**. Label a stale status when offline.
- [x] Keep a coverage list for each adapter, including setup, discovery, helpers, caches, retries and host-initiated work. Distinguish **Local**, **Attempted**, **Sent**, **Acknowledged** and **Unknown** using the strongest evidence available. Show service identities separately when the operator behind them is unknown.

| Exercise | What the review must explain |
| --- | --- |
| [Reader](../tests/application-runtime/reader_services.py) | Expand a refresh into opening a private follow, disclosing an address, fetching any blocks and updating the follow. Compare a historical read. A saved follow creates no live subscription. |
| [Panels](../tests/application-runtime/orders.py) | Distinguish a local calculation from a stock query, reservation and purchase. Show which fields left, the supplier and actual charges. Lose a reply and reconcile without counting twice. Label the simulated desk. |
| [Files and Viewer](../tests/application-runtime/files.py) | Attribute the picker, caller, authorization and delivery independently. Compare a cache hit and a second player. Collapse block traffic into one playback action with expandable supplier counts and charges. |
| [Activity](../tests/application-runtime/activity_check.py) | Leave a view, stop a local session and disconnect a job provider. Show what is still running and what has become unknown. |
| [Service subscriptions](../features/services/authorization.feature) | Use the collection example to distinguish authority to subscribe, a live subscription, delivered public events and withdrawal on an open circuit. Mark this as a service exercise until the host observes a real stream. |

**Exit check.** Compare the review with independent service fixtures and a run without the review. Opening it adds zero service requests, agent prompts or state changes at providers. Each observed contact appears under its actual caller. A missing observation produces a visible gap. A local calculation and an unobserved operation must look different.

### Bring the signing agent into the same review

The [agent audit projection](../src/agent/observations.rs) preserves the decision time, operation, rule and authenticated executable class where known. It cannot attribute a signature to a specific guest or reconstruct the resource from a redacted audit line. The manager's [current policy view](../docs/applications/signing-agent.md) reports eligibility separately. [Independent SDK checks](../tests/architecture/consumer/src/observations.rs) use concurrent editor labels under a single host executable. Real guest process bindings remain a phase 6 test.

- [x] Define common decision fields for the host and agent. Include the deciding authority, verified caller, scope, lifetime, reason, confirmation requirement and observed outcome. Keep a host-reported guest separate from the executable the agent authenticated. Include native clients. Start from [agent policy](../tools/tn-agent/src/policy.rs), [bindings](../tools/tn-agent/src/personas.rs) and the existing manager's `tn app show` view.
- [x] Show what the current host may request under its selected persona. Start with notes and circuit introductions, then cover private values, reader changes, orders and publication. Distinguish supported, configured, currently available, denied and unknown. Use a trusted agent or manager view for cross-program inspection. If the desktop needs a new status request, restrict it to the verified peer and current session. Never grant it manager rights or enumerate other personas.
- [x] Run concurrent requests from two editors under the same host. Verify what the review can attribute to each guest when the agent sees only the executable. Do not assume a request fingerprint exists for persona signing. Leave ambiguous agent entries unlinked.
- [x] Extend [independent client checks](../tests/architecture/agent.py) and [persona scenarios](../features/applications/personas.feature). Sign an introduction without sending it. Exercise an operation on an open circuit without another signature. Explain the different limits of host and agent observation.

**Exit check.** Distinguish the authenticated host from the guest it reports. A signed introduction alone never appears as a confirmed contact. Show which sources are available and how much of each attempt can be reconstructed. Use this review to evaluate [application grants](ids-collections.md#phase-3-compare-owner-and-delegate-access).

## Phases 3–5. Compare authority in the review

- [x] Inspect today's [signed declaration](../applications/tn-app/src/desktop/sandbox.rs) without launching the guest. Show what the release offers, the features it needs, what the host supports and what requires a fresh decision. Map known [runtime effects](../crates/trust-app-runtime/src/lib.rs) to possible agent and [service operations](../docs/protocols/service-profiles.md). Label broad features as broad. Keep possible recipients out of the list of actual contacts.
- [x] Put **Could**, **May**, **Has** and **Active** side by side. For a selected operation show which authority can answer each question, including relevant grants, roles, scope and expiry where known. Never infer a present permission from past success.

The [package checks](../tests/application-runtime/releases.py) compare operation scope, host support, required decisions and possible calls. The [Notes check](../tests/application-runtime/notes.py) opens [Last text request](../docs/applications/tn-app.md#inspect-this-session) after a denial, one-use read, remembered or session rule and block. An earlier successful delivery must stay outside the later denial. The view uses the exact release, session and action. Repeating the read with and without inspection produced the same agent audit. Owner access at the IDS is checked on use. The view never queries current grants.

### Try Observe with existing IDS grants

Use the [application grant trial in the IDS plan](ids-collections.md#scope-a-grant-to-an-application) to explain [what Observe can do](../docs/trust-network-permissions.md#let-the-service-enforce-its-own-permissions). Start with disposable private records under `ids/2`. This can precede the new contribution model and the live viewer.

- [x] In phase 3 show the admitted release, owner, caller presented to the IDS and effective grants. Add the [restricted owner](ids-collections.md#limit-a-circuit-under-the-owners-identity) in phase 4. In phase 5 show the limit agreed on each real circuit separately from the actor's underlying authority. Keep local application labels out of the grant.
- [x] Show how to stop updates while keeping page access. Distinguish a combined reader grant from two independently revocable grants. Show key access, local blocking and provider-confirmed withdrawal separately.
- [x] Compare what the SDK sent, what the provider allowed and what the host delivered. Include an unwanted target that the guest interface cannot select, a request the provider refused after contact and a late reply after local blocking. Keep the offline snapshot exercise independent.

The [shared opening trial](profile-capabilities.md#decision-on-the-shared-opening) adds C and records who saw each identifier. The [local A/B comparison](ids-collections.md#local-comparison-on-2026-12-22) records host disclosure, service decisions and the separate effect of each withdrawal.

**Decision after the trial.** For each restriction name the enforcing party, evidence and remaining exposure. If a grant is too broad, try a smaller host operation or a narrower service permission. Keep unsupported actions unavailable. Revisit channel inspection only for a specific remaining gap and identify what inspecting the message could establish.

## Phase 6. Enforce the signed declaration

Exercise the [shared launch contract](profile-capabilities.md#use-the-same-launch-contract-across-hosts) with a CLI command, desktop guest and agent task. In each permission review, distinguish what the launcher used during setup from what the running instance can still do.

Implement this alongside [the local runtime profile](profile-capabilities.md#phase-6-profile-the-runtime-and-signing-agent). Have the manifest request operations from that profile and from the services the guest needs. Resolve them to concrete capabilities at use. Keep the host's local checks and the service's checks visible independently.

- [x] Use the operation inventory from the review to split the broad text feature into reading selected text, creating text and revising text. Keep listing a collection and returning a reference separate. Distinguish offers, required support, optional support and requested authority.
- [x] Specify a versioned declaration and validation cases in the [guest kit](../applications/guest-kit/) and host contract. For each effect document allowed resource scopes, agent operations and possible service dependencies, including helper and discovery calls. Map the IDS query `Read` and command `Submit` using [the profile registry](../crates/trust-protocol/src/profiles.rs). Show which calls may need a circuit introduction and which need a record signature. Verify actual paths against service observations. Mark other features as coarse until covered.
- [x] Update [admission](../crates/trust-app-runtime/src/admission.rs), host inspection, worker enforcement, [reviewed packages](../applications/guest-kit/releases.md), independent host and compatibility cases together under [ADR 0006](../docs/decisions/0006-pre-release-compatibility.md). Change WIT only if the guest interface changes. Inspect before launch. Check a validated proposal and each resolved operation before it can disclose anything.
- [x] Add a read-only test editor. Try a save, an undeclared list, an invalid scope, a substituted provider and a stale token. Distinguish an unknown declaration from a known optional operation the installation lacks.
- [x] Exercise a [collection-bound edit](../docs/trust-network-permissions.md#bind-an-ids-write-to-one-collection) with two writable private collections under the same subject, provider and outer schema. Give the editor access to one. Keep the circuit in the host. Verify a valid edit, then try a foreign item reference, a replacement record, a helper call and a retry after a persona change. Check that no unauthorized lookup, signature or submission occurs. Reject a reply for the other collection before guest delivery.
- [x] Compare host-sealed edits, guest-sealed bytes and a service accepting arbitrary instructions. A checked-edit rule must refuse both opaque paths before dispatch. A separate opaque-value permission may allow bytes only at the bound IDS target. Verify that it cannot authorize the general-purpose command. Treat a host update that hands control of formerly checked fields to the guest as a permission expansion.

**Exit check.** Both hosts agree on support and refusal. The read-only editor can keep a draft. Its undeclared save produces a visible refusal with zero prompts, signatures or service submissions. Updating either the editor or its host adapter shows additional recipients or requests before use.

## Phase 8. Review activity across devices

Build Observe on the [ordered log from phase 7](ids-collections.md#phase-7-order-and-append-contributions) and [phase 8 queries and notices](ids-collections.md#phase-8-read-and-follow-contributions). Use a known month of data that fits in the collection. Stop visibly at capacity. Leave retirement and physical reclamation to phase 9.

### Contribute from a laptop and a thin client

- [x] Define a versioned private activity value and independent examples for `tn/activity/1`. Put source observations, action links and evidence references inside sealed batches. Scope source IDs to the collection and writer. Preserve the distinction between the reporting device, program and observed party. Never copy raw agent audit, portable credentials or local handles into an upload.
- [x] Make durable history optional. Select a local or hosted IDS and one private collection per subject and pinned network. Keep unassigned activity local. Demonstrate a phone preparing observations and delivering a record signed by the owner's trusted signer. The phone needs no owner key, reader grant or keys for other devices' batches. Refuse a phone signature alone. Distinguish awaiting signature from awaiting delivery.
- [x] Give each retry its own observation while preserving the [command identity](../docs/decisions/0074-command-idempotency.md). Correlate accepted effects by verified evidence. Local event IDs and action IDs cannot authorize a command or substitute for its retry identity.
- [x] Bound the offline queue. Persist exact submitted batches until resolved within the configured limits. Surface overflow, expired authority, unavailable keys, quota refusal and lost receipts. Never silently migrate pending activity to a new persona, grant or provider. Record synchronization health separately, with no recursive submissions or subscription feedback.
- [x] In a disposable trial run the same event sequence with session-only recording, a local IDS and two authorized devices using a remote IDS. Compare the original actions and charges. Account separately for traffic and costs introduced by recording. Test a disconnected device with no queue space and loss of the activity provider during a successful save.

### Review the available history offline

- [x] Provide the trusted CLI and desktop with a common offline review of authorized local sources. Query by time, application, persona, resource, provider, operation or decision. Preserve source ownership and visibility limits. Test simultaneous writers, restarts, duplicate and out-of-order events, partial writes and unavailable sources. Rebuilding the view must never sign, submit or contact a service.
- [x] Synchronize authorized snapshots and notices outside the review. Verify provenance, handle a stale cursor and limit the protected cache to permitted records. Show the last confirmed cutoff and missing sources. Test Observe against a filtered snapshot without network, agent, persistent output or application calls. Home and ordinary guests receive no inventory.
- [x] Extend [the invitation story](../tests/application-runtime/combined.py). Send a link, grant Jo a read, deliver a copy, withdraw the grant and play the saved copy offline. Distinguish what each installation can establish. Never tell the publisher Jo received or opened a file based solely on his grant.
- [x] Offer a quiet summary for the available interval. Show first-seen recipients, readable disclosures, confirmed charges by unit, continuing subscriptions and unresolved requests. Compare changes in permissions, terms and evidence only when both versions are available. Distinguish a change in coverage from a change in behavior.
- [x] Replay a fixed month of ordinary activity with known counts, a retry, an expired review, a newly observed provider and a gap. Follow each summary entry to a concrete action and its evidence. Repeat with session-only retention. Keep any earlier period visibly unavailable.

**Exit check.** Disconnect after a laptop and a phone have contributed. Inspect the same actions, recipients and charges from both installations with zero outbound calls. Replay the [interrupted save](command-retries.md#first-exercise) in this history. Count the accepted edit once, even after repeated synchronization. A session-only installation can still review its current activity.

### Evidence from the device trial

Run [the contribution scenarios](../features/services/contributions.feature) with `~/.local/bin/tn-ipc-test spec features/services/contributions.feature` and [the invitation story](../tests/application-runtime/combined.py) with `~/.local/bin/tn-ipc-test apps story` after [building both sets of programs](../tests/sandbox/README.md#check-local-applications).

The [device trial](../tests/acceptance/contributions/devices.rs) discards the encrypted answer to a signed edit, checks what the notes provider committed and retries the original instruction. A simulated parts desk signs a separate decision for 49 credits. Each run checks for two submissions of the same proposal, one accepted revision and one charge.

All six contribution scenarios passed in the offline run on 2026-12-22. The device trial measured these bytes in one run. Credentials, signed messages and their encoded lengths vary between runs.

| Recording choice | Save bytes | Additional recording bytes | Accepted batches | Available after disconnecting |
| --- | ---: | ---: | ---: | --- |
| Session only | 34,311 | 0 | 0 | Current observations in memory |
| Laptop IDS | 34,303 | 396,118 | 1 | A protected copy covering both actions |
| Hosted IDS | 34,349 | 668,574 | 2 | Independent laptop and phone copies at the same confirmed cutoff |

Both durable runs stop the activity provider while the notes provider accepts the edit. A second enqueue must fail explicitly while the first fills the queue. The owner signer checks each device's signed observation and saves the sealed batch before returning it. The producer retries the same ciphertext after losing its local receipt. A separate authorized reader verifies both signatures and the IDS receipt, repeats the pages and saves the review copy. Each producer lacks read authority. The lab keeps the signer, producers and reader in one test process with separate credentials. The hosted IDS runs in a separate home and process over local FIFOs.

The counters measure framed bytes at the directory and IDS processes. The save includes checking the committed record and retrying. The additional bytes include setup, the directory lookup during the outage, repeated delivery, permission checks and repeated reads. The lab charged zero credits for recording. It omits the cost of transporting requests to the owner signer and distributing review copies between physical devices.

The [filtered reader trial](../tests/acceptance/contributions/readers.rs) compares one station's pages with the owner's full history. An older reading from another station advances the owner's feed while Jo's cutoff stays put. The invitation story compares CLI and desktop reviews after stopping both agents and the operator. The publisher can establish the grant and withdrawal. Jo's installation has separate evidence of delivery and playback.

The [interval checks](../crates/trust-client/src/activity/offline/tests.rs) cover permission and evidence changes, order terms, missing periods, device changes and the last observed local subscription state. [Orders](../tests/application-runtime/orders.py) uses a signed instruction and distinguishes a queued price from a confirmed charge.

## Phase 9. Explain retained history

Use the [IDS retention and handoff tests](ids-collections.md#phase-9-retain-compact-and-move-history) to exercise Observe with incomplete history.

- [x] Provide a per-resource and per-recipient view. Distinguish clearing a local copy, retiring an IDS range and ending an Archive agreement. Show remaining copies and unresolved operations. Keep mandatory audit, pending writes, live grants and private drafts independent.
- [x] Have a trusted client with explicit authority summarize a fixed range in [collection commit order](ids-collections.md#establish-one-order-per-collection) and submit the result before retiring detail. Test a crash on either side of acceptance. Deliver Tuesday's phone activity on Friday after Tuesday's summary. Show both dates and count the visit once before and after replacing the summary. Preserve provenance and gaps when only daily totals remain.
- [x] Reconcile a stale cursor after compaction and provider change. Compare the same month before and after retiring detail. Identify days with individual records, totals only or missing evidence. Keep a local copy's age and access conditions visible.

**Exit check.** Reconnect the phone after the [IDS handoff exercise](ids-collections.md#compact-and-move-a-collection). No retired detail returns, no charge doubles and uncertainty stays visible. Disconnect again and inspect the authorized local snapshot with zero outbound calls. Without editing a rule, a participant can explain who received what, what remains uncertain and what another installation might retain. Clearing activity leaves agent audit, bindings, grants, obligations and recovery intact.

The [handoff case](../tests/acceptance/contributions/move_log.rs) stopped the provider before and after acceptance, combined a late Tuesday report with the first summary, checked mixed and totals-only views, then switched providers. The [offline command](../docs/protocols/activity.md#inspect-and-clear-a-retained-copy) refused a stale clear token. Clearing one encrypted copy preserved the other installation, pending work and a draft. Archive holdings require independent evidence. The [participant feedback](#participant-feedback-on-2026-12-23) covers the survival of copies. It did not test recognition of every gap in a compacted timeline.

## Phase 10. Control permissions and disclosures

Try each view as it ships with someone who approved every request. Ask them to explain the last save or refresh in their own words. Who learned what? What would happen if they closed the application? Compare their answers with independent observations. Fix misleading labels and missing evidence first. Then ask what, if anything, they'd like to do differently.

For example, if a reader wants to know when Valley learned of their interest, show the lookup. If they want a different directory next time, make provider selection easier. If they want to prevent all contact with Valley, try a provider block. Only the last request calls for a new permission rule.

### Inspect trust and delegate authority

- [x] Try [Inspect Trust](../docs/trust-network-permissions.md#what-am-i-trusting) with an encrypted photograph and a readable copy. Compare confidentiality, integrity, availability and deletion separately. Distinguish locally enforced conditions, independently checked results, attestations, promises and unknowns. Show the issuer, scope and age of existing evidence. Use labeled fixtures for missing claims. No new trust score, service profile or proof format is needed to try the view.
- [x] Compare the [four examples of application control](../docs/trust-network-permissions.md#what-am-i-trusting-the-application-to-do) in the declaration review and activity history. Identify who selects the address, operation, fields and encryption recipients. Show what the host actually checked and what only the endpoints know. Repeat with every permission allowed. An opaque instruction must never appear as a verified inner action on the strength of the guest's label.
- [x] Use the [delegation cases](profile-capabilities.md#bounded-read-exercise) to preview the recipient, allowed operations, resource, duration, downstream authority and conditions for withdrawal. Follow a delegated action back to its approval. Show which assertions the host verified, which the provider made and what remains unknown.
- [x] Compare the same month of history with all declared permissions allowed and with participant rules. Verify that broader permission never drops observation, required confirmation or manifest limits.

### Let the participant make a rule

- [x] Build on [release pins and preferences](../applications/tn-app/src/desktop/policy.rs). Use the actual pinned network and subject for real installations. Store rules separately from handler choices and exported preferences. Start with one item, one operation, one provider and one release. Offer once, session, remembered permission and block. Show the deciding rule and support removal from the trusted menu.
- [x] Check again after resolution, before sending and before returning data. Invalidate stale approvals and pending deliveries on context loss or a new block. Keep remote reconciliation available to the operator. Never bypass a block by changing providers.
- [x] Add patterns one field at a time. Test block before ask before allow, explicit wildcards, expiry, missing prices, new operations under an updated release, provider changes and exact profile versions. Preview the matches against retained history. Require an explicit edit to broaden scope.
- [x] Compare prompt counts with the original tasks. Count host questions separately from agent confirmations. Preserve independent approvals for signatures, payments and public release. Keep a blocked application from repeatedly prompting.

**Exit check.** Allow one note once, then deny the next read. Remember access for that item and repeat without another routine question. Block the provider while a request is outstanding. No late content reaches the guest. Another persona, network or replacement editor inherits no allow. Removing the rule preserves the default editor.

### Extend the rules to the agent and other applications

- [x] Apply the same rule choices at the agent within the operator's configured allowlist. Preserve existing scope semantics and required [signature confirmations](../tools/tn-agent/src/sign.rs). Test a provider-specific introduction block, session expiry, a remembered persona with a refused signature and a record rule requiring a field absent from the statement. Agent approval cannot override a host block or vice versa.
- [x] Block Notes while Quill still works. Unbind the shared host and check stale handles in both editors. Verify an unrelated executable retains its binding through the host change. Lock the agent and explain the effect on existing circuits.
- [x] Block a Directory lookup before disclosure and verify no fallback. Allow stock checks while blocking purchases. Add a host compatibility case for live subscriptions and refuse late events after a local stop. Offer **Block network access** only once every route available to the application is covered, including helpers and preflight calls.

### Local controls checked on 2026-12-22

The [Inspect Trust checks](../applications/tn-app/src/desktop/inspect.rs) compare two illustrative photo transfers and four control examples with all prompts allowed. An opaque send produced no verified inner operation. Actual observations show age since the local check. Original claim dates can be unavailable.

The [monthly trial](../tests/application-runtime/monthly_review.py) replayed two edits and one undeclared write on three fresh installations. It moved timestamps in copies of the reports to March 1, 15 and 31. Each offline review used both programs and repeated one report. All three saw two accepted revisions, two agent confirmations and one refusal at the manifest. Always asking gave ten desktop questions and four text deliveries. Remembering read and revision decisions gave six questions and four deliveries. Blocking reads while remembering revisions gave six questions and zero deliveries. A revision still needed an internal read of its predecessor.

The [Notes trial](../tests/application-runtime/notes.py) blocked delivery between the verified read and the guest callback. A release block persisted across a restart while Quill still received the selected note. [Persona tests](../features/applications/personas.feature) separately check unbinding and an unaffected calendar. The [agent guide](../docs/applications/signing-agent.md#limit-signatures-within-the-allowlist) explains lock and existing circuits. [Rules](../applications/tn-app/src/desktop/rules/tests.rs) exercise credential changes, expiry and missing prices. No priced allow is offered in the UI. The [host comparison](../tests/architecture/compat/README.md) adds a stopped watch using synthetic responses and an SDK [IDS case](../tests/acceptance/resource_access.rs) exercises a checked batch. No general network block or guest subscription operation is offered.

### Give disclosures precise controls

- [x] Map **Publish Version** and **Unpublish Version** onto [release and suspension](../applications/tn-app/src/desktop/publications/decisions.rs). Verify the exact current release, assignment and expected sequence. Race a replacement version against suspension. Interrupt both decisions and reconcile separately from storage.
- [x] Exercise **Start Sending Updates**, **Stop Sending Updates**, **Start Receiving Updates** and **Stop Receiving Updates** with two installations and an identified update mechanism. Show which end stopped, what remains in flight and which remote answers are missing. Keep manual follows distinct. For any missing service operation, document the gap before proposing a protocol change.
- [x] Show deletion requests and acknowledgments only where supported. Use a fixture to distinguish request sent, reply lost, recipient confirmation and a separate contractual obligation. Preserve the limits of each claim in the interface.

**Exit check.** From the same picture, explain who could request it, who has evidence of delivery, who can still receive updates and what earlier copies may survive. A stale unpublish request cannot suspend the replacement. Clearing activity never authorizes a retry or erases an obligation.

#### Disclosure checks on 2026-12-22

IPC `apps mixed story publications` passed on `3d9d879156640254`. In the [replacement race](../tests/application-runtime/reader_services.py), another profile published sequence 2 while the first confirmation remained open. The stale approval and an old exact address with the new sequence both left the replacement public. Interrupted release and suspension reconciled at sequences 1 and 3 without changing Archive inventory. In the [picture exercise](../tests/application-runtime/mixed.py), anyone could request the released poster. Jo verified the download. Stopping his watch left his notice grant usable. A batch already in Jo's output pipe survived withdrawal, the next poll failed, and suspending the poster blocked a fresh public download while his earlier file stayed intact.

The desktop [recovery test](../applications/tn-app/src/desktop/publications/decisions.rs) passed for a changed provider key, absent assignment, later sequence and opposite decision. The [SDK](../crates/trust-client/src/public.rs) checks the reviewed assignment before sending the conditional change. The first release has no public observation to inspect. The IDS checks the private head, placement and sequence under its existing conditional command. Use a fresh pre-release profile for the added assignment and exact prior version in pending decisions.

The [processor fixture](../tests/application-runtime/disclosures.py) passed separately with a disposable signing key. It rejected an unrelated request ID, preserved the agreement and blocked duplicate dispatch after clearing activity. [Inspect Trust](../docs/applications/inspect-trust.md#compare-the-two-photo-fixtures) distinguishes River's promise, the missing reply and the recovered statement. Only the processor claimed it had removed its working copy. The test retained the download. There is no publication operation to request or verify deletion, no automatic push or remote cancellation of polling, and no receipt from the reader to the publisher. [Change notices](../docs/applications/publications.md#send-and-receive-change-notices) use the existing collection subscription and independent local watch. Reader follows stay manual.

**Final exercise.** Give Notes permission to revise one letter. Lose the reply to the save, retry and confirm the revision. Authorize Jo to read the item, let him save a copy and withdraw his grant. From the offline review explain which caller acted, which authority allowed it, how many edits committed, who received the letter and what withdrawal changed. Point out any answer the evidence cannot establish.

### Participant feedback on 2026-12-23

Dragon published a post on Mira’s feed and read it on Jo’s desktop. He approved the prompts without following them. He initially took a local approval to mean that Mira was granting Jo access to the feed. After discussion he distinguished the application runtime decision from an owner’s grant to another person. He correctly pointed out that a reader can keep what they received. His preference for future updates was a simple subscribed or unsubscribed choice. Reader currently refreshes a follow manually. The public feed requires no individual grant.

Dragon accepted the information being gathered and asked to move on to application usability before further review design. Close this feedback round on that basis. The screens did not establish unaided comprehension. No conclusion about how he would count the edits, read a compacted timeline or handle a private withdrawal follows from the public post.

### Independent result for the letter

With the operator and agents stopped, the [letter exercise](../tests/application-runtime/letter.py) compared the CLI and desktop reports for each participant separately. The installed Notes release requested the revision, the host admitted it and allowed it once, and the agent returned a signature. Losing the IDS reply left that attempt uncertain. A separately authorized CLI retry submitted the same signed revision. The restarted desktop inspected it. Two submissions, one accepted revision and one independent change notice agreed.

Mira granted Jo and Lee read access to the same item through the same deadline. Only the receipt for Jo’s grant matched the withdrawal. The reports identify the reader and the service’s decision. Mira cannot infer delivery. Jo’s installation recorded the same signed revision and a completed export. A second export to the existing file failed after a successful read. After withdrawal a fresh read failed at the IDS. The test checked that the earlier file still matched. The reports cannot tell whether Jo read it or passed it on.

During a [live edit](../tests/application-runtime/notes.py), opening Permissions or Observer kept the waiting caller and editor alive. The agent operations matched the control, with one read and one desktop question. Killing the editor allowed Resources to ask again. Killing Resources closed the suspended editor. A switch to a different guest still cancelled the invocation.

## Checks and handoff

Start with the affected pure tests from the repository root. Cover the event format, redaction and counting in the crate owning the shared types. Run the IPC launcher's `architecture` check for SDK changes and exercise the [independent client](../tests/architecture/consumer/) with observation disabled. For the Notes path, use the installed [IPC launcher](../tests/sandbox/README.md#check-local-applications) outside the parent socket filter. Rebuild after changing Rust, reviewed packages or helper inputs.

~~~sh
cargo test --locked --offline -p trust-app-runtime --lib
cargo test --locked --offline -p tn-app --bin tn-app
python3 -B tests/sandbox/build_spec.py --apps
/home/dragon/.local/bin/tn-ipc-test apps roundtrip notes
~~~

Use `apps orders-full` for interrupted orders, `apps installed compat` for declarations and policy, `apps integration` for service paths, `apps files activity` for playback and jobs, and `apps story` for the two installations. Run `spec features/services/authorization.feature` through the same launcher for collection authority. Follow [check selection](../CONTRIBUTING.md#choose-checks) as coverage widens.

For agent policy start with `cargo test --locked --offline -p tn-agent --bin tn-agent policy::tests`. After rebuilding, use the IPC launcher's `spec features/applications/personas.feature` and `architecture` checks. Update the [agent guide](../docs/applications/signing-agent.md) and SDK examples alongside any local interface change.

At each exit, publish the supported behavior and limits in the [host specification](../docs/architecture/host-interface.md) and [participant guide](../docs/applications/tn-app.md). Update the relevant tests and decision status with the change. Keep a record of measured prompts, observed contacts, omitted paths and evidence of refusal. Retire this plan when the guides and checks stand on their own.
