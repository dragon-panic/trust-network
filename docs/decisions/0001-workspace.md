# 0001. Use a Rust workspace with an SDK at the root

Accepted on 2026-12-12.

[ADR 0087](0087-application-builds.md) separates native participant programs and reference applications.

[ADR 0006](0006-pre-release-compatibility.md) supersedes the requirement to preserve formats, switches and test vectors across builds.

A file reader needed to link a package containing all provider implementations and Kerux. A household renewing delivery imported a media module. The original lab also combined network access with the ability to create every participant's wallet. This made it difficult to tell whether an ostensibly independent client actually depended on the demonstration.

## Decisions

- Keep the root package `trust-network` small. It exports identities, signing, framing, public attachment and directory clients, order and payment records, and archive receipts. Keep provider state and the event store outside the SDK dependency graph.
- Split service code by the authority responsible for a decision. A stateless decision such as signing an arbitration ruling can be a library. The host determines process boundaries. Splitting a crate imposes no extra network hop.
- Put shared signed records below the provider using them. An auditor can verify an inventory without building an archive. Payment can interpret an order without accepting one or reading an object. A service may depend on a reusable capability, and Cargo enforces an acyclic graph. The [metadata check](../../tests/architecture/check.py) enforces the remaining direction and isolation rules transitively.
- The legacy `trust-share` executable lives in the CLI package because its `init` command provisions a lab. Its application library, Kerux, the calculator and the SDK have no dependency on provisioning. Use `cargo run --bin trust-share -- …` to select the wrapper. The Kerux executable owns its operator command and composes existing service handlers.
- Keep the existing local installation profile. An operator installation opens its own `wallet.json` and validates its credential. A local demonstration uses named wallets in its explicitly provisioned home. The [isolation trial](../experiments/kerux-exit.md) tests process access separately from Rust dependency boundaries.
- Preserve original schema strings, enum tags, JSON field order, signature domains, stream directory names and experiment switches. Some reusable types still carry a historic Kerux or Trust Internet label on the wire. Changing those labels requires a protocol migration. Projected aggregates supply their original identity explicitly so a Rust module move leaves the cache key unchanged.

## Consequences

A contributor can build a payment provider or an application in isolation. A change to a public signed record affects several packages and requires the original interoperability vectors. The extra manifests and the independent client lockfile add maintenance work. A change that introduces a dependency cycle is a reason to examine which actor owns the shared record. Extracting that record or passing a client into the operation usually resolves the cycle.

The former Rust import path `trust_internet::*` has retired. External clients use `trust_network`. Provider authors depend directly on the package implementing the service. [Test support](../../tests/src/lib.rs) groups imports for existing scenarios and has no production consumers.
