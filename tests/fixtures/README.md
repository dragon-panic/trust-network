# Test fixtures

The [test signer](applications/sign.py) uses a public seed to [reproduce the reviewed packages](../../applications/releases.md). The [sample bundle builders](application_bundles.rs) prepare editor releases and Archive material for acceptance tests. Neither belongs in a participant program.

Use the [application studio](application_studio.rs) for an editor on a fresh [operator network](../acceptance/resource_operators.rs). `Studio::new(&ops, &[])` enrolls Notes without an endpoint, assigns and discloses its collection and starts an Archive that Jo and Mira can use. Keep the studio alive while fetching. The fixture signs the reviewed Notes component with a disposable key for this network. `studio.publish(&ops, 1)` publishes the first release, latest item, feed and descriptor. `studio.review(&ops, &published, 0)` lets a separate photographer recommend its exact link.

The [inventory probe](applications/inventory.rs) is a test-only caller. It asks for a private view and separately requests one inventory row. The [consent scenario](../../features/applications/resource_actions.feature) signs the component for its disposable network and exercises both replies. With the [guest toolchain](../../applications/releases.md#rebuild-the-guest), run `python3 -B tests/fixtures/applications/inventory.py` to rebuild the component in a temporary copy of Caller and compare the bytes. Use `--update` to replace the test component and declaration after reviewing a change.

Rotate with `studio.rotate(&ops)`, then publish sequences 2 and 3 in order. The correction keeps the existing requests. The third release asks for collection listing. The [publication recovery case](../acceptance/publications/recovery.rs) drops replies at separate service boundaries and reopens the encrypted publisher journal before continuing.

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
