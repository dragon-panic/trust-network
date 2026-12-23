# One signed Publisher in four languages

23 December 2026 · [Participant and translator instructions](../applications/languages.md) · [Catalog decision](../decisions/0085-local-message-catalogs.md) · [IPC exercise](../../tests/application-runtime/localization.py)

Mira keeps a rule that blocks Publisher from reading a selected note. She installs a Spanish translation. A button beside the post now says “Guardar en privado”, or “Save privately”. Choosing it asks whether Publisher may display her public feed link. She declines. The link stays hidden and her draft stays put.

The bad caption came from a correctly signed translation of the ordinary link button. The translator could mislead Mira there. Rust supplied “Publicar en el canal personal (predeterminado)” on the actual public button and supplied the approval in a separate dialog. The test compares the entire protected group against the [same four controls used in the renderer trial](../../tests/application-runtime/publisher-composer.json).

## Repeat the trial

On Linux follow the [IPC launcher setup](../../tests/sandbox/README.md#check-local-applications). The translator tool uses Python and OpenSSL 3. From the checkout root run

```sh
python3 -B tests/sandbox/build_spec.py --apps
"$HOME/.local/bin/tn-ipc-test" apps localization
```

The launcher verifies the executable manifest and denies IPv4 and IPv6. Mira and Jo use local services through Unix sockets. The test creates an isolated temporary installation, exports Publisher’s signed inventory and runs the [pack tool](../../applications/guest-kit/translate.py) in a translator directory. The tool receives an inventory, translated rows, language, revision, disposable translator key and the validation program. The test never rebuilds the guest or asks the publisher to sign anything.

The first exercise passed on application build `7290ef50e7b03743`. The [replay](presentation-and-localization.md#replay-after-review) on `7c882e94da54ea02` added the named post, translated Home and Italian removal cases. Publisher’s SHA-256 was `07b8bb7a6f1a105263a89ee56612dd48b767e6eb6539f95f9f4a1af928830436` before and after both runs. The exported inventory digest was `3b3938a9248e7f7e5ed68a9a67ae1c2dc1e41991704d9f9d904fb9a0269852fb`.

For a separate handoff, a fresh agent saw only the exported inventory and translation tools. It wrote the [Italian entries](../../applications/guest-kit/catalogs/publisher.it.json), SHA-256 `7c909c4b50390dd01921d7015f16018d0ae93c87dcaefd9d9b4833412c8a6332`. The test signs these with a second disposable key and checks that the host identifies that key. The agent worked on the same machine. The [wording review](presentation-and-localization.md#language-presentation-review) records the limits of the trial.

## What the exercise checks

| Change | Evidence |
| --- | --- |
| Install Spanish, French and Italian packs, then update Spanish | The host reports the actual language, revision and translator public key. The package bytes, admission file and complete nonempty blocked rule stay equal. |
| Remove the independent Italian pack while editing | With French already removed, the fallback changes from Italian to English. The signing audit stays unchanged. Publisher reopens in English with all 4,000 bytes. Reinstalling the original Italian pack restores the translator key and revision. The copied personal address still matches. |
| Supply broken data | Validation refuses missing and repeated entries, a host key, wrong placeholder, markup, a direction override and a different inventory version. Installation refuses a bad signature, another key, a different application, a different publisher, a changed inventory and a repeated or older revision. Every refused install leaves the language file byte-for-byte intact. |
| Request `es-MX,en`, `es-Arab-MX,en`, `fr-FR` and `it-IT,en` | The first reaches Spanish. Dropping the region from the second preserves the script, so it falls through to English. The last two show French and Italian application text. After removing French through the offline tool, `fr-FR,it` selected Italian. In all three fallback reviews the title names English and the dialog retains Allow and Cancel. |
| Switch languages during setup | The same personal address appears in both window reviews. An answer using the old ticket leaves the review open. In a 68-column pseudo-terminal, Ctrl-L followed by a queued “yes” changes the language and leaves the decision pending. Cancelling permits a fresh setup. The Spanish location question follows explicit setup approval. |
| Remove Spanish with 4,000 draft bytes | The test toggles English and Spanish, removes the selected translation, tries an expired public action after each change and compares a control session with the same startup and shutdown. It checks the complete ordered activity details for gaps, the signing audit, the two empty public collections, the live instance, focus, theme, draft and public binding. |
| Restart and restore the original revision | The English form keeps all 400 copies of `月é🌹`. After reinstalling Spanish, a named feed called `Canal personal` has its own quoted name, separate draft and public action. Returning to the built-in destination restores the full draft. |
| Damage local preferences | Editing a signed entry on disk and truncating the settings file each produce bundled English and a visible recovery notice. The language reset discards the damaged preferences. Reinstallation leaves the full draft and blocked rule intact. |

Opening Publisher and closing it produced four session events. Adding language changes, pack removal and stale clicks produced the same four, with no new audit lines. In line mode, declining and then allowing the disclosure yielded identical ordered operations, decisions, outcomes and copied address bytes in English and Spanish.

Mira replaces the draft with “Café at the orchard 🌹” and explicitly posts it. Jo opens the original personal address and reads that text. At this point the work collection contains one record at revision one. The personal feed has one entry.

## Orchard

Mira starts a separate public feed in English using Journal. She tries a draft containing only a nonbreaking space and an ideographic space. The host leaves both characters in the editor and asks for a post. She writes two lines with a decomposed accent, a Japanese character, a rose, Arabic text and digits. Switching to Spanish keeps the live instance, focus, theme, draft field and public action. A click from the English frame leaves the signing audit unchanged.

She chooses **Publicar en el canal «Orchard»**. The service has exactly one new work at revision one and one entry at the new address. The personal document stays equal. She permits Publisher to show the link, copies it, switches to English and copies it again. Both values agree. Jo pastes those bytes into Reader using English and Compact. The test compares the complete text from Reader with Mira's original two lines.

The ordinary check drives the trusted window channel without pixels. It also installs three generated stress packs containing a 468-character prefix, an Arabic right-to-left example or Japanese text beside the Spanish captions. Each preserved the full draft and the fallback English disclosure in both themes. The Arabic layout check approves disclosure and compares the copied address with the original. The other two cancel. The separate GTK run repeated these cases with native fields and buttons on a private Broadway display. These artificial catalogs exercise layout. Their words are unsuitable for an actual installation.

## A translated Home

The [Launcher fixture](../../tests/application-runtime/launcher.py) reverses the shortcut order and calls every raw button “Open”. Its signed message takes a single text argument from the host. The Spanish template is `Abrir {app}`. In a disposable installation, terminal, line and GTK navigation showed the translated captions. Selecting **Abrir Notes** opened Notes. In the terminal the star stayed beside the translated name. A stale window activation left Home open. The application has its own translation credit, independent of Home.

## When the application changes

Two checks cover opposite directions. The installer rejects an incoming translation for another inventory. Separately, after saving Spanish as the preference and writing a private note, the [update test](../../tests/application-runtime/localization.py) approves and installs two new Launcher releases in order. They use the original component, publisher and message key. Neither launch supplies a language override. Each check inspects the first frame before opening Notes.

| Signed release | Package SHA-256 | First frame |
| --- | --- | --- |
| 1.1, same inventory | `219d8afdcd1a7ec4660fcf78695289ef7be2b3f4824c8712942769d4b29311a8` | **Abrir Notes**, with the original Spanish translator and revision |
| 1.2, changed translator context | `0274b0c0edf8bda4537cd8bccc5321d34593759787202f518b8aa2d82e81a03e` | **Go to Notes**, with English as the actual language and no translator credit |

The saved language file stayed byte-for-byte identical through both installations. The note reopened after each update. The ordinary window channel and GTK agreed. The test uses the kit’s public signing seed in the disposable installation.

[Terminal width](presentation-unicode.md), native toolkit behavior, speech, input methods and a speaker’s understanding of the approval need their own evidence. See the [speaker exercise](presentation-speakers.md).
