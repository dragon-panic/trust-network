# Change the desktop theme

Open a draft in Notes. Try **Journal** for a light page with room around each section, then **Compact** for a dark, denser list. You can also [choose the display language](languages.md) independently. The choice of theme belongs to this desktop profile. Switch Home or open another application and the same choice follows you. A preview changes neither the draft nor your permissions.

## Preview, save and recover

From the repository root, use the [installed desktop](tn-app.md#take-a-seat) and its `bin` and `work` variables. Try this first with a disposable profile.

```sh
"$bin/tn-app" --profile "$work/profile" --shortcut Notes --theme compact --tui
```

Open Notes with **Enter**. Press **Ctrl-T** to preview the other built-in theme. **Ctrl-R** returns to your saved appearance. **Ctrl-S** saves the preview. Exit with **Ctrl-D** and restart without `--theme` to see the saved choice. The graphical desktop accepts the same theme arguments with `--gui` and has controls for previewing, keeping and undoing a change.

To restore Journal immediately, even if your chosen Home fails, launch the same profile with `--theme reset`. The host writes fresh appearance settings and leaves your Home, application choices, drafts and permission rules alone. In [line mode](tn-app.md#line-mode), `theme`, `theme-save`, `theme-cancel` and `theme-reset` manage the same preferences. The transcript stays plain.

The host saves the resolved values in `theme-v1.json` under the [desktop profile](tn-app.md#reopen-a-private-draft). In the demo without a profile, changes last for the session. A broken saved theme falls back to Journal. An invalid file explicitly passed to `--theme` produces an error. Correct the file or launch without that argument.

## Make a local theme

Preview the [Indigo example](../../runtime/tn-app/themes/indigo.json) with a larger monospace font and a warm accent.

```sh
"$bin/tn-app" --profile "$work/profile" --shortcut Notes \
  --theme runtime/tn-app/themes/indigo.json --tui
```

The [Chestnut example](../../runtime/tn-app/themes/chestnut.json) uses compact layout, cream paper, serif type and wider spacing. Use its path in the same command.

Or write a UTF-8 JSON object like this in a local file. Preview it with `--theme` followed by its path. Apply changes through the host. Once saved, the desktop can reopen without the source file.

```json
{
  "compact": true,
  "size": 20,
  "spacing": 18,
  "accent": "#ffd094"
}
```

Choose the base with `compact`. Omitted fields inherit the base values. Use a regular file of at most 4,096 bytes. The host rejects unknown keys, unsupported fonts and low contrast. It will not follow a final symlink.

| Field | Journal | Compact | Accepted values |
| --- | --- | --- | --- |
| `compact` | false | true | Boolean |
| `font` | serif | sans-serif | serif, sans-serif or monospace, resolved locally |
| `size` | 18 | 15 | 12–32 pixels |
| `spacing` | 24 | 12 | 4–36 pixels |
| `radius` | 14 | 4 | 0–24 pixels |
| `ink` | #21362e | #e7eef0 | Body text |
| `muted` | #52655b | #abc2cd | Captions |
| `accent` | #145640 | #a0e4ca | Headings and actions |
| `paper` | #faf9f3 | #17222c | Page background |
| `panel` | #fffefa | #1d2c38 | Panel background |
| `soft` | #e6eee2 | #284038 | Tinted background |

Write colours as `#RRGGBB`. The [host](../../runtime/tn-app/src/desktop/theme.rs) checks each of the three text colours against all three backgrounds. Each pair needs at least 4.5 to 1 contrast.

The [graphical desktop](../experiments/application-presentation.md#graphical-desktop) places a leading list of choices beside the editor when there is room. Narrow the window or increase the text size to stack the sections. The number beside a list of buttons counts the choices on that form. The focus outline shows which one Enter will open.

The terminal uses your terminal emulator's font and cell size. It uses the theme colours in true colour mode, a built-in palette on 256-colour terminals and plain emphasis with `NO_COLOR=1`. Horizontal rules mark groups and vertical lines connect their contents. Focus runs across the full list row. When at least 16 rows are available, spacing of 18 or more adds space between groups and after top-level headings. Pixel sizes and rounded corners belong to the graphical desktop.

The host reserves identity, focus, warning and approval styles. A custom theme cannot supply instructions, font files, scripts or remote images. See [the view decision](../decisions/0082-application-views.md) for how the host separates appearance from authority.
