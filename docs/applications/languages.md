# Translate a signed application offline

Mira can install a Spanish translation of Publisher and keep the draft she started in English. The translator supplies the chooser and the tools around the composer. The host supplies the audience, draft label, publication button and approval. An address stays the same sequence of bytes in both languages.

**Upgrading an older trial** requires new packages for `tn:host@1.0.0`. The signed release digest changes. [Private drafts](tn-app.md#reopen-a-private-draft) and saved rules stay scoped to the original release. Keep the old installation and profile available until you have recovered the text you want. There is no automatic transfer to the new guest. Once on this interface, changing the language, pack or theme leaves that scope intact.

## Choose a language

Use the [installed desktop](tn-app.md#take-a-seat). Add `--language es-MX,en --region es-ES` to the usual launch command. This saves two separate preferences in the private desktop profile. The host tries Mexican Spanish, Spanish, then English. A language tag can contain a script and a region. For `es-Arab-MX` only `es-Arab` is a parent. The final fallback is bundled English. Supply up to eight comma-separated tags. The two regional conventions are `en-US` and `es-ES`. Times carry the UTC designation. Regional preferences never change input values.

Use **F8** in a GTK form or review and **Ctrl-L** in the terminal to switch between Spanish and English. In line mode use `language` to switch or `language es-MX,en` to set the list. A change replaces the list. Review the terms again after a change. A previous window ticket has expired. The command verbs stay the same. In GTK the release digest above the form identifies the installed package. Changing language can change the translator shown there while leaving that digest intact.

You can try Spanish host wording without installing anything else. The English application labels remain until you choose a compatible translation. The terminal shows **EN** or **ES** in its header for the host language, even when an application still displays English. The welcome panel, network headings, common keyboard hints, public composer and a subset of host reviews have Spanish wording. The other applications, signing agent, Files questions, help and most status messages still use English. When a review uses the English fallback, the host identifies it in the title.

## Write an application message

Start from the [guest kit](portable-guest.md). Add an inventory to the signed declaration. The fixture builder reads `catalogs/<fixture>.json`. See the [Publisher inventory](../../applications/catalogs/publisher.json) and its [message references](../../applications/publisher/src/editions/feeds.rs). New messages need context, an example for each argument and a complete default phrase. For example, this entry could go inside a version 1 inventory with language `en`.

```json
{
  "key": "reader.unread",
  "context": "Unread posts in the chosen feed",
  "example": [
    {"name": "count", "value": {"Integer": 2}},
    {"name": "feed", "value": {"Text": "Orchard"}}
  ],
  "required": true,
  "one": "{feed} has {count} unread post.",
  "other": "{feed} has {count} unread posts."
}
```

A frame with this message supplies the zero-based control index, key and actual named arguments. Keep control IDs for input. Never send a message reference for a participant's own words, an address value or any part of a public action group. See the [limits](../architecture/host-interface.md#application-messages).

## Make a translation

Close any desktop using the test profile before installing a pack. From the checkout, run these commands using the [installation variables](tn-app.md#take-a-seat). Exporting an inventory checks the package signature. It gives a translator the identity, digest, default text, context and examples without opening the guest.

```sh
package="$bin/packages/publisher.tnapp"
"$bin/tn-app" catalog export "$package" > "$work/inventory.json"
```

A translator needs the exported inventory, the validation command, [pack tool](../../guest-kit/translate.py), Python and OpenSSL 3. Use a JSON list of translations. Each entry supplies `key` and `other`, plus `one` if present in the original. Use every named argument exactly once in each form, in any order. Include all required entries. The [Spanish example](../../applications/catalogs/publisher.es.json) changes “Show my feed link” to “Mostrar el enlace de mi canal”.

```sh
entries=applications/catalogs/publisher.es.json
"$bin/tn-app" catalog check "$work/inventory.json" "$entries"
openssl genpkey -algorithm Ed25519 -out "$work/translator.pem"
key=$(python3 -B guest-kit/translate.py "$work/inventory.json" \
  "$entries" es 1 "$work/translator.pem" "$work/es.pack" --host "$bin/tn-app")
```

Keep the private key with the translator. For this local exercise the command prints the public key into `key`. When receiving a pack from someone else, choose the expected translator key independently. A valid signature identifies who supplied the words. The translator can still misdescribe a button. Read the host's own terms before acting.

## Install, update or recover

```sh
"$bin/tn-app" catalog install "$work/profile" "$package" "$work/es.pack" "$key"
```

With your [network desktop configured](tn-app.md#publish-and-read-an-edition), open Publisher with the same profile.

```sh
"$bin/tn-app" --network home --profile "$work/profile" --language es-MX,en \
  --region es-ES --shortcut Publisher --gui
```

Choose **Publisher** and look for **Elige un canal público** on a fresh profile. The host stores the chosen data under `languages-v1.json`. The application identity, publisher and inventory digest must match. A compatible release can reuse the pack. An incompatible inventory falls back to the bundled text. Admitting an application and selecting its translator are separate decisions. The host reports the translator key and revision on installation and makes the source available in the view.

To update, sign a higher revision with the same key. For a rollback or different translator, remove the current selection first. With the translated application in focus, the line command `translation-remove` removes its selection immediately. For Home, use `catalog remove` with the desktop closed. The following commands remove a particular language or reset the language file after damage.

```sh
"$bin/tn-app" catalog remove "$work/profile" "$package" es
# To discard all language selections and return to English defaults
"$bin/tn-app" catalog reset "$work/profile"
```

Reinstall the desired pack to restore it. The commands leave admission, saved permissions, themes and drafts alone. See the [catalog decision](../decisions/0085-local-message-catalogs.md).
