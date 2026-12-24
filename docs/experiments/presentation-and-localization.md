# When the words on the screen change

23 December 2026 · [Plan](../../plans/presentation-and-localization.md) · [Host contract](../architecture/host-interface.md) · [Decision](../decisions/0084-presentation-bindings.md)

A new Home called two buttons “Go to Observer”. Keyboard focus stayed on Observer while the star moved to Applications. In Publisher, changing the heading to “Canal personal” made the host expect a different feed. The host refused the original proposal. These failures occurred at different boundaries.

| Dependency | Example and reproduction | Fact that determines the result |
| --- | --- | --- |
| Home caption, prefix and row number | [32-column screens](presentation-terminal-baseline.md) | The Rust host matches a button’s shortcut against the current installation and context. |
| English composer terms, field order and button numbers | [Two identically named feeds](presentation-composer-baseline.md) | The guest identifies a draft, action and destination. Rust supplies the consequences, verifies the exact work and rechecks the feed and servers. |
| GTK field index and Files answers | [Orca speech and two skipped edits](presentation-window-baseline.md) | The host supplies the field’s accessible description and the set of answers to each Files question. The toolkit maps each widget to its answer. |
| Approval progress and focus | [Window and terminal checks](application-presentation.md#automated-results) | The host issues one ticket per presentation and checks the instance, context and pending review. Native scrolling and keyboard focus are local. |
| Help, errors, invalid input, status and announcements | [Terminal inventory](presentation-terminal-baseline.md#which-fact-belongs-to-whom) and [window inventory](presentation-window-baseline.md#who-can-check-the-answer) | The host knows the available actions, edit limit, service outcome and cancellation path. The renderer knows the actual shortcut, focused control and text that reached assistive technology. |

## Frozen baseline

Linux, tree at commit `99534cbe63c77ee36e659e537daf824008bcd6b2`, interface 0.10.0. The SHA-256 of the IPC application manifest was `aede5108a699330a650dd123d2ee23e716eb2b4e041b1f791ef867150ff64838`. These are the complete signed package digests, before changing the guest interface. The [trace file](../../tests/application-runtime/presentation-traces.json) declares the features, shortcuts, input events, replies and exact proposals. The [replay](../../tests/application-runtime/contracts.py) compares every turn, including turns where nothing was requested. The same fixture runs against the current installation with `~/.local/bin/tn-ipc-test apps forms`.

| Package | SHA-256 |
| --- | --- |
| Sidebar | `fa9649088685f7a53ca627e85c38b7207ff6d5f911342c528f67828a5066f04f` |
| Shortcuts | `57f127fac7909d06a45d747de675b9ec7362ae06139a124125373de0b053759c` |
| Notes | `be7f93293455bc7e7c2947eb4f414871c755c87443aa9cf358bea68dc209ea89` |
| Publisher | `f28cae06a90aa84034177197f43d1583c879dd295fdd38c7889c818a01ebea74` |
| Reader | `a66418d7aa2cadf6d92247ded9c5c5eef31f26039f5b122e9572e58ac4e4e418` |
| Files | `1821d575821cf30f470d118e4c1a7ff375226647b183cf407020b678a2c87085` |

## Line commands and results

Run [the IPC checks](../../tests/application-runtime/README.md) with `apps desktop roundtrip notes presentation files graphical`. The following excerpts omit disposable identities, addresses and directories. Each arrow means a new line. Commands use the recorded releases’ local control numbers.

| Check | Commands or input | Observed result |
| --- | --- | --- |
| [Home and Notes](../../tests/application-runtime/desktop_check.py) | In the demo, enter → next → enter → enter → change 7 Friday at six → activate 9 | “Unavailable. Draft retained” with the service disabled. An activation for an older frame produced “Expired or invalid control”. |
| [Both Homes](../../tests/application-runtime/roundtrip.py) | With the simulated library, open Publisher, activate 1 → enter → change 7 Friday at six → activate 9 → yes → activate 10 → yes → activate 5 → yes | Both reported text 3 r1, one write and one read. The simulated return disclosed a reference to the caller. |
| [Notes](../../tests/application-runtime/notes.py) | next → enter → activate 1 → yes → activate 2 → enter → change 7 Meet by the gate → activate 9 → yes | Ten host questions with one-use answers, six with remembered answers. Both runs had four deliveries and two accepted revisions. Blocking reads gave zero deliveries. All three had two agent confirmations. |
| [Publisher and Reader](../../tests/application-runtime/presentation.py) | enter → activate 21 → no → activate 21 → yes → copy 24. Jo changed field 100 to those bytes and chose the public lookup in the window. | Window and line mode matched the link, operations, decisions and outcomes. Jo read the post and refreshed after restarting. After recovery and a competing desktop, four works at revision one and four public entries remained. |
| [Files](../../tests/application-runtime/files.py) | enter → activate 1 → yes → activate 3 → activate 16, then supply the sample path, accept the import and decline the IDS save | “Declined IDS save left a local draft”. Selecting the saved letter, inspecting details and cancelling the handoff worked with both Homes. Cold, warm and independent player transfers used 1,048,576, zero and 1,048,576 bytes. |

The worker replay supplies the service replies. The service tests use disposable participants, signing agents and local providers. They inspect accepted records independently of displayed status. The [participant exercise](application-presentation.md#participant-exercise) remains open.

## Rendering the same decisions

The [editing trial](presentation-editing.md) found that synchronizing each accepted edit was fast on this installation. Batching helped most with a deliberately delayed worker and left more changes exposed to a lost window. The desktop keeps the per-edit path. The [catalog comparison](presentation-catalogs.md) measured whole sentences in English and Spanish. Both formats could represent a lie about a public post. Rust must supply the verified public terms independently.

## What survives a device change

The [photograph exercise](../design/trust-network-desktop.md#choose-your-own-host) needs one image with a stated lifetime. If the survey requires a fresh capture and the host has no camera, return unsupported. If Mira closes the chooser, return declined. If the camera process dies halfway through, report interruption and discard the incomplete capture. Only success supplies a new scoped reference. The application learns no path or driver name. Sending the photograph requires another decision. The presentation bindings add no device request.

The [interruption tests](../../tests/application-runtime/notes.py) stopped after journaling a signed instruction before submission and after the service accepted it. A separate run discarded the provider reply. Before submission there was no new record. A missing reply left acceptance unknown until inspection. On restart the host inspected the original item without another signature or submission. The explicit CLI retry in the lost-reply case is separate. Its digest and the desktop inspection agreed on revision two. The [draft test](../../tests/application-runtime/restart.py) kills the desktop without a callback and reopens the local draft under a replacement Home.

The [replacement reader trial](presentation-replacement.md) passed again with the final installation. A separately enrolled reader lost access on withdrawal while the other reader kept its grant. Copying credentials tied both copies to one withdrawal.

All these observations are on Linux. A second operating system still needs to run the unchanged bytes and demonstrate its own confinement, trusted input and recovery.

## Four changes to a frozen installation

On 23 December 2026 the Linux test installation used `tn:host-trial@0.12.0`. New authors were separate agents on this checkout with fresh contexts and limited reading instructions. No human participants took part. The frozen host admitted ordinary forms, lists, approvals, local state, public feed bindings and signed message inventories. The display trial excluded Files questions, playback and system clipboard access. The [independent host](../../tests/architecture/compat/README.md) supports a narrower set of messages and synthetic service replies. It has its own admission and event checks.

| Trial | What changed | Observation |
| --- | --- | --- |
| Application | A fresh author used the public kit and contract to write [Seeds](../../tests/application-runtime/seeds/README.md). It requests no service. | After operator approval the [same signed bytes](../../tests/application-runtime/frozen.py) ran on the terminal, line host, GTK, print display and JavaScriptCore model. Searching for kale hid basil. Changing five packets to eight raised the total from 14 to 17. The private count survived restart, an invalid entry, cancellation and theme recovery. |
| Renderer | A fresh author read the [window contract](../architecture/host-interface.md#linux-window-channel) and received clarifications on field types, review progression and available commands. The author wrote the [print display](../../tests/application-runtime/print_display.py) without application source. | The [driver](../../tests/application-runtime/print_check.py) exercised the same Sidebar, Publisher and Reader. The line and print paths agreed on the copied address, proposals, decisions and outcomes. Old tickets failed. Recovery after a competing update left four distinct works at revision one and four public entries. |
| Theme | A separate author used the [theme guide](../applications/themes.md) to supply [Chestnut](../../runtime/tn-app/themes/chestnut.json). | Compact layout, cream backgrounds, chestnut accents, 20 px serif type and 20 px spacing followed Seeds and Notes. Starting the host with `--home none --theme reset` restored Journal and kept both the count and the Notes draft. Terminal type still belongs to the emulator. |
| Language | A fresh translator used the exported inventory and tools to supply [Italian](../../applications/catalogs/publisher.it.json). | The [offline trial](presentation-localization.md) pinned the translator, checked the release and compared a complete saved denial rule. Application and admission bytes stayed identical. A deceptive Spanish label could not replace the host’s public terms. Switching language, removing a pack and sending expired clicks added **zero** activity or signature events. Only the explicit post reached Jo. |

The new application was written after freezing the shipped displays. The independently authored print display and Seeds were developed concurrently without each other's source. Their first integration required a change to the test’s Home argument. The GTK driver also needed to acknowledge the deletion and insertion in a native replacement separately, as the installed event loop does. Neither change touched a renderer or installed program.

The [JavaScript trial](presentation-chromium.md) drove the same Rust host and signed guests, including loss of the renderer during review. JavaScriptCore supplied in-memory elements. Chromium failed to start inside the IPC sandbox on both tested builds. Its setuid sandbox helper was unavailable there. WebKitGTK could not start a nested namespace. Keep both sandboxes enabled. A real browser rendering these live frames remains unverified.

### Frozen SHA-256 values

The paths and hashes in this table identify the original experiment. See the [current release inventory](../../runtime/tn-app/linux/reviewed.json) for today’s packages.

The application manifest pins executable inputs. It identifies the installed programs used in these checks. The plain acceptance manifest had SHA-256 `6dc45bb53a8f4293a85767e50bc48b19dda838e51e1f35c60b59ee827c727dfb`. Source-only test drivers can change independently. The [review list](../../runtime/tn-app/linux/reviewed.json) records all 18 admitted packages. The [guest build](../../applications/releases.md), [Letter](../../tests/application-runtime/editor.py) and [Seeds](../../tests/application-runtime/seeds/build.py) reproduced their signed bytes offline with Rust 1.89.0. The host, worker, WIT, renderer and original guest digests were checked again after the tests. The table also identifies the new fixtures and kit inputs for reproduction.

| Artifact | SHA-256 |
| --- | --- |
| `tn-app` | `6c581b300dcc571828a53693f1d07942af12e3d97a1802a0fd32b2a98e08f3ad` |
| `tn-app-text` | `f1c96284e72a0620e8b666409480c5116bb82e56b8d468c4e7530f50cce7832e` |
| `tn-worker` | `e8d5b1ed3ef35e71b3e11b03b53958533e05bc20b995e11fc5ae85a3017ab006` |
| `manifest.json` | `7290ef50e7b037430655f85fe510e6cf92082c37a8b65998bf32e3b6386ced5b` |
| `admissions.json` | `6d137ad1564e6a2a58ab4ac7e05ef1fa33439def4443b1f7b14397fc7f01a814` |
| `applications/guest-kit/wit-host/host.wit` | `af05b2b42744e84a5267f7e6f95feb508233cee2797da4a02eeb945156e37c58` |
| `applications/tn-app/src/desktop/console/window.py` | `753d46ee0318fd9306bcfd48d44b3f241febf512e55241451f87262870853557` |
| `tests/application-runtime/chromium-view.js` | `454d5781b885cbad43a26bb73790b4aed96da909d3f08d069c985a5267b078f3` |
| `applications/guest-kit/fixtures/publisher.tnapp` | `07b8bb7a6f1a105263a89ee56612dd48b767e6eb6539f95f9f4a1af928830436` |
| `applications/guest-kit/fixtures/notes.tnapp` | `cfe547342c626499890a2c7900b7b6418125efb4e95b035012701649a7ed622b` |
| `applications/guest-kit/fixtures/reader.tnapp` | `ea70ae656072bcec756addbe42558d26535330b9329b70c1d0f8ee8c06894e03` |
| `applications/guest-kit/fixtures/sidebar.tnapp` | `cfa3364b5e43c63fac949f978c0689c9bafdcaff607a6781ba41685ab09babff` |
| `applications/guest-kit/fixtures/shortcuts.tnapp` | `c5e7db9f6680d4e656bba72c8b7cbd302cc1f678b76559099f10e078eddad2c6` |
| `applications/guest-kit/fixtures/files.tnapp` | `34b10d2f2c0db724b1eca479149da28e6e6b7a4e4721fa2cf225ec8846ce6d0f` |
| `applications/guest-kit/Cargo.lock` | `7582c8647c5fee2b8b595372228fe421f06a6596d170ef33766154441dafa79e` |
| `applications/guest-kit/build.sh` | `a141120d7643327d2163392e95749d4c3002046e64da7500476d47cb6149415d` |
| `applications/guest-kit/sign.py` | `4916f596187d26cf49fb10be5ad4f9a9473c7de1ad02feff8749a53798009a60` |
| `tests/application-runtime/seeds/seeds.tnapp` | `801a8b00bccc25f4a7015deb97742fb765dc5ecc5132662bbcb542caf6f428c8` |
| `tests/application-runtime/print_display.py` | `b4b57ae50f860666146b718f19e05b48e31f223403ad118ed73e2c1016fcab76` |
| `applications/tn-app/themes/chestnut.json` | `6f48aec454977e06709a523a24877258378268e755a8e7fcd419a05c63681954` |
| `applications/guest-kit/catalogs/publisher.it.json` | `7c909c4b50390dd01921d7015f16018d0ae93c87dcaefd9d9b4833412c8a6332` |

### Replay after review

The first freeze above records the independent author trials. A later review found that GTK could move keyboard focus from Permissions to Persona on a language change. GTK now retains local focus within an unchanged list and shows the signed release digest outside the application content. The terminal now uses the translated Home captions and credits the correct translator when both panes are visible. Both hosts leave a blank public draft open, including a draft made entirely of Unicode spaces. The comparison host counts direction isolates and checks the same intermediate frame budgets as Linux.

We froze the revised installation before replaying the four changes. The worker, WIT, admission list, JavaScript, print display, theme, translations and signed applications retained the digests above. The later [Launcher](../../tests/application-runtime/launcher.py) is a separate signed Home for the navigation regression. Its source and package were created after the second freeze. No executable changed for that fixture.

| Artifact | SHA-256 |
| --- | --- |
| Application manifest | `7c882e94da54ea0231831ed3f18819c05e06870bd95d27fe78379ab4fecc30a8` |
| Acceptance manifest | `7156c8033d7e429b97b02dbce43dd56e601b0639c23812365715d31a5e129dd0` |
| `tn-app` | `c257644011792bc22a908b721a0701ce14a51668ebc9b0818ebf9c6a7469f0b2` |
| `tn-app-text` | `0ed46bdd0a662d2e91355c39cb7fee7bc15bf44ba5fe52dd199a575d52d1376a` |
| `tn-compat` | `b884190eaadc66d639809627747c64e1a3d0c9cd3461468c392a2b8468bef5f3` |
| GTK `window.py` | `af2518d40ff48acf56f3764304c9c4a105cbf59ec8aa1f70ffc45ad0ec2721f9` |
| `launcher.tnapp` | `e4f384bc264c756a44ef9f244d955e683e5703f88117002cf762b836684b8f32` |

The [Orchard exercise](presentation-localization.md#orchard) passed on the host channel and GTK. After one explicit Spanish activation Jo read the exact two-line invitation in English using Compact. The two languages yielded identical address bytes. Both the personal document and the saved denial rule stayed unchanged in the run that started with those records.

## Verification

Use the [offline application setup](../../tests/sandbox/README.md#check-local-applications), [network lab](../../tests/netlab/README.md#try-three-live-desktops) and [graphical dependencies](../../tests/application-runtime/README.md#check-the-graphical-desktop). Run from the repository root. The ordinary package checks do not load the experiments directory. GTK, JavaScriptCore, Chromium, Orca and A2UI are separate selections.

```sh
python3 -B tests/sandbox/build_spec.py --apps
ipc="$HOME/.local/bin/tn-ipc-test"
"$ipc" apps contracts installed compat isolation integration files mixed
"$ipc" apps orders-full replacement presentation frozen print distribution
"$ipc" apps graphical frozen-gtk widgets
"$ipc" apps renderer frozen-js
"$ipc" experiment experiments/local-applications/presentation/accessibility.py
"$ipc" spec --development
"$ipc" architecture
"$ipc" workspace
"$HOME/.local/bin/tn-net-test" probe mixed
"$HOME/.local/bin/tn-net-test" desktops-check veth
```

The selected checks above passed, including the full source workspace and doctests. The application group members were also exercised in focused runs. The worker passed four release tests, the comparison host fourteen, the runtime 28 and the desktop 54 binary and two library tests. All 25 sandbox tool tests passed. The distribution exercise served the pinned editor after its publisher disconnected.

Root workspace formatting and strict Clippy for the two changed root packages with `--no-deps` passed. Dependency-wide strict Clippy also checks the existing `TrackerRequest` size warning in `crates/trust-protocol/src/directory.rs` and stopped there. Separate Rust 1.99 formatting checks reported existing differences in the guest Files and Reader match arms and the worker’s test-only component include. Reformatting a temporary kit changed the generated component bytes. The checked-in sources preserve the reproduced releases.

Build the network binaries first as in [the desktop script](../../tests/netlab/desktops). The mixed probe verified TAP, veth and TUN. The veth run observed three publications and six cross-desktop reads. At 64 columns all three readers received the actual copied Ctrl-Y bytes. The replacement and interrupted-save cases used private Linux installations. No second operating system was involved.

The [order checks](../../tests/application-runtime/orders.py) rejected changed terms and reconciled the original purchase after losing its reply. [Host tests](../../runtime/tn-app/src/desktop/commerce.rs) compare typed supplier, currency, unit price and UTC validity before and after localization, including the largest unsigned 64-bit amount and the exclusive endpoint. The two regions group digits differently. Reviews also carry ungrouped digits and Unix seconds. Orders use whole simulated credits. The [separate catalog comparison](presentation-catalogs.md) includes fractional USD. The signing agent keeps its own prompts.

The [Unicode checks](presentation-unicode.md) cover narrow rows and exact grapheme edits. The [GTK exercise](../../tests/application-runtime/graphical.py) covered both themes, zoom, selection, reflow, cancellation, expanded labels, Arabic-direction text and wide Japanese characters. The private Broadway display ran the [widget tests](../../tests/application-runtime/window.py) with explicit viewport allocation. Orca generated speech for fourteen focus stops in each theme. It announced “Publicación”, the personal destination and the public audience together. The Spanish buttons carried the Spanish question. The role names, host introduction and F6 hint were still English. No person listened to synthesized audio.

`node tests/site/walkthrough.mjs` passed the four pointer and keyboard sizes. After [building the A2UI comparison](application-presentation.md#one-composer-through-two-renderers), `node experiments/local-applications/presentation/check.mjs` replayed the English and Spanish public group and the synthetic list. Both renderers emitted the same edit and activation and rejected the repeated activation. The Basic catalog still loses the heading and live status roles. The comparison omits native address copying, the rest of the form and the service conversation. Local browser fixtures do not establish support for a live browser.

### Costs on the same Linux machine

The text installation occupied 34,445,824 file bytes in the first freeze and 34,446,752 in the replay for the host, worker, admission list and 18 signed packages. The text executable grew from 15,150,336 bytes in the [earlier optimized trial](presentation-editing.md) to 15,455,888 in the replay. The earlier executable included test hooks. Builds differed in features and these sizes exclude shared libraries, Python, fonts and GTK.

The [editing driver](../../experiments/local-applications/presentation/editing.py) measured the following medians. Startup includes private state and worker creation. Both test hosts use the unoptimized IPC profile. Other work on this machine varied between runs. The [optimized test](presentation-editing.md) explains why the host still acknowledges each edit.

| Build and synchronization | First Notes frame | Summed idle RSS | Median exchange | Bytes for 65 edits |
| --- | ---: | ---: | ---: | ---: |
| First freeze, each edit | 332.6 ms | 50,368 KiB | 4.50 ms | 565,388 |
| Replay, each edit | 116.77 ms | 50,492 KiB | 1.28 ms | 565,388 |
| Replay, simulated batches of eight | 119.23 ms | 50,548 KiB | 1.25 ms | 78,412 |

Adding 12 ms of delay to each worker turn raised the replay burst time from 87 to 872 ms for individual edits and from 12 to 120 ms for nine batches. The composed input, refused edit, multiline proposal and worker loss checks passed again.

Separately, `apps widgets` measured 303 ms for importing GTK, constructing a window and issuing the initial display calls on the replay. Idle process RSS increased by 67,944 KiB. The median of 30 full reconstructions took 0.92–1.18 ms across English, Spanish, Journal and Compact. The four-control synthetic frames including the release digest used 832–940 compact JSON bytes. This excludes event loop latency, rendering to pixels and service calls. GTK warned that a box's requested minimum height exceeded its natural height at widths 234, 316 and 322. The viewport assertions passed. Check those widths on a real display before drawing conclusions about clipping.

### Language presentation review

The Linux presentation trial passed. All three packs cover the nine entries in Publisher’s signed English inventory. The ordinary captions distinguish showing a link from changing feeds in [Spanish](../../applications/catalogs/publisher.es.json), [French](../../applications/catalogs/publisher.fr.json) and [Italian](../../applications/catalogs/publisher.it.json). For example, “Mostrar el enlace de mi canal” asks to show an address. The host’s “Publicar en el canal «Orchard»” names the action and destination, with the public audience beside the draft. The [language checks](presentation-localization.md) showed that changing the words preserved the selection, draft and address. The publishing example tests those presentation properties. Publishing capabilities have their [own plan](../../plans/feed-publishing.md).

French and Italian cover the chooser and surrounding tools. Their protected terms fall back to English. The host identifies English on fallback reviews. Spanish covers the protected composer and selected reviews. Other screens and much of the help still use English.

No participants attempted the [English, Spanish, French or Italian tasks](presentation-speakers.md). The wording review and automated checks were sufficient to close this plan. Optional sessions could test whether people notice the language change at approval, distinguish showing a link from publishing, and understand the spoken terms. Record first attempts, assistance and repeats separately in the [participant record](application-presentation.md#participant-exercise).
