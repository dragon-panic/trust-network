# Jo takes Notes on the train

Design review for [application delivery and updates](application-releases.md#phase-2-design-application-delivery-and-updates) · 23 December 2026 · [ADR 0086](../docs/decisions/0086-application-releases.md)

Mira sends Jo a link to the editor she used to write a letter. Lee finds the same editor in a photographer's catalog. While Lee is reading the review, the photographer changes the listing. Which editor would **Install** put on Lee's desk?

The host keeps the exact record and bundle Lee inspected. If it can no longer verify or fetch that release, the installation fails. The new target gets its own inspection. Each screen below is a proposed example. Sizes, names and abbreviated identifiers illustrate what to compare. The host uses the full values and makes them available under **Details**.

## Jo opens the link without a desktop

~~~text
Host · Personal / Jo                         Exact release · Details

Notes 1.0.0                  Release 1                61 KiB download
Signed by Notes              Personal · 3a19…          Key 1 · e318…
Record published by Studio   Personal · 72c1…          Revision 8
Signed bundle                bf25…                    Not installed
Compatible                   tn:host@1.0.0            private-1

From the author
    Write a private draft or edit a selected letter.

Optional requests                                      Allowed here
    Read or revise a selected letter                   Ask
    Create a letter in the chosen collection           Ask
    Return the saved reference to the caller           Ask

Run once       Install this release       Find Notes feed       Close
~~~

Mira sent the email. Studio signed the IDS record. Notes signed the declaration. Only Notes can issue a successor for this identity. If Studio republishes a release signed with a former key, require evidence of acceptance of the same release from Notes under that key. Studio's later signature cannot establish when Notes signed it.

Jo chooses **Run once**, types an address, closes Notes and installs it. The address is gone. If Jo had approved saving the letter to the IDS, it would still be there. Show that distinction before closing an unsaved temporary draft. On the installed copy Jo writes a different letter and leaves it unfinished.

## Lee checks the recommendation

~~~text
Host · Personal / Lee                        Photographer's tools

From the photographer
    Notes kept my captions when I lost reception.

Signed review                Photographer · 93cb…     Studio revision 8
Listing points to            Studio · latest          Check target
Reviewed edition             Studio · revision 8      Inspect reviewed

Subscribe to photographer    Close
~~~

**Check target** resolves the stable name independently. If it now points to revision 9, show “The photographer reviewed revision 8” even when the two records identify the same bytes. **Inspect reviewed** opens Jo's inspection screen with the curator and review displayed separately. Lee installs release 1, follows both sources and enables checks at startup. Jo follows neither.

Keep the author's Markdown and each recommendation in separate, bounded text regions. Escape terminal and direction controls. Render link and image labels passively. No markup can draw a host control, contact a server or change focus. An unavailable target leaves the listing readable.

## Lee sees a correction

~~~text
Host · Personal / Lee                       Updates · Explicit install

Notes                         Installed               Offered by Notes
Version                       1.0.0 · release 1       1.0.1 · release 2
Signed bundle                 bf25… · offline         9bd0… · 62 KiB
Signing key                   1 · e318…               2 · 74ac… · rotated
Drafts                        private-1               Same format
Requests                      Four optional           No changes
Remembered revision access    Friday · Studio IDS     Friday only
Photographer reviewed         Release 1               No review

From Notes
    Corrects a missing final line in a reopened letter.

Install after closing Notes     Keep 1.0.0     Compare access     Details
~~~

Lee accepts. The next edit of Friday can use the remembered local decision. A different letter still needs approval. If the provider for Friday changes, the destination check fails until Lee reviews it. Moving **Notes' release storage** changes no destination in that rule.

Later, both people inspect release 3. Jo compares it with release 1 and Lee compares it with release 2. Show the change against each installed version, including required versus optional support and the [actual service requests](../runtime/tn-app/src/desktop/permissions.rs).

~~~text
Added        List all items in your notes collection · Optional
             Your IDS would receive the collection and schema filter.
Changed      None
Removed      None
Current      Friday only · No permission to list the collection

Keep installed version      Review installation      Block listing
~~~

Both decline the wider access. No list request leaves either machine. An installation decision can never grant the new operation. If the host cannot enforce the proposed limit it must refuse the request.

## What each action costs

The [host](../docs/decisions/0030-local-application-authority.md) names the actual parties before contacting them. A public lookup can reveal an interest even when nobody buys a block. A refusal stops the proposed next step. Earlier disclosures, service receipts and evidence of conflicting answers remain.

In the tables, **verify an edition** means check the [public proof](../docs/protocols/publications.md) against the attached network pin, the IRS recognition and assignment, the assigned IDS acceptance and public decision, and the publisher's exact signed record. Require fresh, challenge-bound answers for first admission. **Verify Notes** additionally checks the application identity, credential history and signed declaration. **Fetch** checks the exact retrieval record, reader material, Merkle paths and decrypted bytes, bounded decoding, whole signed bundle digest and size, and equality with the inspected declaration. Check the component digest, interface, required features and worker policy before giving it state.

| Participant action | Requests and checks | Saved locally | If declined |
| --- | --- | --- | --- |
| Inspect catalog | Read the selected publication through the approved Directory or authorities. Verify the edition, curator and separate reviewer's signature over the exact target. | Source observation and reviewed address. | No target lookup. |
| Inspect release | Ask the selected network and IDS for the chosen edition. Verify the edition and Notes. Check stable or exact constraints. | Exact candidate and verification evidence for this review. No component execution or pin. | No package fetch. |
| Find Notes feed | Resolve Notes' descriptor and the named feed. Verify both editions under Notes. | Show the source and its lookup recipients. | No subscription. |
| Subscribe or unsubscribe | Local choice on a verified source. No registration with the publisher. | Private source address and check preference for this context. | Existing sources stay as chosen. |
| Check now or at startup | Refresh selected sources and approved release targets. Verify each edition and Notes. Ask before contacting new parties. | Source history, recommendations, conflicts and highest verified release. | No new lookups. An outage leaves the old result marked stale. |
| Read installed apps, storage and permissions | No lookup. Check the signed inventory request, live persona and local disclosure decision. | Give the permitted fields to this instance only. | The guest receives no inventory. Host recovery stays available. |
| Run once | Recheck online, then fetch from approved suppliers. Use a single host approval bound to the exact bytes. The restricted worker rechecks them. | Evictable blocks and fresh temporary state. Keep evidence for dispatched work. | No instance. |
| Allow once, remember or block | No lookup to set a rule. Check the signed operation and live target. Offer session or remembered access only for installed apps. | Bind a positive decision to its exact scope. Give blocks priority. | No access for this request. |
| Save Friday | Resolve the collection at the IRS. Check the assigned IDS, selected revision, persona's exact signed edit and provider response. | Result or outstanding instruction at the original provider. | No submission. |
| Install or accept update | Recheck online and fetch. Confirm supplier terms separately. Stage and validate before switching. | Profile pin, exact selection, declaration, proofs, reader material and complete objects. Keep the previous working copy. | No switch, execution, grant, default or subscription. |
| Enable automatic updates | Local rule for this profile and application. Check eligibility anew at activation. | Separate authority to install eligible successors between sessions. | Manual installation stays in effect. |
| Launch installed or roll back | No lookup. Verify local bytes, signatures and historical acceptance. Check the current local policy. | Per-persona state. Rollback selects the earlier snapshot and preserves later work and history. | Keep current selection and drafts. |
| Review permissions or change handler | No lookup. Check the live context and the exact admitted release. | Only the confirmed local rule or preference. | Existing choices stand. |
| Offload | No lookup. Confirm loss of offline use. Stop instances and automatic activation. | Drop application pins including rollback. Keep selections, proofs, private state and rules. | Keep offline copies. |
| Restore | Verify and fetch the exact selection again online. Any replacement needs separate inspection. | Rebuild the pin before making the release available. | Keep drafts and the offloaded selection. |
| Delete | No lookup. Confirm the application identity, profile and impact on **all personas**. | Remove pins, selection, snapshots, drafts, grants, rules and defaults. Preserve independent subscriptions and reconciliation evidence. | No deletion. |

## Publication and recovery

Derive the descriptor like [publication home](../src/publications.rs), using the application's GUID, collection name `tn-applications`, key `Address::of(b"descriptor")` and schema `tn/application/1` in the selected network. It names a stable, same-owner [publication](../docs/decisions/0046-publications.md) of schema `tn/publication/1` and form `Feed`. Each entry names an exact `tn/application-release/1` record. Leave home optional. Use ordinary publication references and `tn/publication-review/1` records in place of a separate catalog format.

| Publisher action | Requests and checks | Saved locally | If declined or interrupted |
| --- | --- | --- | --- |
| Sign and submit | Use Notes' separate code signing authority. The record publisher signs the release record and submits to its assigned IDS. Verify acceptance. | Exact signed bytes, objects, reader material, record and submission status. | Record or listing authority alone cannot sign code. Recover the original submission before retrying. |
| Release publicly | Verify supplier agreement and retention receipts. Confirm release of reader material for this exact edition. Verify the signed conditional decision. | Expected prior sequence, decision and proof. | Retention alone leaves the key private. Reconcile an uncertain decision against the original request. |
| Advance latest or list | Read back the immutable release and verify delivery first. Submit and release the stable record or signed publication independently under its owner's authority. | Exact target, predecessor and outcome per item. | Leave the last confirmed listing visible locally and flag uncertainty until checked. |
| Copy this release or Copy latest link | No request. Use a verified [qualified address](../crates/trust-protocol/src/resources/address.rs). | Exact record revision and record digest, or a separately published stable item, on the clipboard. | No clipboard change. |

The record digest identifies the signed IDS revision. The bundle digest identifies the release across mirrors. A content address by itself can check bytes. Ask for an exact release reference and verify its binding to that digest before first use. Never send a digest to arbitrary providers to discover who published it. Use the same offline pin format for all routes.

## What can change between review and launch?

- Bind the decision to the profile, persona, network pin, instance or trusted session, action, current installation, exact candidate and terms. Consume it once. A changed selection, context, terms or installation invalidates it. An updated listing alone cannot replace the candidate.
- Keep [source histories](../docs/decisions/0047-public-mirrors.md) per item. Group recommendations by network, application GUID and bundle digest while preserving each exact review. Track the digest at each signed release number independently. A new listing for old code cannot lower the maximum. Equal numbers with different digests conflict.
- Check [rotation and recovery](../docs/services/directory.md#change-the-signing-key) from retained recognition through every credential change. Require the network's decision and the old and new keys' approvals for rotation. For recovery verify the designated recovery approval in place of the old key. Display recovery distinctly. A current key alone cannot explain a gap. Missing or disputed evidence stops carryover and automatic activation. Preserve blocks.
- Automate only a fresh, continuous, strictly newer, compatible release with no suspension, conflict, expanded operation, scope, destination or adapter effect. Compare against the maximum **before** recording the candidate. Recheck at commit. Keep [remembered decisions](../docs/decisions/0079-participant-rules.md) within their original effective scope and expiry. Never copy handles or session answers.
- Switch between sessions with one durable change of selection. Keep one previous profile pin and frozen drafts per persona. Require explicit consent to move drafts or rebind a handler. For incompatible state, offer a fresh space or stay put. Never overwrite a newer draft during rollback. Keep unfinished requests paused. Reconcile dispatched work independently.
- If an offloaded copy disappears, offer another supplier for the same release, then an explicitly accepted compatible successor of the same verified application. Keep inaccessible drafts until recovery or confirmed deletion. Warn before offload that a unique draft may become unreadable. Offer to open the editor first so the participant can save a service copy under ordinary permissions.

## Acceptance examples

Run these with reviewed inputs under the [worker restrictions](../docs/decisions/0060-application-sandbox.md). Keep the [third-party admission criteria](local-applications.md#safety-criteria-before-running-third-party-bundles) in force.

| Exercise | Observable result |
| --- | --- |
| [Two installations](../features/applications/merkle_releases.feature) | Jo's temporary address disappears. Evict unpinned blocks, disconnect, restart and reopen the installed draft. Lee sees the correction at startup and keeps release 1 until acceptance. Both refuse collection listing. |
| [Recommendations](../features/applications/knowledge_gardens.feature) | Change the target during inspection. Keep the review on revision 8. Feed and catalog entries for the same release yield one candidate with two sources. A second signer named Notes gets a separate identity. |
| [Publication](../features/applications/publications.feature) | Interrupt submission, public release and listing separately. Move from donated storage to Notes' agreement. Retain identity, subscriptions, pins and participant rules. The sponsor cannot sign or publish. |
| [Actions](../features/applications/resource_actions.feature) | Compare CLI and Applications under one persona. Deny inventory disclosure. Switch personas and replay a stale request. No old handle, grant, draft or execution approval crosses the switch. Offload Applications itself and restore from host recovery without Home. |
| [Key changes](../features/network/key_recognition.feature) | Rotate Notes' key, accept release 2 and edit Friday under the same rule. Try recovery with missing evidence and conflicting histories. Neither authorizes automatic activation or a new local allow. |
| [Storage](../crates/trust-local-storage/src/cache.rs) | Exhaust space, interrupt a switch and disconnect the publisher. Each restart selects a complete installation. Offload, restore and delete in one profile. Shared blocks needed elsewhere, service documents, another profile and outstanding receipts survive. |
