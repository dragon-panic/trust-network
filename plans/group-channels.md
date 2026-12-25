# One workshop, one channel, two ways to follow it

**Proposed implementation plan · 24 December 2026** · [Communities](../docs/design/trust-network-communities.md) · [Identity and federation](../docs/design/trust-network-design.md#identity-scope-federation-and-conflict) · [Publishing](../docs/design/trust-network-publishing.md) · [Leaving](../docs/design/trust-network-relationships.md#the-test-of-control-is-leaving)

**Implementation handoff · 24 December 2026** · The checklist below preserves the original design questions. Start with the [operator and client walkthrough](../docs/applications/channels.md), the [protocol](../docs/protocols/channels.md) and the [measured trials and final exercise](../docs/experiments/channels.md). The signed clients refresh known sources on demand. The SDK exercises [watch recovery](../docs/experiments/topic-watch.md) and the [workshop screening](../docs/protocols/channels.md#retain-one-screening). [Visiting seats](../docs/applications/federation.md) use the local Service Host adapter.

On Thursday the workshop in Oaxaca watches Mira’s video about keeping water on a hillside. On Friday she posts a photograph in the class’s private `#water` channel. The new ditch has carried half the runoff into her neighbor’s kitchen. Jo replies from the field. Lee has no connection until next Thursday.

Mira wants the class to keep the video. On Monday she withdraws the photograph. When Lee returns, he should be able to follow the discussion around the missing picture and play the video from the drive in the back room. Jo still has the copy he deliberately saved.

**Build this twice over the same records.** Start with a group feed in Publisher and Reader. Then use a small Chat application for the conversation while the rain is falling. Switching clients should preserve the authors, replies, permissions and withdrawals. Measure what each experience costs the participants and the workshop.

## Establish the workshop network

Start with three independent participant installations. Mira already has a personal network. Give her a **Create network** action for the workshop. Let her choose existing infrastructure, establish the workshop’s authority, enroll its founder, create Thursday Class and invite Jo and Lee. Count the approvals, credentials, provider agreements and processes this requires. Repeat with a single member as a personal network.

Give each participant a **fresh local GUID and credential for each network**. A person can have several personas within one network. Resolve every subject against the pinned network authority. Two issuers can happen to use the same GUID without establishing any relationship. A local name or a matching number cannot select a credential in another network.

| Who controls it? | What they keep |
| --- | --- |
| Workshop network identity | The signed `tn/channel/1` definition, delegated administration and moderation decisions |
| Thursday Class identity | Its signed `tn/group/1` membership claims and authority to administer them |
| Mira’s workshop identity | Her contributions, photograph and release terms in her assigned Identity Data Service (IDS) |
| Jo’s workshop identity | His reply stream, private follows, reading position and any copies he chooses to keep |
| Workshop’s storage supplier | The video inventory under a separate retention agreement |

Run two authors at different IDS providers in the workshop. Let one provider also serve Mira’s personal network under a separate local registration and assignment. Her personal books stay there. Posting in the workshop requires no enrollment in another student’s personal network. A private personal work needs an explicit decision to release a copy into the workshop. Preserve the original attribution when authorized to disclose it.

## What changes in the current design?

| Starting point | Proposed change to test |
| --- | --- |
| [IRS recognition and placement](../docs/decisions/0005-collection-resolution.md), [personas](../docs/decisions/0014-personas.md) and [peer recognition](../docs/decisions/0026-scoped-federation.md) | The Identity Resolution Service (IRS) recognizes local participants. A peer can supply evidence for enrollment and synchronization. The destination issues its own decisions. |
| [Signed grants and roles](../docs/protocols/authorization.md#signed-claims) and [restricted circuits](../docs/decisions/0075-profile-capabilities.md) | Bind authorization to a network and allow a grant to name the members of a local group. Keep the actual caller, role definition, scope and circuit limits explicit. |
| [Ordered contributions](../docs/decisions/0073-ids-contributions.md) | Try one stream per author and channel. Each author signs their own records. Independent providers can accept concurrent posts without competing to rewrite one community document. |
| [Directory records](../docs/decisions/0033-record-directory.md) and [private follows](../docs/decisions/0046-publications.md) | Add a general topic watch and recovery of missed changes. Reader assembles the conversation. A curated edition can still cite selected contributions. |

These are proposals. Keep the current contracts and guides accurate as each part ships. Before changing signed formats or decision ownership, record the proposed changes under [the ADR process](../CONTRIBUTING.md#record-architecture-decisions). Identify the affected decisions and link replacements both ways when adopted. Update the [main design](../docs/design/trust-network-design.md), SDK, services, clients, independent vectors and fixtures together under [the pre-release policy](../docs/decisions/0006-pre-release-compatibility.md).

## 1. Prove that authority stays local

- [ ] Start with the [two-network persona cases](../features/applications/personas.feature) and [key recognition cases](../features/network/key_recognition.feature). Enroll Mira separately at Home and Workshop. Switch networks with a draft open and a signature pending. Bind drafts, handles, grants, evidence caches, follows and cursors to the selected network and identity. Refuse stale approvals.
- [ ] Deliberately provision overlapping subject and service GUIDs at two independent networks. Try the same item key, group name and role at both. Verify that an introduction, grant, membership assertion or withdrawal from Home cannot authorize or change anything at Workshop. Rotate one local credential and move one collection independently.
- [ ] Keep invitation and initial enrollment possible before local recognition. A public preview or a temporary introduction gives no membership. Keep the link between local identities private unless the participant explicitly shares it.

**Pass when** both networks can use the same physical provider, either can operate while the other is down and no ordinary workshop operation contacts a personal network for permission.

### Suspend one workshop identity

Give the operator a single **Suspend in Workshop** action. Record a signed, revisioned status change against the local IRS subject. Keep the GUID reserved, the credential history verifiable and the collection assignments intact. The network can still say who signed Friday’s post while refusing to let that identity act on Monday.

- [ ] Give Jo two group memberships and an independent item grant. Suspend his workshop identity with Chat open. Refuse new introductions and the next ordinary post, read or poll on existing circuits, including the direct grant. Leave his personal network usable. Compare with removing him from Thursday Class alone, which leaves the independent grant usable.
- [ ] Apply the [admission cutoff](../docs/services/directory.md#freshness-and-history). An operation already checked can finish. Test the [public Directory exception](../docs/decisions/0048-public-query-admission.md) separately. Earlier downloads and known group keys survive. Use the channel rotation exercise for future disclosures.
- [ ] Restart, retry enrollment, attempt a key rotation and replay a sponsor update. None may clear the suspension. Require an explicit local reinstatement decision and show which still-live grants would resume. Test permanent expulsion separately, including how the workshop handles a fresh application from the same person.

## 2. Give a group a role on one resource

Extend the [editor and reader scenario](../features/services/authorization.feature) first. Require explicit reading grants. Give Jo a personal right to query the edition. Give members of Editors the existing role for submitting an owner-signed edition and following releases.

- [ ] Version the [grant contract](../crates/trust-protocol/src/authorization.rs). Distinguish `Identity(group)`, which authorizes the group itself, from `MembersOf(group, direct)`, which qualifies individual callers. Authority to represent the group takes its own delegation. Pin the signed role and exact service, profile, scope and expiry. Each service profile declares which subject forms and evidence it accepts.
- [ ] Try a `group/1` profile beside the IDS. Support conditional admission and removal, checking one member, checking a bounded set of candidate groups, listing the roster and following changes under separate permissions. Have the group sign its roster. Start with a group signer approving the exact change. Keep that credential out of the instructor’s application. Test replacing the administrator without replacing the group.
- [ ] Filter live grants by target and operation before checking membership. Check the circuit ceiling first. Try an indexed local lookup, then a second IDS in the same network with a fresh membership check or expiring evidence. Specify the cutoff for each. Keep remote calls outside journal locks. Recheck relevant local state at commit. An unavailable membership answer supplies no authority. An independent valid grant still works.

**Pass when** removing Jo stops the next dependent submission and poll on an open circuit at the agreed cutoff. His personal query survives restart. Withdrawing the group grant stops all who depended on it. Replaying old evidence restores neither right. Verify that a member can check eligibility without seeing the class roll.

## 3. Make a private channel work between two authors

- [ ] Let an instructor create `#water` under workshop authority. Give the descriptor a stable address, revision, group and policy references, discovery provider, opaque topic, ordering and retention terms. Protect the current topic and group key material with the channel’s read policy. Separate any public description. Have the workshop signer validate the delegated fields before signing the exact revision. A moderator editing the title cannot change the grants or appoint herself administrator.
- [ ] Give Thursday Class members permission to read the channel, follow activity and contribute. Give instructors separate moderation rights. Exercise [lookup, circuit admission and item access](../docs/decisions/0025-item-readers.md) independently at each author’s provider. Check permission to post to this channel at the author’s IDS when accepting a contribution. Preserve acceptance evidence so Friday’s valid post remains attributable after Monday’s removal.
- [ ] Bind each contribution to the channel, author, stable stream, event identity and optional reply target. Preserve the stream across provider handoff. Give a work an address independent of its first announcement. Compare the [current address derivation](../src/publications/work.rs) with creation before choosing a destination. Pin the revision being discussed.
- [ ] Encrypt private messages and attachments for the permitted audience before storage. Keep the retractable photograph in a separately retrievable item. A history page can retain its reference. After withdrawal, verify that replay, historical reads and range requests cannot fetch the original bytes from the source. A tombstone that only hides a still-readable attachment fails this test.
- [ ] Start with two known sources and explicit refresh. Keep source order and reply links. Define a deterministic merge for concurrent events using stable identifiers as a tie-breaker. Handle missing parents and malformed cycles with bounded work. Readers with the same visible events should agree after reconnect. Compare a single authoritative IDS order only for a channel whose terms require it.
- [ ] Save the [operation identity](../docs/decisions/0074-command-idempotency.md) before dispatch. Interrupt storage, acceptance and announcement separately. Show “accepted, announcement pending” when appropriate. A retry after restart produces one contribution. Two deliberate sends of the same words produce two.

**Pass when** fifty messages leave the descriptor revision untouched. A reply can arrive before its parent. Hiding a post changes the moderated view, withdrawing the original ends new retrieval at the source, and retiring the channel ends participation. Exercise all three independently. Keep the channel identifier when the instructor leaves and check that the former instructor can no longer moderate.

## 4. Catch up after a missed week

Use the [record Directory](../docs/services/record-directory.md) to tell readers which sources have news. The IRS still decides recognition and placement. A Directory entry supplies a hint. The source checks retrieval rights and serves the signed events.

- [ ] Add a versioned subscription to an opaque topic. Compare periodic lookup, a live watch and an authorized shared watch by an IDS. Keep authority to announce, observe, fetch, decrypt and mirror separate. Verify source and channel before accepting a hint. Bound work caused by unrelated announcements.
- [ ] Advertise a channel-specific position or opaque change marker. Keep private collection indexes private. Save a cursor per source only after verifying the relevant page. Resume after duplicate, late and missing notices. Mark gaps when a source is unavailable or a cursor has expired. Recover from an authorized snapshot where possible.
- [ ] Have Jo read through event 48. Withdraw the photograph from event 47 by appending a tombstone at 49. Jo sees the change without another post. Lee starts at 45 and returns a week later. He can still follow the replies around 47. A reply or automatic preview must never silently republish the picture.
- [ ] Stop the Directory, keep a known source reachable and replace the Directory. Test recovery through renewed announcements and saved source references. Include a previously unknown silent author whose record expired. Show incomplete coverage where discovery cannot recover that author. Test an authorized source list if the workshop promises complete history.

The current Directory allows 64 local records per key and a maximum lifetime of one day. Try 65 independent publishers before claiming support for 100. Compare per-author announcements with provider aggregation across 12 providers. Measure slot refusals, renewals, watches, lookups, bytes and missed events separately from content delivery.

## 5. Remove a member and change the keys

Start with a trusted channel IDS that checks current eligibility before releasing protected channel fields. Record which operators can read the keys. A member who already knows the topic can observe publisher identities and timing even when the payload is encrypted. Accept that exposure in the initial trial and show it at setup.

- [ ] Remove Jo while he has a channel read open. Check alternate membership paths and independent grants. Deny the next dependent key read at the stated cutoff. Give the administrator separate choices to rotate content keys and the discovery address. Keep the channel address stable. Never publish the replacement secrets through the old topic.
- [ ] Race removal against rotation. For immediate exclusion, require current membership at release and suspend new protected publication while the transition is unresolved. For cached evidence, measure the permitted delay. Reconnect Mira’s offline publisher with stale settings. Require a current authorized refresh before it sends the queued photograph under the new terms.
- [ ] Admit a newcomer. Test access to back issues separately from future posts. Preserve [continuous membership rules](../docs/decisions/0069-community-access.md) where promised. A new key cannot recall an earlier download. Require explicit authorization for a community mirror, Archive retention or republication.
- [ ] Have Mira authorize the workshop to keep the video and serve it to the class for a stated term. Verify [the complete inventory](../docs/decisions/0045-archive-graph-orders.md), signed edition, playback rights and access to the required keys independently. Decline the same arrangement for the photograph. Inspect the drive for unintended thumbnails and quoted copies.

**Pass when** the removed reader cannot retrieve the new secrets through the old grant. An authorized offline reader can resume. The workshop can still serve the retained video after Mira goes offline. In particular, test the dependency on the publisher’s live IDS in [today’s community desk](../docs/applications/communities.md#change-access). Exercise a separately authorized workshop release with its own assignment and key access for the retained copy.

## 6. Compare the two applications

Run the same Friday exchange through both clients. Use [Resources and the host chooser](../docs/design/trust-network-desktop.md#the-browser-manages-resources) to open the same channel in either. Keep private keys, service connections and trusted audience confirmation in the [host and agent](../docs/decisions/0030-local-application-authority.md). A public composer approval from [ADR 0083](../docs/decisions/0083-feed-setup.md) cannot authorize a private channel operation or the reverse.

| Trial | Participant task | Measure |
| --- | --- | --- |
| Group feed in Publisher and Reader | Follow privately, read a week in one sitting, correct a post, pin the original, save a video and return with a different reader. | Cold and repeat refresh bytes, pages and lookups, missed entries, duplicate alerts, unexpected attachment fetches and preserved read positions |
| Chat in a separate signed application | Exchange short messages concurrently, reply during a burst, disconnect mid-send, resume and moderate a live thread. | Median and 95th percentile time from send to visible reply, signing prompts, idle traffic, queue growth, retries and time to observe removal |

Start with three people. Replay identical traffic with 10 and 100 writers and report which participants were simulated. Compare against direct polling of known sources. Keep the feed useful with live watches disabled. Cancel a watch without leaving the group. Replace Chat without changing the group, service contracts or history. Add a dedicated channel service only if a measured requirement calls for a new authority.

## 7. Bring a visitor in through federation

Run the workshop first with ordinary invitations. In a fresh run let a neighboring cooperative sponsor Lee’s first visit. Rework the [federation cases](../features/network/federation.feature) that currently let a recipient rely directly on imported credentials and placements.

- [ ] Give a synchronizer a narrow agreement to provision workshop identities and maintain Visiting Students. It may run alongside the IRS or IDS or as a separate provider. Exchange the minimum approved evidence. Lee establishes his destination credential. Retry a lost enrollment reply without creating a second identity or membership.
- [ ] Compare first-use provisioning with synchronization of changes. Bind each mapping to both pinned networks, local subjects, issuer, purpose, revision and expiry. Keep it private. For voluntary continuity, try reciprocal signed `tn/identity-link/1` statements verified in their respective networks. A link alone conveys no rights.
- [ ] Disconnect the cooperative. Measure ordinary reads with zero foreign authorization calls. Expire the sponsorship locally, replay an old update and then reconnect. End only the derived membership. An independently granted workshop seat and Lee’s personal network survive.
- [ ] Try direct membership first. Then explicitly allow local nested groups for channel readers. Give Lee two paths to membership, remove one, introduce a cycle and exhaust a traversal budget. Compare bounded traversal and an incrementally maintained local index. Measure lookup and update costs, memory and withdrawal delay. Keep foreign groups outside traversal.

## Verification and handoff

Begin with the collision and editor cases in steps 1 and 2. Keep [current authorization tests](../tests/integration/authorization.rs) as controls. Add scenarios with their step implementations and independent encodings with each new signed contract. Use [the contributor checks](../CONTRIBUTING.md#choose-checks) and [offline launcher](../tests/sandbox/README.md) from the repository root.

```sh
cargo test --locked --offline -p trust-tests --test authorization --test identity_resources
python3 -B tests/sandbox/build_spec.py --apps
"$HOME/.local/bin/tn-ipc-test" spec features/applications/personas.feature features/network/federation.feature features/services/authorization.feature
"$HOME/.local/bin/tn-ipc-test" spec features/services/contributions.feature features/services/record_directory.feature features/applications/publications.feature
"$HOME/.local/bin/tn-ipc-test" spec features/services/channels.feature features/network/key_recognition.feature features/applications/personal_network.feature
"$HOME/.local/bin/tn-ipc-test" spec --development
"$HOME/.local/bin/tn-ipc-test" apps channels
"$HOME/.local/bin/tn-net-test" probe mixed
"$HOME/.local/bin/tn-net-test" desktops-check veth
```

These commands cover existing behavior. Add the new paths as they land and check the scenario counts. Exercise both signed clients with the [application checks](../tests/application-runtime/) and extend the [three-desktop lab](../tests/netlab/README.md#try-three-live-desktops) to carry the channel traffic. Rebuild and run the affected protocol workload alongside the network probe. Record measurements, failure cases and disclosure costs in [experiments](../docs/experiments/).

**Final exercise.** Replace the instructor and [move Mira’s collection](../features/network/collection_exit.feature) to a new IDS. Turn off her laptop. Leave the replacement IDS online. Bring Lee back after a week with a different reader. He should be able to explain who withdrew the photograph, who kept the video and why the new instructor can moderate the same channel. Then disconnect Mira’s IDS too. The workshop’s retained video should still play. Report the missing source separately from a verified withdrawal.
