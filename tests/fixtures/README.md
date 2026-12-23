# Test fixtures

The [test signer](applications/sign.py) uses a public seed to [reproduce the reviewed packages](../../applications/releases.md). The [sample bundle builders](application_bundles.rs) prepare editor releases and Archive material for acceptance tests. Neither belongs in a participant program.

The [desktop](../../docs/applications/tn-app.md#publish-a-post-and-a-recording-together) publishes posts and recordings. These fixtures provision disposable homes for testing delivery, accounting, delegation, resource moves and recovery. Keep their wallets and private shares inside the lab.

[Participants](participants.py) start the operator and signing agent with a finite number of approvals. The [recovery drill](recovery.py) runs them against independent providers. [Screening setup](screening.py) prepares disposable memberships and encrypted recordings. The [parts supplier](parts.py) and [season model](season.py) simulate prices and demand. The [publication client](publication.rs) drives the SDK from a separate executable.

The [acceptance builder](../sandbox/build_spec.py) enables the [process fixture](services/main.rs) explicitly. To build it independently run the following from the root.

```sh
cargo build --locked --offline -p trust-tests --features service-fixtures --bin service-fixture --bin trust-share -p trust-cli
target/debug/service-fixture --help
```

[Operator tests](../media/operators.py) run separate processes so a scenario can rotate keys, interrupt a payment or stop a supplier. The [watchlist](../src/media/watchlist.rs) exercises moving a signed IDS resource. Desktop reading state lives in the [reader](../../src/publications/reader.rs).

Only the playback trials pin the [cache reader](tn-source.rs) and [live delivery adapter](tn-screen.rs) in a test host. The two processes have different authority. Neither ships with the participant installation.

[WebM fixtures](../media) · [Independent operators](../../docs/experiments/media-operators.md) · [Indexed delivery](../../docs/experiments/media-indexed.md) · [Recovery](../../docs/experiments/media-hardening.md)
