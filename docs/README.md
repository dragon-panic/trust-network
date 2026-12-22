# Trust Network documentation

[Project overview](../README.md) · [Run your own network](../GETTING_STARTED.md) · [Build a standalone application](applications/first-application.md) · [Contribute to the implementation](../CONTRIBUTING.md)

To try one thing, [publish a Friday invitation](../GETTING_STARTED.md#publish-a-friday-invitation) after saving your first note, [transfer a file](../applications/trust-share/README.md#run-a-transfer) in a disposable lab or [run a scenario](../CONTRIBUTING.md#make-a-small-change) with existing steps.

## Read the design

Start with [The Trust Internet](trust-network-design.md) for the institutions, protocol and economic questions. The companion essays follow those questions from a person's relationships to the infrastructure a community hires.

| Question | Read |
| --- | --- |
| How would I use these services together? | [A desktop of your own](trust-network-desktop.md) · [Offline prototype](../site/desktop/index.html) · [Desktop trial](experiments/local-applications.md#portable-desktop-trial) · [Consolidation plan](../plans/application-consolidation.md) |
| Can I write my own application host? | [Build a portable editor](applications/portable-guest.md) · [Host specification](architecture/host-interface.md) · [WebAssembly types](../applications/guest-kit/wit-host/host.wit) · [Compatibility cases](architecture/host-interface.md#a-small-compatibility-test) |
| What can I keep when I change applications or providers? | [A network of your own](trust-network-relationships.md) |
| Can a small audience support a publisher? | [Publishing on the Trust Network](trust-network-publishing.md) |
| Who chooses the rules, negotiates the deal and does the work? | [Communities, markets and services](trust-network-communities.md) |
| How could several operators carry one conversation? | [Connectivity proposal](trust-network-connectivity.md) and [current transport](architecture/transport.md) |
| Who bears the cost when five groups need the same link? | [Resources and allocations proposal](trust-network-resources.md) and [virtual link trials](experiments/virtual-links.md) |

## Documentation map

| Directory | Question it answers | Start here |
| --- | --- | --- |
| [`protocols/`](protocols/) | What must independent participants agree on to interoperate? | [Service profiles](protocols/service-profiles.md), [publication proofs](protocols/publications.md), [Merkle editions](protocols/merkle-archives.md), [authorization](protocols/authorization.md), [private values](protocols/private-collections.md), [recovery exchanges](protocols/recovery.md) and [participant backups](protocols/backup.md) |
| [`architecture/`](architecture/) | How do the parts fit together? | [Connection methods](architecture/transport.md), [follow a file inspection](architecture/service-composition.md) or [explore the Rust workspace](architecture/workspace.md) |
| [`services/`](services/) | What does a particular service provide and guarantee? | [IRS](services/directory.md), [record directory](services/record-directory.md), [identity data](services/identity.md), [Archive](services/archive.md), [live transit](services/transit.md) and [recovery providers](services/recovery.md) |
| [`applications/`](applications/) | How does someone use these services to accomplish something? | [Share personal files](applications/files.md), [manage club access](applications/communities.md), [use tn](applications/tn.md), [publish and follow field notes](applications/publications.md), [join another network](applications/invitations.md), [recover after a loss](applications/recovery.md), [print a recovery drill](applications/recovery-drill.md), [recognize a peer record](applications/federation.md), [keep selected values private](applications/private-collections.md), [manage signing keys](applications/signing-agent.md), [use a password vault](applications/passwords.md), [try the local runner and offline player](applications/tn-app.md), [build a screening room client](applications/first-application.md) or [publish a post and a recording](applications/tn-app.md#publish-a-post-and-a-recording-together) |
| [`decisions/`](decisions/) | Why did we choose this architecture? | [Browse decisions by topic](#architectural-decisions) |
| [`experiments/`](experiments/) | What have we tested, and what did we learn? | [Offline test timings](experiments/offline-tests.md), [virtual links](experiments/virtual-links.md), [publications and live reader costs](experiments/publications.md), [block market measurements](experiments/block-market.md), [Merkle seeks and recovery](experiments/merkle-archives.md), [Archive tracking under load](experiments/archive-trackers.md), [Local Wasm, isolated media and offline playback](experiments/local-applications.md), [moving a watchlist](experiments/identity-resources.md), [media delivery and recovery](experiments/media-hardening.md), [independent operators](experiments/media-operators.md), [a screening after the organizer leaves](experiments/kerux-exit.md) and [pricing experiments](experiments/kerux-experiments.md) |
| [`research/`](research/) | Which alternatives are worth testing, and what can we learn from other systems? | [A browser for Trust Network applications](research/README.md) |

The [experiment guide](../experiments/README.md) explains how to reproduce the trials. See [Milestones](../MILESTONES.md) for acceptance criteria and results.

## Architectural decisions

- **Workspace and contracts**  [Workspace boundaries](decisions/0001-workspace.md), [offline acceptance programs](decisions/0054-offline-acceptance-programs.md), [application checks](decisions/0065-application-checks.md), [independence from experiments](decisions/0071-ordinary-checks.md), [DDD and CQRS](decisions/0002-ddd-cqrs-event-sourcing.md), [authorization intent](decisions/0003-authorization-intent.md), [typed resources and extensions](decisions/0004-profile-resources.md), [key recognition and collection assignments in the IRS](decisions/0005-collection-resolution.md), [pre-release compatibility](decisions/0006-pre-release-compatibility.md), [service revocation](decisions/0007-service-revocation.md)
- **Participant and resources**  [participant client](decisions/0008-participant-client.md), [collection discovery](decisions/0009-collection-discovery.md), [portable schemas](decisions/0010-portable-schemas.md), [resource links](decisions/0011-resource-links.md), [action execution](decisions/0012-action-execution.md), [participant key custody](decisions/0013-participant-signing-agent.md), [personas](decisions/0014-personas.md)
- **Personal network and custody**  [personal networks](decisions/0015-personal-network.md), [context preferences](decisions/0016-context-preferences.md), [private collections](decisions/0017-private-collections.md), [scoped readers](decisions/0018-private-readers.md), [recipient packages](decisions/0019-recipient-packages.md), [software key backups](decisions/0020-software-key-backups.md), [password custody](decisions/0021-password-custody.md), [verified private checkpoints](decisions/0022-private-checkpoints.md)
- **Connections and peers**  [connection methods](decisions/0023-connection-methods.md), [transport comparison](decisions/0056-transport-comparison.md), [routed destinations](decisions/0050-routed-destinations.md), [service transport](decisions/0051-service-transport.md), [invitations](decisions/0024-invitations.md), [reader attachment](decisions/0052-reader-attachment.md), [transit authority](decisions/0053-transit-authority.md), [item readers](decisions/0025-item-readers.md), [scoped federation](decisions/0026-scoped-federation.md)
- **Recovery**  [recovery agreements](decisions/0027-recovery-service.md), [local recovery](decisions/0028-local-recovery.md)
- **Discovery**  [IRS resource storage](decisions/0049-irs-resource-store.md), [Public Directory mirrors](decisions/0047-public-mirrors.md), [public query admission](decisions/0048-public-query-admission.md), [resolved lookups in a record directory](decisions/0033-record-directory.md), [IRS service registration](decisions/0035-irs-service-registration.md), [Archive intermediaries](decisions/0039-archive-intermediaries.md), [group disclosure](decisions/0040-archive-group-disclosure.md), [Archive payments](decisions/0041-archive-payment-evidence.md), [Archive trackers](decisions/0042-archive-trackers.md), [publisher time](decisions/0055-tracker-time.md), [Merkle editions](decisions/0043-merkle-editions.md), [Merkle subarchives](decisions/0044-merkle-subarchives.md), [Archive graph orders](decisions/0045-archive-graph-orders.md)
- **Applications**  [Publication and discovery](decisions/0046-publications.md), [desktop publication access](decisions/0063-publication-access.md), [release recovery](decisions/0067-publication-release-recovery.md), [individual works](decisions/0068-individual-works.md), [community access](decisions/0069-community-access.md), [shared WebM delivery](decisions/0070-webm-delivery.md), [original WebM editions](decisions/0029-kerux-webm.md), [screening approvals](decisions/0062-screening-approval.md), [parts orders](decisions/0064-parts-orders.md), [local application authority](decisions/0030-local-application-authority.md), [desktop navigation](decisions/0059-desktop-navigation.md), [replaceable desktops and intents](decisions/0057-desktop-intents.md), [portable host interface](decisions/0058-portable-host-interface.md), [application sandbox](decisions/0060-application-sandbox.md), [IDS shares and the Archive block market](decisions/0031-stream-shares.md), [large IDS resources](decisions/0032-ids-stream-references.md), [sandbox storage](decisions/0034-sandbox-storage.md), [private files and publications](decisions/0036-local-file-resources.md), [desktop file access](decisions/0061-desktop-file-access.md), [playback position](decisions/0066-playback-position.md), [custody signing](decisions/0037-custody-signing.md), [operator payload recovery](decisions/0038-operator-payload-recovery.md)

## Where to put a document

Keep the project invitation in the root README, the participant and operator walkthrough in `GETTING_STARTED.md` and shared development practices in `CONTRIBUTING.md`. Put application developer tutorials in `docs/applications/`.

Choose the directory by the question the reader brings. For example, the protocol defines how to describe a permission. The Archive guide explains why a verified block delivery can earn a fee. The file inspection walkthrough shows how the archive, runner and payment provider work together.

Name each service guide `docs/services/<name>.md` after its implementation in `services/<name>/`. For example, [`archive.md`](services/archive.md) covers [`services/archive/`](../services/archive/). Link to the guide from the service README.

Keep current rules in the guide where readers need them. Record the reasons for lasting design choices in [architecture decisions](decisions/). Keep history and migration instructions in dedicated documents such as the [migration inventory](architecture/migration.md).

### Working plans

Keep a short task list with the work itself. When a plan needs to survive a handoff or span several changes, keep it in `plans/` at the repository root. Put the sequence of work, draft scenarios and completion criteria there. Keep `docs/architecture/` focused on how the running system fits together.

As each part ships, update its guide and add runnable scenarios under [`features/`](../features/). Keep lasting decisions in [ADRs](decisions/) and verified results in [experiments](experiments/) or [milestones](../MILESTONES.md). Retire the plan when the work ends. Readers should be able to use the system without it.
