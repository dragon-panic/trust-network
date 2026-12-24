# Identity Resolution Service

Command examples use the opt-in [service fixture](../../tests/fixtures). Add the directory containing the built test binaries to your PATH for the exercise.

Mira can replace a lost signing key while her storage host is offline. The network's Identity Resolution Service (IRS) decides which key it recognizes for her GUID. It also names the Identity Data Service (IDS) responsible for a requested collection. The network's decision says nothing about her right to use a calculator or spend a delivery allowance.

## Reproduce enrollment, rotation and recovery

Start at the repository root after [setup](../../GETTING_STARTED.md#build-on-linux). Each scenario provisions its own wallets and streams.

```sh
cargo test --locked --offline --test spec -- --input features/network/key_recognition.feature
cargo test --locked --offline --test spec -- --input features/network/networks.feature
TN_REQUIRE_ISOLATION=1 cargo test --locked --offline --test spec -- --input features/services/media_operators.feature
```

Look for six [recognition scenarios](../../features/network/key_recognition.feature), thirteen [network scenarios](../../features/network/networks.feature) and four [operator scenarios](../../features/services/media_operators.feature). The third command requires Linux with Landlock and `setpriv`. The [operator launcher](../../tests/media/operators.py) runs the commands below with fresh files.

## Enroll one subject

1. The participant runs `service-fixture operator register WALLET NETWORK RECOVERY`. The last two files contain public credentials. The wallet signs `irs/registration/1` with fields `network, recovery`. The issuer proves control of the proposed key and designates the recovery signer. Each network requires its own application.
2. The operator selects the signed applications it accepts. Its setup JSON has `participants` (signed applications), optional `identity` (the initial IDS credential and path as `issuer, endpoint`) and `permissions` (pairs of actor and service GUIDs). Run `service-fixture operator enroll HOME SETUP` in the network installation. The network wallet stays in that installation.
3. The [directory](../../services/directory/src/lib.rs) records the application and signed credential decision in the subject's stream. Include `identity` to also assign the public descriptor collection. Each starts at revision 1. This collection uses the subject GUID as its collection GUID. Circuit permissions enter a separate NCS stream. The [lab operator](../../tools/trust-lab/src/lib.rs) can also enroll a household from its signed storage offer, keeping the offer reference and designating the network as recovery signer.

If enrollment stops midway, repeat the same setup. For each GUID the IRS compares the original signed application or offer, recovery signer and optional public locator. A match returns the original signed records while the original key remains recognized at revision 1 and participation is active. A different application or placement conflicts. Each initial circuit permission has its own identity per actor and service. Repeating setup leaves later withdrawals in force.

## Recognize a peer record

An operator [chooses one authority per peer GUID](../applications/federation.md#check-or-replace-a-peer-authority). The first approved direct import, agreement or sponsored visit records that choice. The IRS checks the same credential across subjects, collections and both directions of exchange. It reserves its own GUID for itself. A competing claim leaves the existing choice in place. An explicit change retains earlier records under the credentials that signed them. Only records under the selected key can answer a current evidence query. An operator can still close an earlier decision during recovery.

Keep the [peer journals](../../services/directory/src/peers.rs) under `irs/peers/` with the subject streams in operator backups. A check already accepted can finish during a switch. A crash after approval can leave a peer selected before the first exchange completes. Repeat the approved operation to finish.

Only local records can supply or change keys, service routes and assignments. A peer assertion cannot block an introduction or redirect a write. Review private evidence with `Directory::peer_evidence` using the local operator credential and pinned issuer. For a new visitor, use [sponsorship](../applications/federation.md#sponsor-a-visit) or a [fresh enrollment](../applications/invitations.md#join-a-local-workshop).

The operator can give a peer individual signed `irs/recognition/1` records from the enrollment output. The peer chooses the issuer and records it accepts with `service-fixture operator recognize HOME AUTHORITY RECORDS`. A key and a collection assignment are separate decisions. A peer cannot export an imported key as one it issued. Use `service-fixture operator export-key HOME SUBJECT` to supply an updated local key record. Supply an array of records to the importing operator. A directly imported record remains available for review until that operator replaces or withdraws it. Rotating at one network cannot silently update another.

To withdraw a directly imported key, run `service-fixture operator withdraw HOME AUTHORITY SUBJECT --revision N`. Use the issuing network's pinned credential file, the subject's public credential file and the revision in the imported key record. For an assignment, add `--collection FILE` with the collection GUID in JSON and use the assignment revision.

Keep the original inputs for a retry. Suppose the library imports Jo's key at revision 2, withdraws it and later accepts revision 3. Repeating either revision 2 command returns success and leaves revision 3 active. A different record at revision 2 conflicts. A first withdrawal can only remove the active revision. The directory remembers the highest import per issuer, subject and optional collection even after withdrawal. A new direct import needs a higher revision.

[Scoped federation](../applications/federation.md) binds a single local recognition to a recipient, monotonic agreement revision and inclusive deadline. Withdraw any direct import first. The first agreement can carry that same recognition or a newer one. Once the recipient records a scoped decision, it rejects direct imports and withdrawals for that scope, including retries. The recipient signs its decision and checks validity on each request to review peer evidence. Owner discovery lists only local assignments. Stopping reliance retains the highest revision. An issuer withdrawal closes that scope.

## Look up a key or a route

Use `service-fixture operator resolve NETWORK_HOME SUBJECT` with the subject's public credential file. The GUID selects the subject. The SDK's `Authority::resolve` verifies the [request-bound answer](../protocols/authorization.md#directory-evidence) and each service signature. The IRS profile is `identity-directory/1`. A `network` descriptor selects that vocabulary. The general `directory/1` vocabulary covers signed key-value records. Its `Withdraw` targets a directory key. The IRS operation of the same name concerns a peer network.

Run `service-fixture operator advertise HOME NETWORK PROFILE ENDPOINT` in the service installation. NETWORK names a pinned network in the attachment. Use a versioned profile such as `fixture/catalog/1` and an absolute local pipe directory. Repeat with a different endpoint to move that profile. Use `--withdraw` in place of ENDPOINT to retire it. Register independently at each network that recognizes the key. Importing a peer's key carries no routes.

Each service update advances the subject's service counter by one under the same lock as key changes. The signed statement names the current credential revision. A withdrawal has an empty method list. A competing update at the same revision fails. A key replacement removes the routes until the service signs new registrations. Collection assignments retain their independent revisions.

Running `advertise` again prepares a new decision. For recovery, save the signed change from `Authority::service_change` before submitting it with `Authority::register_service`. Resubmitting that statement while its signing key and credential revision are current returns its original digest. For example, retrying a publication after withdrawal leaves the profile absent. Use `Authority::resolve` to check the current listing.

Each [local node service](../applications/tn-node.md) uses a dedicated key. Startup can publish revision 1 or resume an existing matching route. If the profile is missing after a later decision, startup stops. To offer it again, deliberately register a new signed change with the service key and configured endpoint.

A subject can offer 32 profiles. Each signed registration fits in 8,192 compact JSON bytes and lists up to eight distinct methods with endpoints of 1 to 1,024 bytes. A new client runs `service-fixture operator locate NETWORK_HOME SUBJECT PROFILE` or calls `Authority::locate(id, profile)`. It checks the exact registration and selects a supported [connection method](../architecture/transport.md). `Authority::channel` also checks the caller's credential pin for the service and signs the selected profile into the introduction. Admission and service permissions remain independent.

A missing local key stops fresh introductions. A missing public placement prevents reading detailed descriptors from that collection. The [calculator scenarios](../../features/network/service_registration.feature) exercise profile changes and direct calls with all IDS operators offline.

## Change the signing key

The signature domain is `irs/key-change/1`. Both signers use exactly the same fields in order, `network, previous, next, expected_revision`. The two credentials must have the same GUID and distinct keys. The replacement signs the possession proof in both cases.

- For routine rotation use `service-fixture operator rotate NETWORK_HOME OLD_WALLET NEXT_WALLET`. It prepares the new wallet if absent. The old key signs the approval. Keep the new wallet even if a reply is lost. Resolve the GUID to check which credential the network committed before retrying.
- For recovery the agreed signer approves in place of the lost key. The [recovery example](../../tests/acceptance/key_recognition.rs) removes Mira's wallet, tries an IDS approval, then obtains approval from the network wallet designated at enrollment. The network operator is trusted to decide when to sign. This arrangement gives it the power to replace a participant's key. An independent signer can be designated at registration.

The IRS checks both signatures and the expected revision under the same subject lock. On success only the credential revision advances. Stale changes fail. In the [screening example](../../tests/media/screen.py), Jo has a local registration at each of two networks. He signs a change for each network with the same replacement key.

### Obtain your key history

With an authenticated IRS circuit, call `Authority::key_history(&owner)` using the current signing key. The [directory](../../services/directory/src/history.rs) requires a local signed registration and the current local credential. Only that owner can fetch this answer. The reader link does not expose the operation. The [signed history](../protocols/authorization.md#directory-evidence) includes up to 16 changes. Longer histories fail export and remain eligible for ordinary resolution and key changes.

Publishing the answer lets a reader check every replacement from enrollment. A routine rotation leaves the recovery signer private. After recovery the answer includes the original signed registration and the recovery approval, revealing who approved the change. A new credential lookup alone cannot show whether the prior owner or a recovery signer authorized a replacement.

## Freshness and history

A [local status decision](../decisions/0091-subject-status.md) changes admission independently of recognition. `Directory::admission_credential` checks both against the same subject snapshot. Suspension and expulsion stop the caller or service at the next fresh check. Credential lookup can still establish who signed a record. Existing placements remain in force. A [suspended subject](../applications/tn-node.md#suspend-a-local-identity) cannot renew enrollment, change keys, update service routes or request new placements. Only the enrolling authority can reinstate participation. Expulsion is permanent for the GUID.

The directory lookup snapshot is the cutoff. An operation already checked can finish. New introductions and ordinary circuit dispatches recheck the caller and service. The network permits [public mirror queries](../decisions/0048-public-query-admission.md) on an established Directory circuit for up to 60 seconds per admission. An unavailable directory stops those checks. Each new descriptor publication requires a fresh signed answer for the exact public assignment.

The [IDS](../../services/identity/src/lib.rs) retains the descriptor, lookup, signed answer and an acceptance signed by the host over the two envelope digests. To verify an old publication, supply its network pin, provider pin and expected subject to `Publication::verify`. This establishes which key and assignment the provider attested to when it admitted the descriptor. A signature by a former key alone cannot establish when a record was accepted. Provider testimony depends on the operator keeping an honest history.

## Route two private calendars

Mira keeps household appointments with the family cooperative and production bookings at the studio. Both collections accept `calendar/event/1`. The directory stores one explicit assignment for each collection. The [calendar client](../../tests/acceptance/collection_resolution.rs) chooses the destination locally, then asks the IRS about that address alone.

| Request | Who can ask | Information in the signed answer |
| --- | --- | --- |
| Key | Public | Subject credential, its revision and current signed service registrations |
| Public descriptors | Public | Credential plus assignment for the subject’s public collection |
| Private calendar | The owner, the assigned IDS, the network operator or an explicitly permitted reader | Credential plus that calendar’s assignment, including the provider credential, access point and independent revision |

The [network operator](../../services/directory/src/lib.rs) uses `service-fixture operator assign HOME SUBJECT NAME LOCATOR` for a first assignment only. Use the subject’s public credential file, the exact collection name and a JSON [locator](../protocols/authorization.md#directory-evidence). The expected revision is zero. Moving an existing collection requires [a verified handoff](identity.md#move-a-collection-and-reopen-it).

Retry `assign` with the original locator or `service-fixture operator switch HOME HANDOFF` with the original file. For each collection the IRS accepts one first assignment and one handoff per source assignment revision. Both signed statements in the handoff must match, even when two transfers name the same destination. The IRS checks current recognition of the subject. For a switch it also checks the replacement credential and resolves the collection without conflict.

The [retry tests](../../services/directory/src/retries.rs) move a collection from one provider to another and back. The first switch still returns its signed revision 2 while a fresh lookup shows revision 3. The directory retains these decisions for the lifetime of the subject journal. Resolve again before acting on a recovered reply.

Use `service-fixture operator permit-lookup HOME SUBJECT NAME READER --operation ID` to allow a reader to locate the collection. To remove permission, append `--withdraw` and choose another ID. Record a fresh UUID with each instruction before dispatch. Both commands print the network's signed `irs/lookup-permission/2` decision with `operation, collection, reader, allowed, revision`. The collection includes the subject. The revision counts changes for this reader and collection from zero for default denial.

If the reply is lost, repeat the command with its original ID. Within that subject's directory history an ID identifies one collection, reader and decision. Changing any of them conflicts. An earlier approval can return the original signed receipt even after a withdrawal. The withdrawal stays in force.

The operator grants circuit admission separately. The IRS checks the authenticated caller, credential and placement in one subject snapshot. Somebody who can locate the studio still needs a grant there to read even one booking. An unpermitted caller cannot distinguish a private collection from a guessed address.

Use [`Authority::open_collection`](../../crates/trust-client/src/routing.rs) with an operator attachment and a wallet. A signed introduction to the pinned network opens an encrypted query circuit. The SDK sends a fresh `Lookup` on that circuit and verifies the signed answer against the request and the network pin. It opens a second circuit directly to the assigned IDS. On every request the host asks the directory again using its own wallet. A submission includes the selected provider and assignment revision. A failed lookup, stale revision or unavailable host stops the write.

The [operator fixture](../../tests/acceptance/resource_operators.rs) provisions distinct homes for a network and two IDS hosts, enrolls their keys and starts three processes with `service-fixture operator serve`. The IRS can still rotate Mira's key with both hosts stopped. After restart the hosts reject edits signed by her former key. Old entries verify against retained acceptance evidence. An unavailable studio leaves the household subscription running. A contradictory peer record cannot redirect the failed write or override a local key rotation.

```sh
cargo test --locked --offline --test spec -- --input features/network/collection_resolution.feature
```

The [three scenarios](../../features/network/collection_resolution.feature) exercise destination selection, partial results and the outage. See [how to choose sources](identity.md#choose-a-destination-and-combine-results).

## Rediscover your collections

Call `Authority::assignments(&wallet, after)` over an authenticated circuit to the network. The IRS compares the caller with the subject's recognized credential in the same snapshot. Permission to locate one collection cannot authorize enumeration. The public lookup endpoint has no listing operation.

The request contains `nonce, subject, after`. The signed `irs/assignments/1` response contains the SHA-256 of the compact request JSON, the owner credential, up to 16 entries ordered by collection GUID, and an optional next GUID. Pass that last GUID as the exclusive lower bound. An entry is either an assigned locator and revision with its collection ID, or an unresolved ID. Resolve placements again before use. Each page observes an independent snapshot, so refresh from the beginning to include additions before the last boundary.

The [participant client](../applications/tn.md) gets names from the assigned IDS. A provider outage can leave an assignment visible without a name.

## Disclose one public placement

An authenticated owner can clear one locally issued assignment with `Authority::disclose_placement`. The decision compares the full assignment with the current subject snapshot. A provider move takes the new route out of public lookup until another disclosure. A lookup by subject alone returns local credential recognition. A lookup by subject and collection additionally requires the cleared placement. Neither returns other routes, assignments or scoped peer registrations. Only the local recognition and disclosed placement can supply the answer. The network signs a challenge and a five-minute observation window. See [public copies](identity.md#release-an-exact-public-edition).
