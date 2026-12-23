# Replacing a phone with a fresh reader

The [Linux exercise](../../tests/application-runtime/replacement.py) gave a replacement its own reader credential. Withdrawing its orchard grant stopped its next online read. The laptop kept reading. A fourth installation held a copy of the laptop’s test credential. Withdrawing the laptop grant stopped both copies together.

## What travelled

The owner chose Compact in Notes and left an unfinished draft on the first desktop. The replacement started with a fresh profile, an empty application inventory and a separately enrolled reader. It refused to install Sidebar and Notes until each signed package received local approval. The same packages then ran while the owner’s draft stayed behind. Trying to follow the orchard still failed at the directory.

The owner gave the laptop and replacement separate [List and Subscribe grants](../applications/private-collections.md#give-a-separate-reader-access-to-ciphertext) on the orchard. Each reader saw two opaque records. The owner withheld payroll. Even with its orchard grant, the replacement received `private assignment` for payroll. This refusal occurred before an IDS read.

Only the replacement received the [orchard decryption key](../applications/private-collections.md#pair-a-reader-for-one-collection-key) through an approved parcel. This key opens **all** records under that version. The test stored a note and a small JSON record containing just the theme and the note’s item key. The reader CLI recovered the reference and opened “Harvest at six”. It refused to remove the note. The script passed the theme to [the desktop](../applications/themes.md) through `--theme` and saved it. The resolved settings matched byte for byte. The reader’s agent audit stayed unchanged during those desktop runs. The new agent had no desktop binding. No live handle, owner signer, private draft or local approval travelled in the JSON.

## What withdrawal changed

Each withdrawal returned a signed IDS receipt for the selected grant. The test then opened fresh requests.

| Orchard access | Replacement | Laptop | Copy of laptop credential |
| --- | --- | --- | --- |
| Both grants active | Lists both records | Lists both | Lists both |
| Replacement grant withdrawn | Online snapshot and private read refused. Cached note still opens offline. | Lists both | Lists both |
| Laptop grant withdrawn too | Already withdrawn | Snapshot refused | Snapshot refused |

The owner could still list both records. The network still recognized the readers. The IDS checked the laptop grant against a credential shared by two installations. The owner had no separate grant to withdraw for the copy. See [Losing a phone](../trust-network-permissions.md#losing-a-phone).

## Reproduce on Linux

Use the [installed IPC launcher](../../tests/sandbox/README.md#check-local-applications) from the repository root. The check creates all four homes under one temporary directory with IP traffic blocked. The credential copy comes from the stopped, disposable laptop agent alone.

```sh
python3 -B tests/sandbox/build_spec.py --apps
"$HOME/.local/bin/tn-ipc-test" --timings apps replacement
```

On 23 December 2026 this passed with application manifest SHA-256 `5336d3d4d21b7b705ad040985fdc45f43bf3ec5b27d271eb32dc6e41be79c61f`, [Notes](../../applications/guest-kit/fixtures/notes.tnapp) `94ea0bdc1bd13fc10a73f594d2692884978ff43d4156d794a5975633d7966ef3` and [Sidebar](../../applications/guest-kit/fixtures/sidebar.tnapp) `d80d2c41cde12386987d755878c46266378cc8ed05d5f5b559f55fa601324bae`. The test uses separate Linux homes, a scripted selection record and the private collection CLI. Automatic profile migration, opening a private collection directly in Notes, active sessions at withdrawal and another operating system remain untested.
