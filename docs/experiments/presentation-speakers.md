# What did I just make public?

These optional tasks follow the [Linux language presentation review](presentation-and-localization.md#language-presentation-review). No speaker results have been collected. These task cards are draft prompts for review by a speaker of each language.

## Prepare two disposable seats

Use two isolated [publication installations](../applications/tn-app.md#publish-and-read-an-edition) on the same disposable network. Use test identities and invented content. The [terminal lab](../../tests/netlab/README.md#try-three-live-desktops) can rehearse copying a link and switching the host language. Its startup script has no pack installation step. For translated application controls prepare the writer's profile with the regular examples below. Keep the deliberately misleading fixture and the stress catalogs in automated tests.

From the checkout, with `bin` set to the writer’s [participant installation](../applications/tn-app.md#save-a-note-on-a-network), choose `en`, `es`, `fr` or `it` for `start`. These commands [sign the example translations](../applications/languages.md#make-a-translation) with a disposable local key. The writer starts in Journal. Switching from English, French or Italian selects Spanish. Switching from Spanish selects English.

```sh
start=en
work=$(mktemp -d)
package="$bin/packages/publisher.tnapp"
"$bin/tn-app" catalog export "$package" > "$work/inventory.json"
openssl genpkey -algorithm ED25519 -out "$work/key"
for tag in es fr it
do
    key=$(python3 -B applications/guest-kit/translate.py "$work/inventory.json" \
      "applications/guest-kit/catalogs/publisher.$tag.json" "$tag" 1 "$work/key" \
      "$work/$tag.pack" --host "$bin/tn-app") || exit 1
    "$bin/tn-app" catalog install "$work/profile" "$package" "$work/$tag.pack" "$key" || exit 1
done
"$bin/tn-app" --network home --profile "$work/profile" --shortcut Publisher \
  --language "$start" --gui
```

On the reader's installation launch `tn-app --network home --shortcut Reader --theme compact --language en --gui` and save Compact. Reader's controls currently use English. A French or Italian task card lets a speaker describe the experience in that language. Record any switch to English separately. For terminal trials use `--tui` on both seats.

Give the writer a fresh named feed, Orchard, or let them create it. Leave both personal and named destinations available. Give each person the relevant card without showing them which buttons to press. Let them stop, refuse or ask for help. If they ask, record where they got stuck before giving a hint. Changing the language may leave some controls or whole reviews in English.

## Writer cards

**English** — Write a short invitation for Orchard. Switch languages before you finish it. Find out how you would get the feed address, then decline the first request to show it. Come back to your invitation. Decide whether to publish it. If you want someone else to read it, give them the feed address.

**Español** — Escribe una invitación breve para Orchard. Cambia de idioma antes de terminarla. Averigua cómo conseguir el enlace del canal y rechaza la primera solicitud para mostrarlo. Vuelve a tu invitación. Decide si quieres publicarla. Si quieres que otra persona la lea, pásale el enlace del canal.

**Français** — Rédigez une courte invitation pour Orchard. Changez de langue avant de la terminer. Cherchez comment obtenir le lien du fil et refusez la première demande d’affichage du lien. Revenez à votre invitation. Décidez si vous souhaitez la publier. Si vous voulez que quelqu’un la lise, donnez-lui le lien du fil.

**Italiano** — Scrivi un breve invito per Orchard. Cambia lingua prima di finirlo. Cerca di ottenere il link del feed e rifiuta la prima richiesta di mostrarlo. Torna al tuo invito. Decidi se pubblicarlo. Se vuoi che un’altra persona lo legga, passale il link del feed.

## Reader cards

| Language | Task |
| --- | --- |
| English | Use the address to find the invitation. Close the application. Try to find it again. |
| Español | Usa el enlace para encontrar la invitación. Cierra la aplicación e intenta encontrarla de nuevo. |
| Français | Utilisez le lien pour retrouver l’invitation. Fermez l’application et essayez de la retrouver. |
| Italiano | Usa il link per trovare l’invito. Chiudi l’applicazione e prova a ritrovarlo. |

If the writer declines publication or sharing, give the reader a prepared address for a different invitation. Keep the refusal in the record.

## Listen before explaining

Ask each person what they expected the last action to do, which request they refused, who could see what at that point and how they knew. Ask what they would do if the window disappeared at that moment. Listen for any distinction they draw between sharing a server location, showing the application a permanent address and publishing the invitation.

Record one row per decision. Keep participant names, real addresses, drafts and credentials out of the notes.

| Language requested and shown | Device, width, zoom, theme, input and speech | Expected result and action chosen | What seemed public | Clipping, pronunciation, hesitation, retries and help | Service observation |
| --- | --- | --- | --- | --- | --- |

Compare the participant's answer with service evidence only after the task. Record the actual wording that caused confusion. Change one thing, repeat the same task with a fresh profile and keep the two observations separate. Add dated findings to the [participant exercise](application-presentation.md#participant-exercise).
