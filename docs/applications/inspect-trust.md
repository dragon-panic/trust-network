# Inspect Trust

Open **System Manager → Activity → Inspect Trust** or use **Permissions → Inspect Trust**. Select a check for the corresponding event. In the terminal press End to reach the examples. Opening the review reads the local buffer. With `--no-activity` only the examples remain.

## Follow a save

[Save a note](tn-app.md#save-a-note-on-a-network) and find the same action number in **Permissions → By application → Notes** and **Inspect Trust**. A host approval can precede a failed signature. **Sent a record** means the client wrote the request. If the reply goes missing, look for **Submission outcome unknown**. An acknowledgment identifies the accepted revision and the digest of its signed record.

Each age measures time since the local observation when you opened the review. A signature checked today can cover an older record. The endpoint is where the client obtained the reply. An earlier IDS may have accepted a record now served by another provider. Where the session retained only the issuer's role, its ID appears as unavailable. The [session limits](tn-app.md#inspect-this-session) apply here too.

## Compare editors before launch

From a checkout with the [desktop built](../../GETTING_STARTED.md#build-on-linux), inspect these signed packages without opening a guest.

```sh
target/debug/tn-app releases inspect applications/fixtures/notes.tnapp
target/debug/tn-app releases inspect applications/fixtures/observe.tnapp
```

Read the signed `declaration` for offers and required and optional features. The host lists `broad_features` separately. A broad feature cannot identify each possible request. For text, `host_support` names the applicable desktop or preview and `decision` explains which approvals remain. The `network_adapter` lists possible calls. Look in [Last text request](tn-app.md#inspect-this-session) for what happened on this desktop.

In each `text_adapter` row, `application_control` explains who selects the address, operation, fields and recipients. Notes supplies text. The host builds the record and the assigned IDS can read it. Observe's isolated preview gets selected outcomes once. Compare the same fields in **Inspect Trust** for recorded uses of the text adapter.

The separate `control_examples` section and the desktop examples assume every request is allowed. They illustrate four interfaces, including the [private edit trial](../../features/applications/checked_edits.feature). A host that seals the edit can check its inner schema. If the guest seals it, the host can still constrain the outer IDS submission. For an arbitrary instruction to River, the host can report sending bytes to River. Only the endpoints know the inner action. These examples add no operations to the release.

## Compare the two photo fixtures

Both examples use Bridge v1. River Archive can keep the encrypted bytes for a year and you can still lose the picture by losing the key. The restoration processor sees the original. Valley Lab reviewed one build. Which build handled this job remains unknown.

Follow River's promise through the deletion request, timeout and recovered signed answer. The statement covers River's working copy. Backups and other people's copies remain unknown. The [disclosure exercise](../../tests/application-runtime/disclosures.py) checks that distinction with a simulated processor. The desktop examples contain illustrative times and send nothing.
