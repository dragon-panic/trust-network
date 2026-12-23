# Desktop measurements

The [runtime checks](../../tests/application-runtime/), [guest builds](../../applications/guest-kit/releases.md) and [host comparison](../../tests/architecture/compat/) run independently of these measurements. The JSON files here preserve the results for the builds described in the [experiment report](../../docs/experiments/local-applications.md).

For the independent A2UI renderer, typed composer and GTK window, see [One composer through two renderers](../../docs/experiments/application-presentation.md#one-composer-through-two-renderers).

## Repeat the comparison

Use a fresh text [installation](../../docs/applications/tn-app.md#take-a-seat) with `bin` set to the installed directory. The [desktop driver](measure_desktop.py) measures launches, selections, idle CPU, worker counts and peak memory with a pseudo-terminal and Linux procfs.

```sh
python3 -B experiments/local-applications/measure_desktop.py "$bin" > target/local-applications.json
```

Compare the results with the [installed Player and earlier trials](../../docs/experiments/local-applications.md#installed-player). The original Wasmi and Wasmtime comparison used a retired List interface. The retained results describe that build.
