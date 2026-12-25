# Administrator’s guide to identity, groups and access

For a first introduction to identities, groups and services, [explore the basic ideas](../concepts/README.md) or [read the workshop story](start-here.md).

Jo leaves the irrigation class on Thursday. Mira still wants him at the orchard on Friday. She takes him off the class roster. He loses access to the class channel and can still read her directions. Both decisions worked.

When someone asks you to “remove Jo”, ask **what should Jo still be able to do tomorrow?** That tells you whose decision needs to change.

| Situation | Who acts | What to check |
| --- | --- | --- |
| [Jo joins the workshop](#admit-a-participant) | Participant and network operator | The right person enrolled on the right network with the intended recovery signer. |
| [Jo can connect but gets a refusal](#trace-a-refused-request) | Participant, operator and provider | Identify the first missing permission before widening access. |
| [The editors change](#give-a-group-a-job) | Group administrator and resource owner | A former editor loses publishing rights and keeps an independent reading grant. |
| [Jo leaves the class](#change-a-workshop) | Workshop operator | The remaining class can continue. Jo cannot open the channel again. |
| [Mira stops sharing one note](#withdraw-the-note) | Mira and her storage provider | The withdrawal receipt names the right grant. |
| [A signing key goes missing](#handle-a-lost-or-exposed-key) | Participant, recovery signer and operator | Determine who could act under the same identity after recovery. |
| [Two operators claim one network GUID](#resolve-a-disputed-network-guid) | Each local operator | Verify which key this network accepts before using a link or approving an agreement. |

[Try the local exercise](#try-it-with-two-personas) to see how membership, suspension and withdrawal interact. Compare [what the protocol requires](internals/authorization.md) with [how the software checks the grant](implementation/authorization.md).

## Trace a refused request

**Authentication** answers “Who is calling here?” **Authorization** answers “May this caller do this particular thing now?”

A GUID identifies a subject. A credential pairs that GUID with a public key. Compare all 64 digits of the [key fingerprint](../applications/tn.md#read-ids-and-fingerprints) with a trusted source. A signature proves someone controlled the corresponding signing key. You still need a reason to believe the person behind it is the Jo you invited. That’s why it matters who approved his enrollment and who can replace his key.

Walk through Jo’s request to read Friday’s note in order.

1. **Which Jo?** A persona is a local name. The context `jo@home` selects a persona and a network. Run `tn --context jo@home whoami` and compare the subject GUID and recognized key with the enrollment. A desktop program has its [own persona selection](../applications/tn.md#share-a-persona-with-a-program). Check `tn program --network home show tn-app` if the CLI works and the desktop fails.
2. **Which network?** The installation pins a network GUID and public key together. Compare the primary network and storage fingerprints in `tn status` with the ones you recorded at setup. The network’s Identity Resolution Service (IRS) records which signing key it recognizes for each subject. The same person can have different subjects or keys on different networks.
3. **Can Jo reach the service?** Jo proves control of his key by signing an introduction bound to the network and destination. The operator decides whether Jo may open a circuit to that service. A restricted circuit sets an upper bound on operations. Even a collection owner needs a different circuit to list items after opening one for a single read.
4. **Can Jo find the note?** The IRS also records which Identity Data Service (IDS) holds Mira’s collection. Check permission to look up that assignment and permission to reach the assigned IDS separately. Withholding a lookup leaves a reader who already knows the route with useful information.
5. **May Jo read this item?** The IDS checks the authenticated caller, requested operation, resource and current authority. Check the owner, provider, item key, deadline and withdrawals. If access depends on a group, check the provider’s access to the roster too. An agent approving a signature cannot give Jo a right at the IDS.
6. **Can Jo use the result?** A successful read of [encrypted data](../applications/private-collections.md) can yield ciphertext. Check who holds the decryption key before changing any service permission.

For a report of one request, use `tn --context jo@home get "$LINK" --activity`. Keep the diagnostic output private. If the agent refuses to sign, inspect [the program’s signing access](../applications/signing-agent.md#check-current-signing-access) before changing a network rule.

## Admit a participant

Have Jo use his own installation. Compare the invitation digest over a channel you already trust. Review the network key and recovery signer together. A signer chosen at enrollment can approve a replacement credential if Jo loses his key.

After joining a [local workshop](../applications/invitations.md#join-a-local-workshop), Jo runs `tn network enroll student --network workshop --fresh --offer OFFER_ID` with an unused persona name. This creates a fresh workshop identity so Jo can participate without presenting his personal identity. Match the applicant and offer at the operator console. Record the **workshop subject GUID** for the class roster.

After enrollment the workshop operator permits two circuits. Substitute Jo’s subject GUID and the network and storage GUIDs from `tn network status workshop`.

```sh
tn network permit workshop JO_ID NETWORK_ID
tn network permit workshop JO_ID IDS_ID
```

Jo can now contact the directory and storage. Give him the particular seat or grant he needs. To end access to a whole service, repeat its permit command with `--deny`. Check what else Jo uses there first. If you lose a reply to a permission change, [recover the original operation](../applications/invitations.md#recover-a-permission-receipt).

## Give a group a job

Mira owns a publication. She wants whoever is on duty this month to deliver signed editions. She gives the Collection service a grant for the direct members of Editors. Next month the roster administrator can change the shift without asking Mira to sign a grant for every new editor.

| Grant names | Who may exercise it |
| --- | --- |
| `Identity(Jo)` | Jo under his own credential |
| `Identity(Editors)` | The group acting under its own credential |
| `MembersOf(Editors, Direct)` | Each eligible caller under their own credential, after a fresh roster check |

A **role** bundles named permissions. In the [editor example](../protocols/authorization.md#check-a-group-before-delivering-an-edition), Editor version 1 lets Jo submit an edition and subscribe to publication notices. Mira still signs each edition. A separate personal grant lets Jo query an edition. The signed grant fixes the role version, network, service, profile, scope and deadline. To change those terms, issue a new grant and withdraw the old one if it should end.

**Who can change the roster?** The group has its own local identity. It can authorize an administrator to admit people, remove them or both. Each change needs the group’s signature and a request from the named actor. To replace an administrator’s rights, the group submits the complete new permission list for that actor. An empty list clears those rights. Review the administrator’s own membership separately.

**Who can see the roster?** Checking your own eligibility, checking someone else, listing the roster and following changes are distinct operations. Give the Collection service enough access to check a caller. The roster provider can see whom it checks and when. A failed lookup supplies no group authority. Jo’s independent query can still succeed. Removal takes effect on the next check. A request that already passed can finish.

These are [Collection and group SDK operations](../protocols/authorization.md#check-a-group-before-delivering-an-edition). `tn group` organizes local collection names. `tn community` manages a [club desk](../applications/communities.md). For a class, use the workshop controls below. Only channels that explicitly allow [nested readers](../protocols/channels.md#include-a-local-group-of-readers) follow local group links for reading. Nesting confers no editor or posting rights.

## Change a workshop

A class created with `tn channel create` includes the founder and up to 31 other local subjects. Check the whole list before approval. Each member can read back issues, post and observe activity. The CLI has no command to add a student to an existing class. The workshop operator holds the class signer, the control IDS can read the keys, and the record Directory sees publisher identities and timing.

Reader, Publisher and Chat share the channel. Removing the shortcut with `tn channel unfollow` changes only that local list.

- **Change instructors.** Appoint another current member first. The former instructor keeps a seat until removed.
- **End a seat.** Remove the subject. The operator freezes the channel, changes the roster and topic permissions, rotates the content key and discovery address, then reopens for the remaining class. Earlier copies remain with whoever saved them.
- **Recover an interrupted removal.** Restore the original operator, control IDS and record Directory. Repeat the exact command with the original expected revision. The operator resumes with the saved decisions and keys. Check that a remaining member can open the channel and the departed member cannot.
- **Deal with one post.** A reader can hide it locally. A workshop moderation decision changes the shared view. The author can withdraw it. None of these actions removes a member.

See [workshop commands and revision examples](../applications/channels.md#change-the-workshop) for appointment, rotation, moderation and permanent retirement. Preserve the operator’s private administration records together with the control IDS.

## Handle a lost or exposed key

**Routine replacement while Jo controls the old key.** Run `tn --context jo@home key rotate --to winter` with a fresh key name. Approve with both keys, check `tn --context jo@home whoami` and refresh the backup. The subject GUID stays the same. Repeat with the same name after a lost reply. [Other networks decide separately](../applications/tn.md#rotate-on-one-network).

**Loss without the old key.** Check the original recovery designation. The [recovery exchange](../services/directory.md#change-the-signing-key) requires the designated signer’s approval and proof of control of the replacement key. Verify the person independently before approving. Recovering a signing identity leaves the separate problem of [recovering private data and keys](../applications/recovery.md).

**Possible theft.** The operator can [suspend the local subject](../applications/tn-node.md#suspend-a-local-identity) immediately. Inspect the status revision first. Use `$TN_HOME/operator` for the primary node or `$TN_HOME/nodes/workshop/operator` for a workshop created under `--at "$TN_HOME/nodes"`.

Suspension blocks new introductions and ordinary requests on existing circuits. A request already checked can finish. Established public Directory queries have a [window of up to 60 seconds](../services/directory.md#freshness-and-history). Suspension also blocks key replacement, including recovery. **Reinstating Jo while someone else holds his key lets that person act as Jo again.**

Before reinstating, review direct grants, other providers, memberships and circuits. Withdraw unwanted rights and rotate exposed secrets. If the old credential cannot safely be used again, keep it suspended while you verify a fresh application and approve rights individually. Permanent expulsion reserves the old GUID. Review any new applicant separately.

## Resolve a disputed network GUID

Oaxaca and Portland send invitations with the same network GUID and different keys. A link containing that GUID cannot tell you which operator the sender meant. **Ask the sender which key they intended** and compare fingerprints over a trusted channel. A [qualified link](../applications/tn.md#navigate-between-providers) requires a matching selected context. It cannot switch networks or settle the dispute. Two communities can interpret the same link under [different local choices](../design/trust-network-design.md#identity-scope-federation-and-conflict).

There are two decisions to inspect.

1. **Participant attachment.** A conflicting `tn network join` shows both key fingerprints, refuses the rival key and leaves the installed attachment working. To change it, [verify and replace the attachment](../applications/invitations.md#resolve-a-changed-network-key). The invitation digest covers a different document from the key fingerprint.
2. **Operator approval.** The first approved peer operation pins one authority per foreign GUID across the network. The network reserves its own GUID. On the primary operator installation, run `tn federation peer --guid NETWORK_GUID` to inspect the choice. With an attachment named `family`, `tn federation peer family` compares `installed` with `attached`. Changing the attachment leaves the operator’s decision intact.

To switch, [replace the peer authority](../applications/federation.md#check-or-replace-a-peer-authority) using the current revision and both verified key fingerprints. Inspect the result again. Old agreements remain history. A [sponsored visitor](../applications/federation.md#sponsor-a-visit) keeps the local seat through its own terms. The former sponsor cannot renew it while unselected. Choosing that key again can revive unexpired evidence and mandates. To recognize both branches concurrently, [one needs a different GUID](../decisions/0100-peer-authority.md).

## Try it with two personas

Use disposable data. One person controls both personas and the operator in this exercise. It tests service decisions on a single installation. For separate custody, [give Jo his own installation](#admit-a-participant).

After [building the CLI and operator](../../GETTING_STARTED.md#build-on-linux), follow [Start a personal network](../../GETTING_STARTED.md#start-a-personal-network) through [Save Friday’s note](../../GETTING_STARTED.md#save-fridays-note), starting the operator with `tn start --records` in place of `tn start`. Keep the three terminals open. In the participant terminal keep `key` from the note and set `DIRECTORY` to the record Directory GUID in the operator’s ready output. Mira uses `personal@home`.

Run commands individually. Some refusals are intentional. Check each agent and operator prompt before typing `yes`. Press Enter to decline.

### Enroll Jo and open the class

```sh
tn -o json whoami
tn persona create jo
tn network enroll jo --network home
tn --context jo@home -o json whoami
```

Set `MIRA` and `JO` to the respective `identity` GUIDs from the two reports. The local enrollment includes initial circuits. Commands without `--context` still use Mira.

```sh
tn -o json channel create water --directory "$DIRECTORY" --member "$JO"
```

Set `CHANNEL` to the returned `channel` GUID. Expect revision 1. Following checks current access and replaces the local source list, so include both writers each time.

```sh
tn --context jo@home channel follow "$CHANNEL" --author "$MIRA" --author "$JO"
tn access lookup notes "$JO" --allow
LINK=$(tn address "notes/$key")
tn --context jo@home get "$LINK"
```

Jo can open the class and locate the collection. Expect **resource permission denied** for the note.

### Share one item for an hour

```sh
through=$(( $(date +%s) + 3600 ))
tn -o json access grant "notes/$key" "$JO" --through "$through" --preview
```

Check the network, provider, owner, reader, item and deadline. The grant covers **replacements at this key** through the specified Unix second, inclusive. It gives Jo no collection listing or right to grant access to someone else. Set `REVIEW` to the returned `review` digest and keep the same deadline.

```sh
tn -o json access grant "notes/$key" "$JO" --through "$through" --review "$REVIEW"
tn --context jo@home get "$LINK"
```

Save the resulting `grant` digest as `GRANT` for withdrawal. Jo should see “Meet at the orchard”.

### Remove Jo and test both decisions

```sh
tn channel manage "$CHANNEL" 1 remove "$JO"
tn --context jo@home channel follow "$CHANNEL" --author "$MIRA" --author "$JO"
tn --context jo@home get "$LINK"
```

Channel management takes the **current** revision. Expect revision 3 after the freeze at 2. Jo’s fresh channel request fails. The note still opens. For an ordinary departure, stop here.

### Suspend and reinstate the test subject

Subject status takes the **next** revision. Check for active status at revision 0 before using these numbers.

```sh
tn-node --home "$TN_HOME/operator" subject "$JO"
tn-node --home "$TN_HOME/operator" subject "$JO" suspend 1
tn --context jo@home get "$LINK"
```

Expect **subject suspended**. Find `GRANT` in `local_ids_grants` in the suspension output. This inventory covers unexpired direct grants at the local IDS. You still control both test keys and want that grant to resume.

```sh
tn-node --home "$TN_HOME/operator" subject "$JO" reinstate 2
tn --context jo@home get "$LINK"
tn --context jo@home channel follow "$CHANNEL" --author "$MIRA" --author "$JO"
```

The note opens again if the hour hasn’t elapsed. The class stays closed.

### Withdraw the note

```sh
tn access withdraw "$GRANT"
tn access list
tn --context jo@home get "$LINK"
tn get "notes/$key"
```

Check for `withdrawn` on that grant. Mira’s local list verifies the provider’s signed receipt. If it shows `withdrawal_pending`, [retry the same withdrawal](../applications/tn.md#preview-and-withdraw-an-item-grant) when the provider returns. Jo’s new read should fail and Mira’s should succeed. If Jo can still read, look for another grant covering that item. Jo can keep a copy he already saved.

[Stop the test network and lock the agent](../../GETTING_STARTED.md#stop-and-plan-for-recovery).
