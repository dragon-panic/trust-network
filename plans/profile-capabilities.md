# One permission model for local and remote services

Proposed on 2026-12-22. [ADR 0075](../docs/decisions/0075-profile-capabilities.md) · [Circuits and messages](../docs/trust-network-design.md#circuits-and-messages) · [Current service profiles](../docs/protocols/service-profiles.md) · [Master plan](permissions-master.md)

Mira runs `tn get` for one letter. The CLI uses her normal identity, yet the circuit it opens for the read should be useless for reading her next letter. Test that first. Then run Observe and Notes side by side under the same identity at the same IDS.

Use the [interrupted save](command-retries.md#first-exercise) and [activity review](permissions.md#phase-2-observe-a-save) from phases 1–2. Compare owner, delegate and restricted owner at the IDS. Generalize only after measuring the service decision. The implementation of user-managed delegation follows the runtime and durable history work.

## The contract to try

Use this conceptual interface for a protected session. The implementation can be a local call, an IPC exchange or a network circuit.

~~~text
open(caller evidence, service, profile version, capabilities) → restricted circuit
invoke(circuit, typed operation)                            → result or refusal
close(circuit)                                             → end local use
~~~

| Input | Who supplies it | What to check |
| --- | --- | --- |
| Manifest | Admitted application release, command or service acting as a caller | Maximum requested operations, resource selectors, required and optional capabilities and permitted downstream work |
| Caller evidence | Trusted host or client | Credential and required claims, or the authenticated local peer and live instance. A guest-supplied identity has no standing. |
| Destination | Participant policy and trusted resolution | Network, service identity and exact profile, or a specific local authority |
| Capability list | Trusted caller at opening | Explicit pairs of [permission and scope](../crates/trust-protocol/src/authorization.rs) from that profile, narrowed to the task and lifetime |
| Current authority | Relying service at use | Applicable grants, ownership, admission, expiry, resource state, terms and independent approvals |

Resolve a selector such as *selected letter* to an exact resource before requesting access. Group requests per service and profile. Leave out optional capabilities the user declined. Refuse a missing required capability before disclosing the protected input. The service accepts the exact requested ceiling or refuses the opening. Acceptance establishes the limit. The operation itself can still fail.

## Phase 0. Limit one CLI operation

Use [`tn` as an ordinary SDK client](../docs/decisions/0008-participant-client.md). Start with two inline notes in one collection and an existing local catalog. Today's [session setup](../applications/tn/src/catalog.rs#L19) resolves the selected identity and obtains an agent-backed signer. Keep that identity. Let trusted startup code use the signer to open only the circuits needed by this invocation. Give each operation its restricted client and close it when the work ends.

### Launch one command

Use [`tn get notes/FRIDAY_KEY`](../docs/applications/tn.md) with the first note's actual key. The parent admits the command and its declaration, resolves the arguments and intersects the request with local policy. Bind the resulting permissions to this invocation. Prototype the local output operation with a pipe in phase 0 and declare it in the runtime profile in phase 6.

| Step | Authority used by the trusted parent | What the child receives |
| --- | --- | --- |
| Select the identity | Check the pinned network and recognized credential. Use `tn-agent` to sign each circuit introduction as its destination becomes known. Private keys stay with the agent. | No signer, agent connection or key material |
| Locate the collection | Use IRS `ResolveCollection` for the selected owner and collection. Verify the assignment and close the lookup circuit. | No directory access |
| Prepare the read | Open an IDS circuit restricted to `Read` on the selected item. Release the parent's reference to the signer once opening is complete. | A reference usable only on that circuit |
| Prepare output | Bind the proposed local runtime command `WriteStdout` to this invocation's standard output. | Permission to return the result to that destination |
| Run the command | Start the confined worker and bind the prepared references to that instance. | Only the selected item read and local output |
| Finish | Close both sessions and reap the worker on success, cancellation or failure. Record what completed and any unknown outcome. | No reusable references |

The parent completes setup before releasing work to the confined child. A missing required permission stops the launch. The child has no `OpenCircuit` capability. Dropping the parent's signer reference ends its use for this invocation. The trusted parent may still be allowed to ask the agent for another signature.

- [x] Record credential recognition separately. Follow [the item read](../applications/tn/src/links.rs#L62) through [collection routing](../crates/trust-client/src/routing.rs#L199). Check that this invocation needs no collection discovery, export, Archive access or record signature.
- [x] Derive the lists from the parsed command, resolved address and a small declaration in `tn`. Compare intended scope with what each service actually receives. The ordinary [opening](../crates/trust-protocol/src/lib.rs) has no capability list. Run it as the unrestricted control. Prototype just the two scoped queries over local test circuits before generalizing the wire format. Require an explicit service decision before dispatch. Refuse an unsupported restricted opening without falling back to owner access.
- [x] In the fixture, use the same authenticated circuits to request a different collection lookup, read the second note, list notes, subscribe and submit an otherwise valid owner-signed change. Verify refusal at the respective service and unchanged state. Then start a fresh authorized invocation for the second note and verify it succeeds.

The [two-note steps](../tests/acceptance/tn/notes.rs) compare the JSON and signed references from ordinary and limited reads. With the catalog in place the counters show one public credential lookup and two private lookups, one by the caller and one by the IDS. The [local trial](../docs/protocols/authorization.md#limit-a-local-read) derives the two query scopes in the SDK. The [launcher](../applications/tn/src/confined.rs) requires collection resolution, the selected item read and stdout. Withholding any one stops the command before the first introduction.

### Run the read in a confined child

The IDS can prevent reading a different item on a restricted circuit. If the code doing the read still holds a signer, it may be able to open another circuit. Test both boundaries separately.

- [x] Launch a fresh worker with a clean environment and only the pipes needed for that invocation. Avoid copying a running process that has already handled credentials.
- [x] Give the child use of exactly one remote circuit. The [SDK channel](../crates/trust-transport/src/lib.rs#L103) holds session state as well as the transport. Keep it in the parent and expose a bounded request and reply pipe fixed to that channel. Offer no operation for signing, selecting a route, opening another circuit or widening the limit. Let the IDS decide which requests the circuit permits. The parent verifies the returned record against the original selection.
- [x] Return the result through the local output operation. Preserve the [CLI's text and JSON output](../applications/tn/src/display.rs#L142), exit status and [failure behavior](../tests/acceptance/tn.rs#L123). Test a terminal, a shell pipeline and a closed output pipe. A shell can redirect stdout elsewhere. The worker cannot choose a new destination. File export requires separate authority. Keep diagnostics and activity records out of the result.
- [x] Apply confinement before reading any command data. Deny access to the home directory, agent, other processes, new sockets, unrelated descriptors and child creation. Clearing `TN_AGENT_SOCKET` alone leaves the [default socket path](../applications/tn/src/local.rs#L129). Use the [desktop isolation probes](../tests/application-runtime/isolation.py) as a starting point and test the actual CLI worker independently. Refuse startup if confinement fails.
- [x] Have the worker request the other note over its pipe. Confirm the IDS received and refused it. Then try to reach the agent, open a new circuit and use an inherited file. Confirm local refusal and zero new introductions. Kill each process in turn. Close the circuit and pipes on completion, timeout or cancellation. Never reopen with broader rights or rerun the read unconfined.

**Exit check before Notes.** Compare the ordinary CLI, a restricted circuit in one process and the confined child. All return the same verified bytes. The last two demonstrate service refusal outside the item scope. The child also lacks a way to acquire fresh authority. Record the extra startup time and which code still has access to the signer. Hand the item and observed requests to the [interrupted save exercise](command-retries.md#first-exercise).

**Local result, 2026-12-22.** In [the process trial](../tests/application-runtime/cli_isolation.py), all three modes returned byte-identical JSON for the same revision of Friday. The ordinary process retains a signing handle through the read. Both limited modes release it after the second introduction. The trusted parent can contact the agent again. Only the confined worker is prevented from doing so. A request for Saturday reached the IDS and returned a circuit refusal. The agent saw exactly two introductions. With five samples per mode in IPC build `b24b89f498b5bd29`, median command times were 26.33 ms ordinary, 30.81 ms limited and 32.68 ms confined. Median worker startup through filter acknowledgement was 1.77 ms.

The [same test](../tests/application-runtime/cli_isolation.py) exercised a terminal, shell pipeline, broken pipe, oversized worker input, non-pipe stdin, file and socket attempts, an inherited vault descriptor, child creation, timeout and loss of each process. No subsequent introduction followed a worker failure. A closed stdout can leave delivery incomplete after the read succeeded. Use `personal/note/1`, the key derived from `Friday`, and revision 1 text `Meet at the orchard` for the interrupted save.

### Extend the CLI cases as the protocol develops

| Operation | Limit to try | What to verify |
| --- | --- | --- |
| [`tn ls`](../applications/tn/src/records.rs#L196) | `List` on the selected collection | Every page stays in scope. A collection listing can return record bodies even if the CLI prints only summaries. |
| [`tn watch`](../applications/tn/src/records.rs#L305) | `ItemChanged` or `CollectionChanged` on the selected target | Test notices alone. Request `Read` or `List` separately for snapshot bodies. Reapply the limit when resuming a poll. |
| [Inline `tn put`](../applications/tn/src/edit.rs#L125) | Item `Submit` plus separate approval of the exact record signature | Today's definition lookup requires `List`. Test a narrower definition query or a verified local definition. Do not silently add listing authority. |

Use the same item in phase 1 for the write and in phase 2 for the review. Repeat the CLI cases under the shared circuit contract in phase 5. Run [the existing CLI scenarios](../features/applications/tn.feature) as controls and add the new refusal cases beside them.

## Phase 4. Limit owner authority at the IDS

Reuse the [phase 3 grant trial](ids-collections.md#phase-3-compare-owner-and-delegate-access) with the same records, application requests and provider. Record service outcomes independently of the client review.

| Trial | Authenticated caller | What to establish |
| --- | --- | --- |
| A | Owner on today's circuit | Which extra actions the service would allow if the guest could ask |
| B | Dedicated delegate | How much the existing grants isolate and what it costs to operate another identity |
| C | Owner with explicit limits | Whether the IDS can match or improve that isolation while the owner edits a different record concurrently |

- [x] For C, exercise two restricted sessions under the same owner. Start in the IDS handler with a test fixture for authenticated session context. Use ordinary collections and the existing [IDS vocabulary](../crates/trust-protocol/src/profiles.rs). Neither retention nor a new identity per application is a prerequisite.
- [x] Derive the permission and resource from the decoded request. Carry the limit through the [service entry point](../services/service-host/src/endpoint.rs#L123) into the [collection decision](../services/identity/src/collections.rs). Check the limit before an owner shortcut, a public path or any other grant can allow the effect. Apply it to staging, retries, continuations and polling too.
- [x] Check each part of a compound result. A subscription can authorize notices while a snapshot body also requires listing authority. For a submission, evaluate the applicable item and collection permissions against both the limit and current authority. Preserve owner signatures, revision checks and [idempotent outcomes](../docs/decisions/0074-command-idempotency.md).

| Circuit under Mira's credential | Should succeed | Should fail |
| --- | --- | --- |
| Observe with `List` and `CollectionChanged` on activity | List activity, start a snapshot and poll | List notes, submit a record, issue a grant or query a public release |
| Observe with only `CollectionChanged` on activity | Obtain a cursor and notices | Obtain page bodies or read an item |
| Editor with `Read` and `Submit` on the letter | Read and deliver a valid owner-signed revision | List the collection, edit another item or read activity |
| Empty list | Close the session | Every service operation, including owner operations |

Use the editor to catch two mismatches before shipping. Today's [Notes adapter](../applications/tn-app/src/desktop/work.rs#L341) calls `describe` before saving, which needs collection-wide `List`. Test an item-only save without granting that extra visibility. Today's [item submission](../docs/protocols/authorization.md#delegate-access-to-identity-resources) also covers an owner-signed removal. If the interface promises *edit text only*, enforce that before signing. Require a narrower profile operation if the IDS itself must distinguish edits from removals.

- [x] Repeat the saved letter experiment with a restricted writer. Retry identical signed bytes inside the permitted scope. Remove write authority before another retry and confirm no broader circuit opens. Test a public path with an empty limit and late delivery after a local block.
- [x] Compare enforcement on the open delegate circuit after grant withdrawal with closing the owner's restricted session and refusing to reopen it. Show which party can stop which future operations. Keep underlying ownership intact.

**Exit check.** Make the forbidden requests directly to the IDS handler, bypassing local proposal checks. Demonstrate that C rejects them before protected reads or changes, even for an owner. Preserve current authority checks for delegates under the same limit. Compare all three cases in the review. If C fails, fix the service boundary before designing a shared protocol.

### Local IDS result on 2026-12-22

The [three-reader trial](../tests/acceptance/resource_access/trial/restricted.rs) used the same two collections and service. Each client reported two openings, one lookup and four IDS calls. The [service observer](../services/service-host/src/directory_host.rs) independently recorded actor, limit presence, target collection, operation and success. In IPC build `daee8fc1d4d867c8` a single run took 51.544 ms for A, 42.824 ms for B and 58.582 ms for C from opening through close. These are samples under load, including the activity capture. C adds two encrypted command and confirmation exchanges to the seven SDK dispatches. The fixture used direct wallets without prompts. C needs no new subject, enrollment or grants. The provider sees the same owner on both circuits, including the requested scopes. B gives it a separate caller per installation.

The [handler tests](../tests/integration/identity_resources/limits.rs) require an out-of-scope message to fail before resolution, including an otherwise available public release. A cursor cannot recover body access. The same permission and target must satisfy both the limit and the live authority. In the [IPC scenario](../features/services/resource_access.feature) simultaneous owner sessions refused one another’s work, and notices alone omitted bodies. An item save skipped Describe. Its exact retry recovered after restart. A read-only retry failed. Withdrawing a delegated writer’s grant blocked retry on an already open limited circuit. The owner could still sign and submit a removal. Text-only intent needs a separate signing check. The [host](../tests/acceptance/resource_access/binding.rs) dropped a late reply and refused reopening. The owner could open a new session independently.

These local trials use the phase 0 introduction wrapper. A shared protocol must authenticate restricted mode, preserve the exposure of each endpoint and interoperate with a second service before the runtime depends on it.

## Phase 5. Generalize restricted circuits

- [x] Specify a bounded, versioned representation in [trust-protocol](../crates/trust-protocol/src/lib.rs). Reuse profile permissions, exact resource keys and declared event schemas. Define ordering, maximum encoded size, entry count and duplicate handling. Reject unknown operations, wrong resource kinds, mixed profiles and missing limits. Expand roles and local patterns into reviewed concrete requests before opening.
- [x] Bind the caller's intended limit and the service's acceptance to the same opening, destination, profile and session. The [admission path](../crates/trust-client/src/lib.rs#L459) forwards the signed introduction to the network. Try a protected exchange with the authenticated service before enabling any operation. Keep collection identifiers, application names and the rest of the manifest out of admission. Verify exactly what the agent approves and what each participant learns.
- [x] Extend [opening and transport](../crates/trust-transport/src/lib.rs), [circuit dispatch](../services/circuit/src/lib.rs) and the [SDK](../src/lib.rs) together. Preserve the limit through every handler call. Prevent a conversion to a bare credential from bypassing it. Keep the [network's reachability decision](../docs/decisions/0051-service-transport.md) separate. Never silently retry without restrictions.
- [x] Freeze the accepted ceiling. New grants cannot add operations outside it. Recheck live authority at each use. End dependent work on expiry, cancellation or withdrawal according to the responsible authority's rules. Require a fresh approved opening for broader access. Prevent connection reuse across incompatible callers, contexts or limits. Reconnect under the same or narrower authority and reconcile pending commands by their original IDs.
- [x] Repeat the IDS matrix over IPC and a routed connection. Verify independent encodings, refusal of altered or unconfirmed limits, admission loss, rotation, late replies and a provider that lacks support. Repeat with [Collection](../features/services/authorization.feature) to show the common code understands permissions without knowing IDS operations.

- [x] Replace the phase 0 prototype with the common opening contract and repeat the [CLI cases](#extend-the-cli-cases-as-the-protocol-develops). Re-run A, B and C on real connections with the same workload. Count additional messages, prompts, enrollment and rotation steps, opening latency, identifiers disclosed, recovery attempts and changes needed in each service. Test withdrawal, restart, provider change and what a caller learns when authority has expired.

**Decision before phase 6.** Require agreement on the allowed operations and refusals in both IDS and Collection, including withdrawal on live connections. Require disjoint sessions for one owner, no handler dispatch before confirmed acceptance and no silent fallback. Record the comparison and the remaining trust assumptions against [ADR 0075](../docs/decisions/0075-profile-capabilities.md). Keep the dedicated delegate available where separate revocation matters. If a restriction cannot travel to the second service, keep the affected operation unavailable and revise the contract before the runtime depends on it.

### Decision on the shared opening

Adopt the [restricted opening](../docs/decisions/0075-profile-capabilities.md) for the supported operations. The [IDS](../features/services/resource_access.feature) and [Collection](../features/services/authorization.feature) both required current authority within an immutable limit. Separate owner sessions refused each other’s work. Withdrawal stopped live subscriptions and exact retries. A later grant could not expand the ceiling. The [pending state](../services/circuit/src/lib.rs) prevented handler dispatch before acceptance. A changed confirmation, an unsupported peer or loss of admission produced no broader retry. The [independent encoding](../interop/identity_resources.py) covers the signed introduction, private command and echo. A verified role and local selections expand into concrete requests before opening.

The [comparison](../tests/acceptance/resource_access/trial.rs) used disposable wallets with no prompts. Times below are single observations in milliseconds under load in build `734cc9b3ee7a009b`. Opening includes private lookup. Total ends after the fourth IDS call and close. The [configured route](../tests/acceptance/resource_access/trial/routed.rs) used private operator pipes. The separate [network workload](../tests/netlab/workloads/reader.rs) also read through a restricted session on the direct and relayed reader links. Collection used test endpoints over FIFO and routed FIFO.

| Caller | Local opening | Local total | Routed opening | Routed total | Client exchanges | Remote admission checks |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| A owner | 12.473 | 55.557 | 10.072 | 50.457 | 7 | 5 |
| B dedicated reader | 10.359 | 56.086 | 10.109 | 47.134 | 7 | 5 |
| C restricted owner | 18.327 | 68.220 | 14.837 | 56.539 | 9 | 6 |

All three made two introductions, one lookup and four IDS calls. Each IDS call also made a fresh private lookup over its own directory circuit. C added an encrypted limit and confirmation on each client circuit. Each pair counts here as one exchange. The admission service sees the signing credential, service and profile, restricted mode and recipient key. It receives no private list in admission. The IRS sees the requested collection. The provider sees the exact ceiling and requests. Local application names stay local. An invalid item selection stops before lookup. A refusal at service dispatch can still reveal a target.

B adds one registration, two circuit permissions, one lookup permission and two separate grants. Rotation takes the current key, replacement key and a directory decision. Existing grants follow the GUID. Expired item authority on a live restricted session returns the same permission denial as missing authority. The owner retains access. C adds no enrollment. Blocking the instance withheld an already fetched page and prevented reopening. A changed assignment stopped the original provider. Reopening with the old pin made no contact with the new IDS. A newly selected provider verified the original record. After losing one encrypted reply the restricted writer used one exact retry following restart.

The [CLI scenarios](../features/applications/tn.feature) exercise listing one record per page, notification-only snapshots and polls, explicit bodies and an inline signed put without Describe. The [agent check](../tests/application-runtime/cli_isolation.py) saw two introduction signatures for every read and separate record signing for put. The signer approves the destination and mode. It cannot attest to the private limit. Median CLI times on this run were 23.52 ms ordinary, 27.58 ms limited and 33.04 ms confined. The host remains trusted for release attribution, cancellation and every new opening.

## Phase 6. Profile the runtime and signing agent

### Use the same launch contract across hosts

Generalize the [phase 0 parent](#launch-one-command) into a trusted launcher. It admits an installed release, checks its manifest and the caller's policy, resolves the selected resources, opens restricted sessions, starts a confined instance and ends its authority when the work stops. Keep the command or application logic in the worker. Preserve [the CLI's SDK boundary](../docs/decisions/0008-participant-client.md) and [independent host implementations](../docs/decisions/0058-portable-host-interface.md).

- [x] Run the same item read as a CLI command, a desktop guest and a bounded agent task. Use the same IDS capability and vary only the declared local result destination. Check that each can return its result through its own output, view or task reply. Reject another instance's references, a broader circuit request and use after exit.
- [x] Cancel at each setup step, during the read and during output. Leave no orphan worker or live child authority. Verify that a fresh invocation receives new references. Attribute setup, guest work and cleanup separately in the activity review.

### Application Host

- [x] Draft `application-runtime/1` alongside the [portable interface](../docs/architecture/host-interface.md). Map every permissioned host effect to a profile operation, resource, expected evidence and result. Start with a local view, a selected document and a request to open a downstream circuit. Keep compatibility features and offered actions separate from authority.
- [x] Derive the local principal from release admission, the live instance and current context. Bind opaque references to that session. Express the same checks behind the [WIT interface](../applications/guest-kit/wit-host/host.wit) without requiring network enrollment, a socket or remote registration for local work. Keep secrets, native paths, raw channels, prompts and lifecycle control in the trusted host.
- [x] Resolve each requested downstream operation against the caller's manifest and local policy. Require an explicit `OpenCircuit` permission scoped to the destination and permitted child capabilities. An unlisted provider, helper lookup, profile or operation must fail before contact. Check what comes back before delivery. The guest gets a typed reference.
- [x] Run the [signed declaration work](permissions.md#phase-6-enforce-the-signed-declaration) in both hosts. Verify an offline Observe fixture displays its snapshot with zero network authority. Use ordinary IDS records for the live subscription fixture. A text viewer cannot save through the editor, a job, a cache or a previously opened owner circuit. Repeat with every declared permission allowed.

Use these proposed mappings to exercise the profile. Bind each local resource to the live session. Keep addresses and handles private to the host.

| Runtime permission | Scope | What the host can do |
| --- | --- | --- |
| Command `WriteStdout` | One CLI invocation | Write the result to the output selected by the caller |
| Command `Render` | Assigned view | Present validated controls inside that view |
| Subscribe `InputReceived` | Assigned view | Deliver the declared input event for an active control in focus |
| Query `ReadSnapshot` | Participant-selected local snapshot | Return only authorized rows without refreshing the source |
| Command `OpenCircuit` | One approved downstream request | Open the named service profile within the approved limit and return a scoped reference |

### Agent and callers

- [x] Describe [agent requests](../tools/tn-agent/src/sign.rs) with a local profile. Keep verified peer identity, persona handles, typed signing policy, mandatory audit and confirmations. Teach the agent which circuit limits it can verify. Exercise `tn`, `tn-app` and a background job with explicit caller manifests. Try to open a broader second circuit from the restricted read operation. Show who refused it or where the native process still has authority. Keep management authority separate.
- [x] Exercise two guests under one `tn-app` executable. Today's [agent](../docs/decisions/0014-personas.md) selects personas per executable. Test concurrent restricted handles, stale handles, swapped references, simultaneous requests and retries after switching personas. Keep named key selection in management.
- [x] If the dedicated reader is offered, support independent list and subscription choices in the [typed reader request](../src/agent/reader.rs#L25) and confirmation. Keep unrestricted grant signing unavailable. Compare the service's visible caller with host attribution in the [agent review](permissions.md#bring-the-signing-agent-into-the-same-review).
- [x] Bind host-managed helpers to the allowed child requests. Deny further delegation by default. Selecting a letter can require an IRS lookup and an IDS read. Neither grants an IDS write. Keep general onward delegation unavailable until phase 10.
- [x] Inventory the remaining permission checks by profile across services, operator commands, storage, devices, discovery and public access. For each record the decision owner, entry points, scope derivation, enforcement, observations and tests. Give bootstrap and anonymous interactions explicit bounded operations. Establish local trust roots outside the circuits they enable. Avoid an opening that recursively needs itself.

### Verify the simplification

- [x] Feed [the activity review](permissions.md#one-event-model-for-participant-programs) from manifest admission, circuit opening and service decisions. Compare requested, accepted, exercised, refused, expired and withdrawn authority across callers. Keep identifiers local where possible. Exclude credentials, reusable handles and payloads. Separate attempts, confirmed effects and unobserved work.
- [x] Require every permissioned entry point in the inventory to map to a profile and an enforcing authority. Test for missing mappings and handlers that bypass the session. Retire redundant permission names and dispatch rules only after comparing allowed and refused cases. Keep domain invariants, operating system isolation and independent approvals in place.
- [x] Update the protocol, profile registry, SDK, independent examples, agent and host guides together under [ADR 0006](../docs/decisions/0006-pre-release-compatibility.md). Publish measured costs and unimplemented boundaries. Decide whether any demonstrated gap still needs message interception.

**Exit check.** Both hosts enforce the same declaration and refuse the same out-of-scope operations. Repeat the [phase 1 interruption](command-retries.md#first-exercise) through the new runtime and agent with the phase 2 observations enabled. One edit survives, a denied signature sends no record and a local calculator still works disconnected. Return to the IDS for [phase 7](ids-collections.md#phase-7-order-and-append-contributions).

### Runtime trial on 2026-12-22

The [three destinations](../tests/acceptance/tn/notes/launch.rs) produced three successful limited reads and no additional IDS operations for wrong, stale or switched references. Withholding delivery after a read still leaves one read visible at the service. Cancelling before either introduction or the read closes every prepared channel. The [worker trial](../tests/application-runtime/cli_isolation.py) also exercised broken output, parent and worker loss and a stall. Median local CLI times were 21.16 ms ordinary, 23.97 ms limited and 25.60 ms confined on this run. The confined handshake alone took 1.06 ms. The [native task](../tests/application-runtime/read_task.py) ran concurrent handles under its own executable policy. The agent permitted eight restricted introductions over four launches and denied a broader opening. The [persona test](../tests/architecture/personas.py) checked parent closure, stale and swapped handles, ticket replay and separate edit confirmation.

Both [portable hosts](../tests/architecture/compat/README.md) refused undeclared saves and listing before a prompt. The [release trial](../tests/application-runtime/releases.py) checked the same editor under a broader host mapping and a broader editor under the same host. A signed offline viewer received one filtered synthetic save. Live notices are exercised separately in the [Observe binding](../tests/acceptance/resource_access/binding.rs) against ordinary records. The [comparison fixture](../tests/acceptance/tn/notes/edits.rs) used distinct private collections with the same outer schema. For each authorized edit the observer saw one IDS submission, two private lookups including provider verification, two introduction signatures and one record signature. The opaque control permitted sealed bytes at the selected item only. The instruction service was local.

The [inventory](../docs/protocols/permission-inventory.md) distinguishes catalogued operations from operator, bootstrap and public paths. Text permissions cover the host's checked fields. Other guest features remain coarse. The agent cannot verify a private child list, and a trusted executable can request its own sessions. The trials identified no additional field a channel interceptor must inspect.

## Phase 10. Delegate bounded work

Use the [participant controls](permissions.md#phase-10-control-permissions-and-disclosures) to preview who can pass on which powers. Start with an explicit grant to one recipient. Compare the observed contacts with the permitted work and preserve the application and service attribution from phase 6.

- [x] For a child circuit under the same service and profile, allow only a subset of the parent's delegated scope and lifetime. Deny onward delegation by default. For different profiles, declare the permitted mapping. For example, opening a selected letter can require an IRS lookup and an IDS read. Neither step grants an IDS write.
- [x] Bind work done on the caller's behalf to the initiating authority. Test an intermediary with broader credentials, nested application calls, queued jobs and retries. Reject broader scope, longer expiry and substitution of the intermediary's own authority. Define how a relying service learns about withdrawal before promising cancellation across hosts. Require separate approval for work that survives the parent.
- [x] Preview and withdraw the delegation at each relying service. Test a disconnected recipient, an independent grant, a late reply and an already delivered copy. Show pending and confirmed withdrawal separately. Verify that a blocked parent cannot start fresh work through a child.

**Exit check.** Follow one action from the guest through the host, agent and two services. Show where authority narrowed and who could stop each remaining effect. For a remote operator's independent activity, show the evidence available and the point where local enforcement ends.

### Bounded read exercise

[ADR 0080](../docs/decisions/0080-delegated-reads.md) covers one host-managed read. The [SDK](../crates/trust-client/src/launch/delegation.rs) holds the live parent controls outside the queued job. The [independent client](../tests/architecture/consumer/src/read_task.rs) grants a single task at most 60 seconds without onward authority. A second worker needs a new approval. No general remote handoff protocol is assumed.

The [Jo scenario](../tests/acceptance/tn/notes/delegation.rs) uses fixture release and instance bindings, real signing agents for the two participants and separate IRS and IDS processes. Compare three accounts.

- The host can follow one action from local approval of the scheduler and viewer to a single handoff. The viewer loses Saturday. A stopped parent, switched signer or stale review cannot start a fresh read. The guest labels come from the fixture. The agent sees the host executable, key and two restricted introductions.
- The directory answers for the collection. The IDS sees Jo and checks Friday at use. Two successful restricted reads can produce one delivered copy when a parent stops before the other reply reaches the viewer. A receipt for one grant cannot establish which matching grant let Jo read.
- Mira's [preview and list](../docs/applications/tn.md#preview-and-withdraw-an-item-grant) separate directory verification, signing, pending withdrawal and the IDS receipt. A disconnected provider needs a retry. Each grant has its own deadline and receipt. Jo can keep his earlier copy. The issuer has no evidence of its erasure.

## Checks

Start with the existing authorization tests. Add the matrix and independent vectors before changing the opening contract.

~~~sh
cargo test --locked --offline -p trust-tests --test authorization
cargo test --locked --offline -p trust-tests --test identity_resources
~~~

After implementation changes, [rebuild the acceptance programs](../tests/sandbox/README.md) and use the installed launchers for the affected suites. Run the [network workloads](../tests/netlab/README.md#read-a-note) for circuit changes and the [application and agent checks](permissions.md#checks-and-handoff) for local profiles.

~~~sh
python3 -B tests/sandbox/build_spec.py --apps
/home/dragon/.local/bin/tn-ipc-test spec features/applications/tn.feature
/home/dragon/.local/bin/tn-ipc-test spec features/services/resource_access.feature features/services/authorization.feature features/network/networks.feature
/home/dragon/.local/bin/tn-ipc-test apps installed compat
/home/dragon/.local/bin/tn-ipc-test architecture
~~~
