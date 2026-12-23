# Independent renderers and localized applications

**Complete on Linux · 23 December 2026** · [First presentation plan](application-presentation.md) · [Desktop design](../docs/trust-network-desktop.md#choose-your-own-host) · [Typed views](../docs/decisions/0082-application-views.md)

Mira writes in English, switches the desktop to Spanish and posts to *Orchard*. Her draft, chosen feed, audience and next action survive the switch. Jo reads it in a different language and theme. The words Mira wrote and the address she copied arrive intact.

Orchard exercises the presentation contract. [Publishing capabilities](feed-publishing.md), [graphical surfaces](graphical-applications.md) and the first plan's [participant exercise](../docs/experiments/application-presentation.md#participant-exercise) have separate scopes.

The [Linux results](../docs/experiments/presentation-and-localization.md#four-changes-to-a-frozen-installation) cover all four changes on interface 0.12.0. The [language review](../docs/experiments/presentation-and-localization.md#language-presentation-review) and automated checks support closing this plan. Speaker sessions are optional follow-up. Chromium failed to start inside the IPC sandbox. The independent print display and the JavaScriptCore model both exercised the signed guests. Another operating system remains a future test. See the [participant guide](../docs/applications/languages.md) and [catalog decision](../docs/decisions/0085-local-message-catalogs.md).

## The acceptance tests

Freeze the relevant artifacts before each test and record their digests. Declare supported features up front. Allow installation, admission and participant preferences through their documented paths. A special case added to recognize the new example fails the test.

| Change one thing | Demonstrate |
| --- | --- |
| New application | After freezing the host and renderers, an independent author uses the public kit to build a signed application. Install it unchanged on every supporting renderer. No new host dispatch branch, label match, control ID convention or renderer patch. |
| New renderer | Build a display from the documented contract without reading application source. Run the frozen applications against the same Rust host. No application-specific workflow or service client in the display. |
| New theme | A theme author changes hierarchy, spacing and type across applications using only local data. Restore defaults from the host with Home unavailable. |
| New language | A translator adds a language offline without editing the application source, rebuilding or re-signing its executable, modifying its signed package or changing any renderer. Verify the same release and saved rule bindings before and after installation. |

**Invariant.** Given the same starting state, policy and participant choices, compare semantic events, proposed operations, approvals, refusals, committed records and recovery. Permit differences in layout, phrasing and focus mechanics. A change in presentation alone must produce zero service operations, grants or signatures.

## Keep the operating system replaceable

Carry a fifth question through these four trials. [Could the same signed package run on another operating system?](../docs/trust-network-os.md) Exercise the following cases on Linux now. Leave cross-OS portability unproven until a second platform runs the unchanged package. A phone port can proceed independently.

- [x] Review every new guest requirement for assumptions about paths, processes, sockets, keyboards or toolkit objects. Describe what the application needs and the possible outcomes. Leave device drivers, native pickers, trusted input and isolation to the host. Try the [photograph example](../docs/trust-network-desktop.md#choose-your-own-host) on paper before introducing any device operation. Distinguish unsupported, declined and interrupted requests.
- [x] Interrupt a save before dispatch, after acceptance and before the receipt reaches the screen. Terminate the host without a shutdown callback. Resume from durable evidence, discard stale controls and reconcile the original instruction. Verify one accepted revision at most. Show which edits were still local and what remains unknown.
- [x] Use a fresh installation to model a [replacement phone](../docs/trust-network-permissions.md#losing-a-phone). Admit the package again. Restore selected preferences and references without transferring live handles, signers or local approvals. Give access to one collection and withhold a second. Compare a separate device grant with a copied credential and record which access can actually be withdrawn independently.

On a future second platform, repeat the traces, verify confinement and approval input on that system, then compare the service evidence. Record any missing features. Running another toolkit against the Linux host answers the renderer question only.

## 1. Find every place where wording affects behavior

- [x] Record one input and outcome trace for Notes, both Homes, Publisher, Reader and Files. Keep a stable machine-readable trace separate from translated screen text. Capture current line-mode commands, script outputs, narrow terminal screenshots, GTK accessibility information and [service results](../docs/experiments/application-presentation.md#automated-results).
- [x] Change the words before changing the implementation. Translate and reorder Home shortcuts, use the same caption on two different actions, rename the built-in personal feed for display and give a named feed that translated caption. Record where selection, review or wrapping breaks.
- [x] Audit the [English composer checks](../applications/tn-app/src/desktop/publications/composer.rs), [Home row formatting](../applications/tn-app/src/desktop/console.rs), [terminal button wrapping](../applications/tn-app/src/desktop/console/style/form.rs), [GTK field positions](../applications/tn-app/src/desktop/console/window.py) and [Files questions](../applications/tn-app/src/desktop/console/window.rs). Include errors, shortcuts, announcements and help in the inventory.

**Exit.** Publish a table linking each dependency on a string, position or application ID to the typed fact that should replace it and the owner who can verify that fact. Retain failing examples as regression cases.

## 2. Give the displays one Rust presentation contract

- [x] Describe a complete, bounded view in Rust before doing terminal layout or serializing a [window frame](../applications/tn-app/src/desktop/console/window.rs). Include identity, groups, values, actions, focus, accessible relationships, editing constraints, status, direction and protected reviews. Keep guest controls separate from host-owned facts. Route renderer input through the shared [interaction checks](../applications/tn-app/src/desktop/console/turn.rs).
- [x] Bind navigation to the [live shortcut](../docs/decisions/0059-desktop-navigation.md). Bind a consequential action to its verified operation, subject, destination, audience, draft field and live control. The guest proposes a relationship. Rust checks it, supplies the protected wording and matches the actual proposal before dispatch. A translated string, group shape or button number alone conveys no authority.
- [x] Preserve [one explicit public action](../docs/decisions/0083-feed-setup.md) under unchanged terms. Keep the built-in destination distinct from a feed named by the participant. Reject a substituted destination, draft or audience. Keep the independent signing agent and [participant rules](../docs/decisions/0079-participant-rules.md) intact.
- [x] Let renderers own native editing, focus, layout, accessible widget mapping, platform input and painting. Rust owns validation, review content, session state, effects and recovery. Replace text parsing in Files prompts with structured questions and answers. Keep the current terminal, deterministic line mode and GTK usable throughout.
- [x] Measure the current whole-frame exchange against local editing with explicit synchronization. Try long multiline text, composition input, fast typing and an artificially delayed worker. Flush edits before activation, revalidate the resulting view and refuse stale actions. Preserve the last accepted draft on rejection or worker loss. Adopt an optimization only if the measured improvement warrants the added state.

**Exit.** Run the same signed packages on GTK and the terminal with both themes. Move controls, change their captions and substitute a different Home. The host must still identify who is acting and what is being approved. Remove now-unused label and positional conventions.

## 3. Define how applications ask for translated text

Start with a small prototype in the guest kit. A message reference carries a stable key and named, typed arguments. A control ID routes an event. The two have independent lifetimes. Keep literal participant text, identifiers and opaque values distinct from message references.

| Proposed example | Meaning |
| --- | --- |
| Reader supplies `reader.unread` with integer `count = 2` | The application catalog supplies the complete sentence and plural forms. |
| Mira enters `Orchard` | Preserve the exact name as data wherever it appears, including inside a translated sentence. |
| Rust verifies a public action for this draft and feed | The host catalog supplies the audience, action caption, accessible description and consequences. No application or community pack can replace these terms. |
| Jo copies the feed link | Copy the original bytes regardless of direction, wrapping or localized caption. |

- [x] Compare [Fluent](https://projectfluent.org/fluent/guide/variables.html) with a small typed message table on the same fixtures. Try plurals, number and date formatting, argument reordering, multi-sentence reviews and accessible hints. Measure offline data size, dependency cost, cold load, memory, lookup and failure behavior. Choose a format after the trial. Keep the public message contract independent of catalog syntax.
- [x] Define a versioned message inventory with argument types, context for translators, default language, required entries and example values. Use stable keys for labels, explanations, status, errors and accessibility. Give translators whole sentences. Never build sentences by joining translated fragments.
- [x] Resolve messages locally in Rust once for all displays. Keep locale preferences independent of theme, network identity and application state. Try a language list and a separate regional preference. Define exact language and script selection, acceptable parent fallback and a final bundled default. Show the actual language used when a review falls back. Never silently show an untranslated key as an approval.
- [x] Validate argument types and bound catalog size, nesting, expansion, output and lookup work. Check both the incoming view and the resolved view. Test full 4,000-byte drafts beside expanded labels. Fall back or refuse safely without truncating a destination, dropping a refusal control or corrupting the draft.

**Exit.** Demonstrate English and Spanish with one signed application, one host review and both existing displays, entirely offline. Switching languages must require no guest restart or network lookup. Compare the exact events and effects, including cancellation.

## 4. Let an independent translator ship a language

- [x] Keep a signed application’s default messages available offline. Prototype a separate data-only pack bound to the application identity, compatible message inventory digest, language, translator and pack revision. Specify verification, local selection, conflict resolution, update, removal and rollback. Show who supplied the translation. A translator cannot change a release’s admission, offers or permissions.
- [x] Keep host identity, permission and signing prompts in separately trusted catalogs owned by the authority presenting each decision. Reject cross-catalog references, executable content, markup injection and attempts to replace protected labels. Test a misleading translation that calls a public release a private save.
- [x] Test missing entries, incompatible versions, invalid signatures, wrong parameters, duplicate keys and damaged files. An application update must never quietly apply incompatible translations. If a complete trusted review cannot be shown, keep cancellation available and withhold approval.
- [x] Give a translator only the inventory, examples and validation tools. Install the resulting pack on a disconnected machine. Remove it mid-draft and restore it after restarting. Verify unchanged release bytes, rules, feed addresses and user content.

**Exit.** Publish an author example, a translator example and a participant recovery procedure. Record the separate trust decisions for choosing a pack and admitting an application.

## 5. Exercise language, accessibility and layout together

- [x] Run English, Spanish, an expanded test locale, a right-to-left example and a wide-character example. Include combining marks, emoji, mixed directions, pasted links and an input method that composes several keystrokes into one edit. Test keyboard and pointer, zoom, screen reader output, both themes and narrow layouts.
- [x] Replace the [terminal's limited character handling](../applications/tn-app/src/desktop/console.rs) with measured grapheme and cell-width behavior where supported. Protect host boundaries from terminal escapes and directional overrides. Isolate embedded names and addresses. Document unsupported displays and provide a legible fallback. Verify exact editing and copying independently of visual order.
- [x] Switch language mid-draft and during a review. Keep selection, focus, operation identity and an obvious cancel path. Retire old input tickets, reset review progress when text reflows and reject queued approvals. No redraw can submit an operation. Keep line-mode verbs and machine-readable records stable.
- [x] Verify localized amounts, units, dates and times against original typed values. Include ambiguous separators, time zones and precision. A translated price must retain its currency, exact quantity and provider. Recheck the actual underlying request at approval.
- [x] Review the trial wording, language fallback and presentation checks. Record which languages and human questions remain untested.

**Optional follow-up.** No speakers were available for [a task without a tour](../docs/experiments/presentation-speakers.md). If sessions take place, ask what participants expected, what they refused and what was already public. Record confusing wording, clipped labels, speech and retries separately from test results. Revise and repeat.

## 6. Prove the four acceptance tests

Freeze the contract and kit. Have an independent author build a new application such as a seed inventory with counts, search, edits and a private save. Use only existing features. Run the application, theme and translation tests above. For the renderer test, try a Chromium front end driven by the live Rust host. Keep guest code in the restricted worker. Use a private, bounded transport, no arbitrary page scripts or remote resources, and no application-specific JavaScript. Test refusal, stale frames, renderer loss and host recovery.

The [browser simulation](../site/desktop/walkthrough.html) and [A2UI comparison](../docs/experiments/application-presentation.md#one-composer-through-two-renderers) supply fixtures. Replay the actual signed guests and verify service records before claiming live browser support. Recheck the supported A2UI subset against the localized controls. Document any loss of meaning. Also run the [independent host](../tests/architecture/compat/) against the versioned contract. A third display on the same Rust dispatcher still counts as one host.

## Verification and handoff

Before adopting a lasting interface, catalog or trust decision, [record the evidence and alternatives](../CONTRIBUTING.md#record-architecture-decisions). Version incompatible [WIT](../applications/guest-kit/wit-host/host.wit) changes explicitly. Update admission, worker, guest kit, [reproduced releases](../applications/guest-kit/releases.md), inventory, comparison bindings and negative fixtures together. Reject missing required features before disclosure. Keep trials [optional](../docs/decisions/0071-ordinary-checks.md).

Follow [AGENTS.md](../AGENTS.md) and repeat the [existing verification sequence](application-presentation.md#verification-and-handoff) after rebuilding affected programs. Add the new language and renderer matrix to ordinary checks for shipped features. Compare installation size, startup, idle memory, edit latency and frame bytes on the same hardware. Separate toolkit costs from Rust work. Publish reproduction steps, compatibility limits, observations and remaining work. Update current guides only as behavior ships.
