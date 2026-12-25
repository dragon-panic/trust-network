# Errand on a frozen desktop

[Errand](../../../guest-kit/example/examples/errand.rs) keeps one item in private state. To reproduce the [unsigned Wasm](errand.wasm), select the [pinned Rust 1.89.0 toolchain and Wasm target](../../../applications/releases.md#rebuild-the-guest) and cache the locked guest kit dependencies. From the repository root run

```sh
python3 -B tests/application-runtime/errand/build.py
```

[The build check](build.py) copies only the standalone kit into an empty directory. It runs the typed guest tests, builds the component offline and compares every byte with this fixture. The desktop tests need no guest compiler.

After [preparing the application programs](../../sandbox/README.md#check-local-applications), run

```sh
"$HOME/.local/bin/tn-ipc-test" apps frozen
"$HOME/.local/bin/tn-ipc-test" apps frozen-gtk frozen-js
```

[The trial](trial.py) signs the component with a fresh development key after [freezing the host and worker](../frozen.py). It checks the component hash, publisher, signed bundle digest and absence of service requests before approving the bundle in a temporary installation. Each run has its own release digest. The temporary directory holds the only key, installation copy and profiles. The host and worker must retain their original digests.

Enter **Café** in Item and choose **Add to list**. Expect the **Today** section to contain the Market list and **Edit**. The [independent consumer](../../../guest-kit/compat/a2ui/consumer.py) uses the A2UI form to submit the edit and activation on a second profile. After restarting, choose **Edit**. The item should be intact and a delayed activation should have no effect.

The first check includes the print display, keyboard entry of **Tea** and reopening in line mode. The second repeats the form interactions through native GTK widgets and the JavaScriptCore model.
