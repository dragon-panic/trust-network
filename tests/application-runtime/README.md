# Check installed helpers

For repeated tests [prepare the application programs](../sandbox/README.md#check-local-applications) and run `apps` for the worker contracts, `apps installed` for desktop state or `apps helpers` for the installation boundary. The commands below also check the standalone installer.

Use the [Linux prerequisites](../../applications/tn-app/linux/) including playback dependencies. Run from the repository root. The second installation uses SDL virtual devices.

```sh
work=$(mktemp -d)
python3 -B applications/tn-app/linux/install.py "$work/text"
python3 -B applications/tn-app/linux/install.py "$work/player" --test-devices
python3 -B tests/application-runtime/contracts.py "$work/text"
python3 -B tests/application-runtime/restart.py "$work/text"
python3 -B tests/application-runtime/images.py "$work/text"
python3 -B tests/application-runtime/releases.py "$work/text"
python3 -B tests/application-runtime/installed.py "$work/text" "$work/player"
python3 -B tests/application-runtime/publications.py "$work/text"

python3 -B tests/application-runtime/player.py "$work/player"
python3 -B experiments/local-applications/measure_desktop.py "$work/player"
python3 -B experiments/local-applications/desktop_check.py "$work/text"
python3 -B experiments/local-applications/activity_check.py "$work/player"
python3 -B tests/sandbox/build_spec.py --apps
"$HOME/.local/bin/tn-ipc-test" apps notes isolation media offline live
```

[installed.py](installed.py) passes a spare pipe into each restricted process and checks for EOF while the child is alive. It withholds and substitutes each helper in a scratch copy, watches the selected file for reads and kills a running presenter. The desktop traces stall and replace a guest, switch persona and check session ownership. The IPC run links [probe.c](probe.c) against both policies, checks the extra filter in the real processes and tests stalled and malformed decoder output in a separate fault build.
