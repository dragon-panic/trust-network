# A JavaScript display on the private window channel

**Chromium did not start inside the Linux test sandbox.** Its launcher required a root-owned setuid sandbox helper. The installed helper belonged to `nobody`. An additional WebKitGTK probe enabled its process sandbox, then failed to create a nested user namespace. The [IPC launcher](../../tests/sandbox/launcher.c) disables nested user namespaces. Both checks stopped with the sandboxes intact. A live browser running the signed guests remains an open test.

## What the display understands

The [renderer](../../tests/application-runtime/chromium-view.js) consumes only [Rust window frames](../../applications/tn-app/src/desktop/console/window.rs). It handles lists, grouped forms, headings, status, single-line and multiline edits, addresses, buttons and host reviews. It shows the host’s language, context, release digest where supplied, protected public action and draft description. It applies colors, type and spacing to the form. Details open expanded. The address returned by Copy stays in the test display. Files questions, media playback, native clipboard integration, speech, selection retention, composition and use by a person are outside this trial.

Each frame replaces the widgets and owns one reply. A control binds an action and ID independently of its label. A redraw has no reply. A review replaces the whole form and starts with cancellation focused. Approval needs the host’s approval caption, a half-second delay and the end of the review in view. The [test driver](../../tests/application-runtime/chromium.py) has a separate role. It selects controls, automates clicks and compares the resulting actions to the expected replies. Only the driver knows the [service scenario](../../tests/application-runtime/presentation.py).

The Chromium path uses a fresh profile, a private DevTools pipe and a fixed local document. The page’s content policy denies page scripts, external resources, base changes and form submissions. The driver installs fixed renderer code in an isolated world. It passes the frame as data. Guest strings enter text nodes or field values. The pipe allows one outstanding request, with an eight-second deadline, a 512 KiB request limit and a 256 KiB receive buffer. The driver caps host frames at 384 KiB and replies below 32 KiB. Opaque ticket numbers cross JavaScript as decimal strings.

The JavaScriptCore path runs the same renderer with [in-memory elements](../../tests/application-runtime/chromium-model.js). It exercises the event handlers without a browser. The elements have constant heights and no painting or focus implementation. Scroll reachability, visual boundaries, browser isolation and the DevTools exchange require a separate test. The implementer had also worked on the Files adapter. A new author with only the published contract still needs to try the exercise.

## Signed replay on 23 December 2026

`apps renderer` passed on Linux with interface 0.12.0 and application test manifest SHA-256 `bf639d13591d6ee3caea6bbedbac27250b656777ccbad043b4cd36012c6b8dd3`. JavaScriptCore ran the renderer on in-memory elements. Two buttons labelled “Ir” routed by ID. A repeated click and a five-byte edit in a four-byte field produced no reply. A review with no approval caption allowed cancellation alone.

At Mira’s first setup review the driver dropped the JavaScript context and closed the window’s input. The host exited cleanly and the service reported empty work and publication collections. After restart, a stale approval sent across a change of theme left the review pending. A refusal and a later approval produced the same activity and exact copied address as line mode.

Mira posted twice. Jo opened the address, followed privately and refreshed after restart. When the third work became public but the feed update was interrupted, another desktop appended its own entry. Refusal left the feed intact. A fresh approval then kept all three earlier entries. Independent service queries found four works at revision one and four feed entries. The same renderer and signed packages served the entire replay.

| Artifact | SHA-256 |
| --- | --- |
| tn-app | `bee844ff941ee40f0a9a6137e92e754194a975858c155f20c5bed4801404d99a` |
| tn-worker | `ec10425172027ef1a742775cf9fcf85b6e7d416bf0bfeae70405f6986d83005c` |
| chromium-view.js | `454d5781b885cbad43a26bb73790b4aed96da909d3f08d069c985a5267b078f3` |
| sidebar.tnapp | `cfa3364b5e43c63fac949f978c0689c9bafdcaff607a6781ba41685ab09babff` |
| publisher.tnapp | `07b8bb7a6f1a105263a89ee56612dd48b767e6eb6539f95f9f4a1af928830436` |
| reader.tnapp | `ea70ae656072bcec756addbe42558d26535330b9329b70c1d0f8ee8c06894e03` |

## Repeat

Use the [application setup](../../tests/sandbox/README.md#check-local-applications). The model needs PyGObject and the JavaScriptCore 4.1 introspection bindings. The separate browser command expects sandboxed Chromium at `/usr/lib/chromium/chromium`. Test only with disposable identities.

```sh
python3 -B tests/sandbox/build_spec.py --apps
~/.local/bin/tn-ipc-test apps renderer
~/.local/bin/tn-ipc-test apps chromium
```
