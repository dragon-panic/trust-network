# Trust Network documentation

[The Trust Internet](trust-internet-design.md) describes the design, the economics of cooperation between independent providers and the questions still open. To run the Rust implementation, start with [Build and test](../README.md#build-and-test-on-linux) or [transfer a file](../README.md#run-a-transfer).

## Documentation map

| Directory | Question it answers | Start here |
| --- | --- | --- |
| [`protocols/`](protocols/) | What must independent participants agree on to interoperate? | [Service profiles](protocols/service-profiles.md) and [authorization](protocols/authorization.md) |
| [`architecture/`](architecture/) | How do the parts fit together? | [Follow a file inspection](architecture/service-composition.md) or [explore the Rust workspace](architecture/workspace.md) |
| [`services/`](services/) | What does a particular service provide and guarantee? | [Archive](services/archive.md) |
| [`applications/`](applications/) | How does someone use these services to accomplish something? | [Build a screening room client](applications/first-application.md) or [stream a film with Kerux](applications/kerux-streaming.md) |
| [`decisions/`](decisions/) | Why did we choose this architecture? | [Workspace boundaries](decisions/0001-workspace.md), [DDD and CQRS](decisions/0002-ddd-cqrs-event-sourcing.md) and [authorization intent](decisions/0003-authorization-intent.md) |
| [`experiments/`](experiments/) | What have we tested, and what did we learn? | [A screening after the organizer leaves](experiments/kerux-exit.md) and [pricing experiments](experiments/kerux-experiments.md) |

The [experiment guide](../experiments/README.md) explains how to reproduce the trials. See [Milestones](../MILESTONES.md) for acceptance criteria and results.

## Where to put a document

Choose the directory by the question the reader brings. For example, the protocol defines how to describe a permission. The Archive guide explains why reading a block spends an allowance. The file inspection walkthrough shows how the archive, runner and payment provider work together.

Name each service guide `docs/services/<name>.md` after its implementation in `services/<name>/`. For example, [`archive.md`](services/archive.md) covers [`services/archive/`](../services/archive/). Link to the guide from the service README.

Keep current rules in the guide where readers need them. Record the reasons for lasting design choices in [architecture decisions](decisions/). Keep history and migration instructions in dedicated documents such as the [migration inventory](architecture/migration.md).
