# Guides

## One question at three levels

Start with [concepts](../concepts/README.md) for the people and the decisions they make. Read the [protocol and specifications](internals/README.md) for the data and rules independent programs share. Open the [reference implementation](implementation/README.md) to follow the code and run the examples.

| Question | 1. Concepts | 2. Protocol and specifications | 3. Reference implementation |
| --- | --- | --- | --- |
| Which Jo did Mira invite? | [Identity](../concepts/identity.md) | [Recognition and key changes](internals/identity.md) | [Verify a lookup](implementation/identity.md#verify-a-lookup) |
| What did Mira save? | [Resource and collection](../concepts/resources.md) | [Value schema](internals/data.md#what-is-a-schema) · [Signed record](internals/signed-statements.md) | [Inspect a record](implementation/data.md) |
| Which computer answers? | [Three desktops](../concepts/computers.md) | [Service discovery](internals/clients.md) · [Circuits](internals/connections.md) | [Connect two machines](implementation/README.md#from-one-machine-to-two) |
| Which service does what? | [Directory and storage](../concepts/services.md) | [Profiles and operations](internals/services.md) | [Build a Rust service](implementation/services.md) |
| Why did Jo’s read fail? | [Permissions](../concepts/permissions.md) | [Request and reply](internals/requests.md) · [Grant](internals/authorization.md) | [Trace the read](implementation/requests.md) |
| Can Jo change readers? | [Applications](../concepts/applications.md) | [Feed and follow](internals/applications.md) · [Verification examples](internals/interoperability.md) | [Wasm host](implementation/runtime.md) · [Try both readers](../applications/tn-app.md#publish-a-selection) |
| Can the growers introduce Sam? | [Federation](../concepts/federation.md) | [Peer evidence](internals/federation.md) | [Disconnect the sponsor](implementation/federation.md#disconnect-the-sponsor) |

[How people work together on a Trust Network](start-here.md) begins with a leaking irrigation pipe and two people who can help each other. Meet the people, see what they share and follow the decisions that let them cooperate. You can read it without installing anything.

## Administer a network

The [administrator’s guide to identity, groups and access](administration.md) follows a participant from enrollment through leaving a class. [Try the exercise with two personas](administration.md#try-it-with-two-personas), [trace a refused request](administration.md#trace-a-refused-request) or [resolve a disputed network GUID](administration.md#resolve-a-disputed-network-guid).

## Build an application

[Build, test and run a Trust Network application](application-development.md) takes a small Rust counter from its first unit test through a local installation, a second build and rollback. It also shows how to approach service access and publication.

| If you already have a project | Continue with |
| --- | --- |
| Build an existing Wasm application | [Reference applications](../../applications/README.md#build-one-application) |
| Pass a document between two applications | [Portable editor and caller](../applications/portable-guest.md#follow-one-turn) |
| Distribute a release | [Publisher walkthrough](../applications/publish-application.md) |
| Write a native program that uses the SDK | [Screening room client](../applications/first-application.md) |
| Change the runtime or test harness | [Contributor guide](../../CONTRIBUTING.md) |

[Documentation map](../README.md#documentation-map)
