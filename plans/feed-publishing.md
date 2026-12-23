# Choose a feed once and keep posting

**Proposed experiments · 23 December 2026** · [Publishing design](../docs/trust-network-publishing.md) · [Feed setup decision](../docs/decisions/0083-feed-setup.md) · [Participant guide](../docs/applications/tn-app.md#post-to-your-personal-feed)

Mira opens *Orchard*, writes “Plums are ripe” and chooses **Post publicly to Orchard**. Tomorrow she writes “Bring a bucket” and does the same thing. Jo can find both posts through the link she sent him on Friday. Mira also has a draft in *Concerts*. It stays there.

The feed settles where Mira is working and who can read the result. The action settles which words she wants to publish now. Ask again when the answer she gave no longer covers what will happen.

## Starting point

[Dragon’s feedback](../docs/experiments/application-presentation.md#feed-selection-and-feedback) establishes the intended ordinary interaction. The working tree already contains a [feed chooser and separate drafts](../applications/guest-kit/desktop/src/editions/feeds.rs), [host checks](../applications/tn-app/src/desktop/publications/composer.rs) and [posting and recovery](../applications/tn-app/src/desktop/publications/feed.rs). Start by evaluating that implementation. Keep the existing advanced editor available for individual releases, mixed selections and storage decisions.

The current composer offers public feeds. Setup can disclose the server locations of whole collections. The first post creates the public list. A saved follow is private and Jo refreshes it manually. These facts matter when interpreting a trial.

Keep [presentation](application-presentation.md) independent. It can use fixed examples of a draft, a review and a result to test layout, themes, accessibility and A2UI. Changes to publication behavior, permissions, records, recovery and service traffic belong here. None of the experiments below is a prerequisite for continuing the presentation work.

## 1. Try the ordinary day first

- [ ] Give someone two tasks without a tour. Start an orchard feed and help Jo read it. Then leave an unfinished concert announcement, restart Publisher and send a second orchard post. Let them choose where to work and how to get back.
- [ ] Repeat with a personal home that already contains a concert program. Check that creating *Orchard* leaves the program intact. Try the same named feed on a second desktop and the same name under another persona.
- [ ] Record each setup question, later desktop confirmation, independent signing-agent request, mistaken destination, abandoned draft, copy repair and retry. Count the first and second posts separately. Ask afterward what became public during setup, who could read each post, what Publisher learned when the link was shown and when Jo would see the next post.

**Pass condition.** With the same terms, each post takes one deliberate public action and zero further desktop approvals. Setup sends no draft. Switching feeds, editing and reopening send no post. Each destination keeps its own draft and address. Jo can refresh the original link. Keep participant words and observed mistakes separate from scripted results. A failed task should identify the next change to try.

## 2. Find exactly when the host should stop

Use two independent profiles for Mira and one for Jo. Start with the [signed service exercise](../tests/application-runtime/presentation.py). Change one condition per run and inspect the work, the signed list and the public version independently.

| Change | Expected result |
| --- | --- |
| Mira declines sharing a server location during setup | No draft leaves the desktop. Name the collection the decision covers. A previously public location stays public. |
| The displayed feed, text, guest release, persona or network differs from the proposal | Refuse the stale action before sending the text. Require a fresh action in the correct context. |
| A second desktop posts before the first sends its text | Explain what changed. Cancelling preserves the local draft and the other desktop’s entry. |
| Another entry arrives after the work is public | Show that the work is already readable by link. Offer to add it to the new list while preserving every existing entry. |
| The feed or works provider moves | Check both assignments again before dispatch. Stop before sending text to an unreviewed provider. After a verified move, Jo’s existing link should still work. |
| The home has an unpublished edit, a mixed program or no verifiable current version | Leave it untouched. Offer a separate feed or the advanced editor. |

- [ ] Compare a generic change warning with a short explanation naming the actual difference, such as “Another desktop added one post. Keep it and add yours above it?” Test whether the participant can predict what cancelling will leave behind.
- [ ] Test a substituted proposal and an old activation after switching feeds. Check the desktop activity record, agent requests and service records separately. A saved setup can never authorize a guest to publish in the background, grant access, buy storage or bypass the signing agent.

## 3. Recover one post without guessing

The [work](../docs/decisions/0068-individual-works.md) and its listing each have a signed write and a public release. Follow the [release recovery decision](../docs/decisions/0067-publication-release-recovery.md). Interrupt each of those four operations after acceptance and before the desktop records the reply.

- [ ] Restart and check the original submission before retrying. Repeat after changing feeds, editing the draft and using a second desktop. Check whether **Check last submission** finds the right attempt when another feed was used more recently.
- [ ] Try identical text in two feeds, an intentional repeat in one feed and a retry of one unfinished attempt. If recovery is ambiguous, prototype a per-feed list of unfinished attempts keyed by the host’s existing generated entry ID. Compare it with the current lookup by feed and text.
- [ ] Check what Jo can actually open at each stop. Distinguish a local draft, a server save, a public work missing from the list, a listed work and an uncertain outcome. Keep the original draft and evidence available while the outcome is unknown.

**Pass condition.** Checking never repeats a write. Resuming creates at most one work and one listing for the attempt. A deliberate new post can repeat the same words. No retry silently drops another entry, transfers a draft to a different feed or claims that an already public work is private.

## 4. Test the ninth post and the cost of a routine post

- [ ] Publish eight short entries, then attempt a ninth. Record the first point at which an inline list no longer fits. Verify that refusing additional storage leaves the earlier eight readable, the draft recoverable and the bill unchanged.
- [ ] Try continuing at the same address through the [existing streamed publication path](../applications/tn-app/src/desktop/publications/streams.rs). Show provider, cost and duration before commitment. Compare the steps with opening the advanced editor manually. Verify Jo’s saved link and an old exact reference after the transition.
- [ ] Measure assignment lookups, public checks, signatures, writes, elapsed time and bytes on the first, second and eighth posts. Inspect [discovery](../applications/tn-app/src/desktop/publications/discovery.rs) for repeated checks within one action. Only combine checks if the changed-provider and interrupted-write trials still pass.

**Decision.** Keep the explicit limit until the same address, earlier entries and independent storage consent survive the transition. Record measured savings before adopting any lookup shortcut.

## 5. Decide what following promises

- [ ] Compare manual refresh with the [offline study’s](../site/desktop/walkthrough.html) optional check when Reader opens. Ask Jo when he expects another post and how he would stop future checks.
- [ ] Before a live trial, specify the trigger, recipients who learn Jo’s interest, limits on traffic and cost, offline behavior and the scope of consent per follow. Measure requests with checking off, on and off again across restart. A check must never fetch every referenced work.
- [ ] If testing [wake-up notifications](../docs/trust-network-permissions.md#when-the-phone-wakes), separate delivery of a hint, permission to check the feed, retrieval of a work and disclosure on a locked screen. Delay, duplicate and lose the hint. Switch checks off before a late delivery. Wake on a metered path. Verify actual contacts and costs against current permission and budget. Jo can still refresh manually without a notification provider.
- [ ] Verify that restoring a release or correcting an existing work does not announce a new entry. Reuse the [portable follow cases](publications.md#3-make-follows-portable) and [mixed-media checks](content-publishing.md). Reserve “Subscribed” for a working subscription with a tested stop action.

## Verification and handoff

Start with step 1. The existing [browser study](../tests/site/walkthrough.mjs) exercises simulated replies. Use the [local application checks](../tests/application-runtime/README.md#check-the-graphical-desktop) for real services and the [three-desktop lab](../tests/netlab/README.md#send-your-first-post) for independent machines. Follow [AGENTS.md](../AGENTS.md) for rebuilds and launcher isolation. Select the smallest relevant check.

| Evidence needed | Existing check |
| --- | --- |
| Signed chooser, draft isolation and proposal contents | `tn-ipc-test apps editions compat` |
| Host decisions, interruption, concurrent edits and actual GTK controls | `tn-ipc-test apps presentation graphical` |
| Named feed alongside an unrelated home, terminal transfer and advanced publishing | `tn-ipc-test apps publications mixed` |
| Transfer and repeat posting between installations | `tn-net-test desktops-check veth` |

These checks cover the starting behavior. Add cases for the remaining rows as each experiment runs. Record the build, setup, actual decisions, independent observations and unresolved questions in [experiments](../docs/experiments/). For each proposed change, record whether to keep it, revise it or stop. Update the participant guide and affected decisions only when behavior changes. Leave untried ideas unchecked.
