# Follow a workshop channel

Use [Resources](tn-app.md) to open the same private history in Reader, Publisher or Chat. The workshop decides who can read and post. Each writer's identity data service (IDS) keeps that writer's signed stream. The workshop operator holds the keys. People who have already read a post can keep it. Anyone who knows a discovery topic may see when publishers announce changes.

## Start with a local workshop

Use the reviewed desktop packages. [Create a second network](tn-node.md#create-another-network) named `workshop` with founder `mira-class`. Start it with the following command in place of the ordinary start command. Copy the Directory GUID from the ready message.

```sh
tn network start workshop --records
```

Have Jo and Lee [join and obtain circuit permissions](invitations.md#join-a-local-workshop). For each participant, restart the agent in its private terminal after enrollment. The `--channels` option allows the host to request a private event signature after confirmation. Keep it off for a read-only trial. Public publishing has its own [agent option](signing-agent.md).

```sh
tn-agent serve --desktop --channels
```

On Mira's installation, set `DIRECTORY` to that directory GUID and `JO` and `LEE` to the two local subject GUIDs. Mira must be the active CLI persona. Review the workshop proposal in the operator terminal. The workshop sets up the channel and source assignments. Copy the returned channel GUID into `CHANNEL`.

```sh
tn persona use mira-class --network workshop
tn channel create water --directory "$DIRECTORY" --member "$JO" --member "$LEE"
```

On each other participant's installation, select that participant's enrolled persona and include all known writers, including yourself. Set `MIRA` to Mira's local subject GUID.

```sh
tn channel follow "$CHANNEL" --author "$MIRA" --author "$JO" --author "$LEE"
```

The CLI checks current access before saving this list. The desktop reads the same list under the pinned issuer and subject. Repeat `tn channel follow` with the complete list to add writers. A missing writer can leave replies without their parent. Omitting yourself also removes the local send control on refresh. To remove this local shortcut, run `tn channel unfollow "$CHANNEL"`. This leaves the workshop membership and saved copies unchanged.

## Read and reply

Bind the host to the intended persona on this network. These commands are for Mira. Jo and Lee substitute their local persona name, such as `student`, for `mira-class`. For a single network named `home`, use `tn start --records` and substitute `home` and your enrolled persona throughout.

```sh
tn program --network workshop bind tn-app mira-class
tn program --network workshop use tn-app mira-class
tn-app --network workshop --shortcut Resources
```

1. Open **Resources**, choose **List private channels**, and approve the local listing. Pick the channel GUID. Choose **Just once** beside Reader, Publisher or Chat. Use **Open with** to override a remembered handler.
2. In Reader or Publisher, choose **Refresh private feed**. In Chat choose **Check for messages**. Confirm the selected network and channel in the host. The client polls the supplied author list. A source gap means some messages could be missing. A picture marked **withdrawn · source unavailable** has a verified withdrawal in your saved history. **Source unavailable** alone says nothing about whether the author withdrew anything. Refresh again after the connection recovers.
3. Use **Follow privately** to remember this channel in your private profile. **Stop private follow** clears that preference. These clients refresh on demand. They keep no background watch. **Earlier messages** and **Later messages** move through the verified history. **Mark read** advances that author's position through the selected event. **Pin original** remembers the precise revision, including after a correction. These choices survive changing applications within the same host profile and persona.
4. Write a private draft in Publisher or a message in Chat. Choose **Send privately** or **Reply** beside a post. Review the author, channel, audience, destination and exact proposed text in the trusted host. Confirm the separate record signature at the agent. The agent can check the destination and operation while the host sees the plaintext. After sending, refresh to see new replies. If you lose the reply, [check the pending send](#recover-an-interrupted-send).
5. **Correct privately** sends another revision of your own work. **Withdraw post** leaves a signed withdrawal in the source. **Hide locally** filters your own views. Other readers still see the post unless workshop moderation or the author's withdrawal affects their access.

## Share one photograph

If the original belongs to a personal network, decide first whether to release a copy. Save only the chosen file under that network’s permission. Open the workshop under your separate workshop persona and review the audience again. Include an attribution in the caption only with permission to identify the original author. The signature identifies the workshop sender. The caption alone cannot authenticate a personal identity.

Mira can choose a local original before opening a channel. Set `PHOTO` to a regular JPEG or PNG file. The host checks the file signature and size. It does no image conversion. The limit is 64 MiB including 40 bytes of encryption overhead.

```sh
tn-app --network workshop --shortcut Resources --channel-attachment "$PHOTO"
```

Open the channel in Publisher or Chat, refresh and write a caption. Choose **Send with selected photo**. The other send buttons, corrections and replies stay text-only. Check the path, byte count, SHA-256 digest, audience and caption in the trusted prompt. **The entire original goes to the readers**, including embedded coordinates and camera data. The guest receives neither the path nor the image bytes.

The host spends this file choice when it opens the review, even if you cancel. After approval the host reads the file again. A changed digest stops the send. Restart with the option to choose another photo. The agent shows the length and digest of the encrypted attachment, which differ from those of the local original. A retry uses the encrypted copy held with the signed proposal.

A refresh never fetches an attachment. **Save attachment** checks the selected event, current access and every byte before saving. By default the copy stays in the encrypted profile. To save a plaintext file, start the desktop with `--export PATH` pointing to a new file and verify the path in the host prompt.

## Recover an interrupted send

After an interruption, reopen the same channel with the same profile, network and persona. You can switch between Publisher and Chat. Refresh before typing a replacement. A draft alone leaves the send button available. Once you sign, the host saves the exact operation in the encrypted profile before dispatch. One pending operation holds that writer's place in that channel.

- If your source already contains the operation, the host reports **Recovered prior acceptance**. Refresh again to post.
- **Retry pending send** asks before sending that same signed operation to your currently assigned provider. Check the provider and key, especially after a handoff.
- A different writer using your persona may have taken that sequence. The channel's terms or your signing key may also have changed. **Retire superseded send** keeps the encrypted proposal locally and releases its place. Refresh and review any new draft separately.
- If your source is unavailable, the outcome is unknown. Leave the pending send alone until a refresh succeeds. Cancelling a review leaves the previous state intact.

## Check the boundary

Opening **Networks** cancels a pending host review. A late approval cannot release the draft. The draft belongs to the selected application, channel, persona and network. Return to the same place and persona to review it again.

The [installed exercise](../../tests/application-runtime/channels.py) uses three local personas and separate signed packages. It rejects a private post under public-only signing authority and checks shared reading state, a reply, a pinned original, a correction and a withdrawal. It also checks draft isolation between personas and cancellation when switching networks. It interrupts dispatch on either side of acceptance, changes applications and races another profile for the same sequence. Reader declines a multi-part photo download, then accepts and verifies it. Withdrawing the post removes the download control on refresh and leaves the earlier copy intact. Run `~/.local/bin/tn-ipc-test apps channels` after the [application build](../../tests/sandbox/README.md#check-local-applications).

See the [application authority decision](../decisions/0096-private-channel-apps.md) and the [verified stream client](../../src/channels.rs).

For protocol details see [channel authority and history](../protocols/channels.md). The [workshop measurements](../experiments/channels.md) distinguish these installed clients from simulated writers.

## Change the workshop

For a class created with `tn channel create`, the local operator can act as the workshop authority. Anyone with access to the local operator socket can request a decision. Check the network, channel, revision and action at the operator console before approving. The signed decision names the workshop itself. A delegated moderator who uses the [SDK](../protocols/channels.md#verify-a-workshop-decision) must still act under their own identity and within the fields the workshop allowed. Keep one revision history under the local operator when using these commands. An independently edited history can cause a revision conflict.

The number after the channel GUID is the expected current definition revision. Get it from `tn channel create` or `tn channel follow`. A successful decision returns its new revision and signed receipt reference. This example starts at revision 1 and selects Jo’s first message by his workshop GUID and source sequence. Keep the workshop Directory running.

```sh
tn channel manage "$CHANNEL" 1 hide "$JO" 1
tn channel manage "$CHANNEL" 2 rotate --content
tn channel manage "$CHANNEL" 4 remove "$JO"
tn channel manage "$CHANNEL" 6 appoint "$LEE"
tn channel manage "$CHANNEL" 7 retire
```

- **Hide** changes the shared moderated view. Add `--reveal` to the hide command at a later revision to reverse it. Only the author can withdraw the underlying attachment.
- **Rotate** replaces the content key with `--content`, the discovery address with `--topic`, or both with both options. Each rotation consumes two revisions. The first freezes access, the second reopens it. The operator keeps the original secrets and all replacements in private storage. Existing members retain their earlier downloads.
- **Remove** ends one direct seat in this operator’s class and rotates both secrets. An instructor must be replaced before removal. The frozen interval also covers the old topic permissions and the new permissions for the remaining class. If a provider stops halfway through, restore it and repeat the exact command with the same expected revision. The operator reuses the saved keys and signed decisions. A different request at that revision fails. The removed subject can still have independent grants.
- **Appoint** selects another current class member. Changing instructors keeps the channel GUID and every event pin.
- **Retire** ends participation permanently. Earlier personal copies and separately authorized storage agreements have their own lifetimes.

This setup accepts up to 32 distinct local subjects including the founder. The local operator holds the class signer and persists setup and transition records under its private network home. Protect that directory with the same care as the network wallet. Store the administration records and the control IDS together when preserving the installation.
