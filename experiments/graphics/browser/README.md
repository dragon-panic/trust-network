# Play the two signed guests in Firefox

Run `python3 -B experiments/graphics/browser/check.py --preview` from the checkout root to write `target/graphics/millford.html`. Open that file in Firefox. The [preview](preview.js) includes both packages and all media. Each selection can trigger one 90 ms cue while the main player continues. Use **Keep audio playing when I leave** before starting an interview or music. Switching applications ends both the instance and playback. The preview exercises local assets only. The [delivery check](../delivery/) separately exercises installation and downloads.

For automated tests, run this from the checkout root with the [offline launcher](../../../tests/sandbox/README.md), the workspace build tools and Firefox at `/usr/bin/firefox`.

```sh
"$HOME/.local/bin/tn-ipc-test" experiment experiments/graphics/browser/check.py
```

The [driver](check.py) creates a private profile and a self-contained page. It admits only the two package hashes in [the Linux trace](linux.json). The browser [checks the trial signatures](admit.js) with Web Crypto, resolves the river guest's requests against reviewed local bytes and instantiates each import-free module itself. A text-only configuration declines both packages before initializing a guest or disclosing the selection.

The browser compares its projected descriptions with the Linux [map](../fixtures/views/river.json) and [programme](../fixtures/views/club.json) forms. Replaying these forms shows the choices, media alternatives and timed caption text in a standalone article. It creates no live buttons, media elements, resource requests or sessions.

The [Canvas renderer](display.js) uses the signed drawing area and companion controls. It supports clear, rectangles, sprites and lines. The [player](player.js) verifies the signed digest before presentation. The browser decodes PNG, Ogg Opus and WebM AV1 with Opus. The guest receives only opaque handles and events. Stop stays with the host when the participant leaves the map. Closing the instance or simulating device loss removes the player and revokes the URL.

The [probe](check.js) checks the photograph, muted playback, caption changes after seeking, pause and resume through keyboard and native media events, a completed cue, refusal, stale handles and a separate reservation request. It also checks keyboard focus, pointer and button selection during playback, approved background audio, re-entry after an interruption and disposal on context change. The [preview test](preview-test.js) delays an image decode until its replacement has opened and checks that the old failure leaves the replacement intact. These headless checks measure neither physical output nor screen reader behavior.

The JSON output compares the signed package digest, the initial and second-selection states, both RGBA hashes and every `[slot, event, command]` against [the Linux guest driver](../src/bin/programme.rs). The comparison uses the initial event `[0,0,42]` and companion action `[4,2,0]`. Each slot gets a grant and a stale event after termination, then a separate refusal. Only the programme requests reservation review. The browser exercises no actual purchase.

Use only the reviewed fixtures. The public fixture seed grants no publisher authority. This host uses a local allowlist, a single active item and the Firefox media stack. It has no service resolver, live device-loss detector, independent per-guest fuel metering or Linux helper isolation.
