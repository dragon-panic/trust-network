# Try the map and chart on a desktop

For a quick check, [open both examples](README.md#use-the-trial). Pan the map, choose a mill and click a few bars in the chart. Try the keyboard and mouse. Report anything that felt slow, flickered, drew in the wrong place or surprised you. A sentence or two is enough.

## Capture GTK timings

Use this version to compare your run with the [first desktop trial](../../docs/experiments/graphical-applications.md#live-desktop-trial). Keep the raw logs and notes outside the checkout.

After [building](README.md#build-and-check), run these commands from the checkout root. Close each window before opening the next. Use the participant's usual keyboard, pointing device and assistive technology.

```sh
run=$(mktemp -d)
g=experiments/graphics
t=target/graphics
sha256sum "$g/live.py" "$t/release/live" "$t/valley.pkg" "$t/chart.pkg" > "$run/build.txt"
python3 -B "$g/live.py" "$t/valley.pkg" > "$run/map.json"
python3 -B "$g/live.py" "$t/chart.pkg" > "$run/chart.json"
python3 -B "$g/summarize_live.py" "$run"
printf 'Local notes directory %s\n' "$run"
```

The [summary](summarize_live.py) reports input counts, viewport sizes, timings and review focus counts without the pointer positions or focus history. A review-only session works with zero drawing inputs. Each window retains up to 256 drawing inputs and 256 decisions. Use shorter sessions if the summary reports an incomplete log.

## Focused checks

Choose the task that answers the question you have. Use the [recording sheet](#recording-sheet) for a detailed study.

1. Find the watermill. Pan right, pause and choose the ridge windmill. Alternate between the two mills using the picture, then the buttons. Resume. Resize during a pan, switch windows and return. Try again in a tall window and in a wide one.
2. Find the busiest harvest day. Choose Monday and Saturday first through the bars, then through their buttons. Narrow the window until the row scrolls. Reach Sunday by keyboard and go back to Monday. Check which bar is underlined after resizing.
3. In both windows, leave the picture with Escape. Open Save and cancel. Repeat with Keep. After each decision press Right once before returning to the picture. Record where focus starts and ends, whether the selection survives and whether the map moves unexpectedly.
4. Ask which choices the participant could find and how they knew a selection had changed. Record what their assistive technology announced for the picture, buttons and review question. The drawing link supplies pixels without a semantic selection update. Note when someone has to infer the result.

## Find the first visible change

Ask permission before filming. Frame only the input device and drawing area. Keep recordings outside the checkout. Film the paused map and the untimed chart at a known high frame rate. Alternate targets so each trial changes the image. For a pointer trial mark the first frame with the button visibly depressed. For a keyboard trial use the Enter key instead. Find the first frame in which any selection pixels change. The old outline may start disappearing or a bar may change colour before the new outline or underline appears. Ignore cursor motion and focus rings. Divide the frame difference by the camera's capture rate and multiply by 1,000 for milliseconds. Use capture timestamps if frame spacing varies. Report the frame interval and mark ambiguous or missing observations. A visible press only approximates switch actuation.

Keep these measurements separate from the JSON diagnostic. Its clock starts with the application callback (`clicked` for a list button) and ends at the next GTK after-paint signal. An identical image, missing frame, replacement, hidden view or window close can leave an input without a time.

Match the filmed actions to `recent` by input number within each window. Each entry gives the viewport and whether the map was paused after the action. For a button, `companion` identifies the requested mill (`ridge` or `ford`) or day (`mon` through `sun`). For a picture press, `point` gives the horizontal and vertical distances from the top left of the widget in GTK units, including any empty margins. Check the actual selection in the footage. A press can miss.

The separate `focus` list records the latest 256 moves to named controls in this window. Each `after_input` counts drawing inputs so far. Several focus moves can share that count. For example, opening review and cancelling it should move focus to `cancel` and back to `save` without sending another input to the picture. The `reviews` list records the actual decision and GTK's focus on entry and immediately on return. An unknown control appears as `null`. Compare the summary's `entered_cancel` and `returned_save` counts with the total for each decision. Record what the participant saw and heard separately, including any later focus change.

### Pair the camera notes with the log

Optionally save a `camera.csv` beside the two JSON logs. Use this header and one row per filmed selection.

```csv
window,input,observation,fps,press,change
```

Use `map` or `chart` and the input number from `recent`. For a `visible` observation, enter the capture rate and two frame numbers. For variable frame spacing, leave `fps` empty and enter the two capture timestamps in milliseconds. For `ambiguous` or `missing`, leave the final three fields empty. Run `python3 -B experiments/graphics/summarize_live.py "$run"` again. The separate `camera` section gives individual intervals and preserves gaps. The script checks that each input exists, is a selection and, on the map, occurred while paused. It cannot determine which frame changed. Check that against the footage.

## Recording sheet

Record a run code, build digests, display size and resolution, refresh rate, scale, compositor, input device, assistive technology and settings, camera capture rate and frame interval. Label skipped tasks and missing observations.

| Window and input number | Action and target | Viewport | Press frame | Change frame | Visible ms | GTK ms or outcome |
| --- | --- | --- | --- | --- | --- | --- |
| | | | | | | |

| Window | Navigation and mistakes | Announcements and participant comments | Focus entering and leaving Cancel and Keep | Resize, clipping and selection |
| --- | --- | --- | --- | --- |
| Map | | | | |
| Chart | | | | |
