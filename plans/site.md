# Publishing, getting paid and trust at human scale

**Retired · 17 December 2026** · [Site](../site/index.html) · [Publishing vision](../docs/design/trust-network-publishing.md) · [Trust Internet design](../docs/design/trust-network-design.md)

The [community and personal feed plan](site-communities.md) sets the next direction for the site.

## Implementation and review

The [homepage](../site/index.html), [whitepaper](../site/whitepaper.html), [five-page PDF](../site/whitepaper.pdf) and [developer guide](../site/guide.html) implement this plan. The [site guide](../site/README.md) describes the current checks and source packaging. The sections below preserve the original proposal.

Editorial review covered three questions. A publisher can follow the costs from a first hosted copy to a 45¢ payout and see why a cheaper provider may be expensive to switch to. A curator can trace three recommendations to one review and see how a reader can replace one branch. A developer encounters a concrete decision the film society owns before the first command and can see which services handle delivery and payment.

Chromium checks covered phone and desktop widths, keyboard navigation, reduced motion, offline reading with JavaScript disabled, the interactive choices, replay and calculator boundaries. The bundled source built from a fresh extraction. Both seating cases and repeat pickup worked. The three watchlist scenarios and three federation scenarios passed in the offline sandbox.

No outside readers were interviewed. The two reader-feedback items below remain open for a human review. The [review prompts](../site/README.md#check-the-site) distinguish comprehension from browser behavior.

## What the visitor should understand

Someone with useful knowledge and a small circle of readers should be able to publish, find an audience and earn enough to keep going. Today a platform can do a great deal of that work cheaply. The price of leaving becomes apparent when the publisher has to find those readers all over again.

The wager is that people can hire the parts they need, keep the relationships they value and make small payments worth collecting. A person can know whose judgment to trust on a particular subject even when the work comes from a stranger. Show how cooperation can extend beyond that circle while each person still decides whom to rely on and for what.

Give a developer the same introduction as any other reader. By the time we invite someone to build an application, they should have an idea for one and some sense of how much work the shared services could save them.

## 1. Tell the whole story in one page

Start with [index.html](../site/index.html). Keep the valley, typography and illustrated landmarks. Write the first version as ordinary text with a few links. It should make sense on a phone with the map untouched and JavaScript off. Test the story before investing in new interactions.

### Draft opening

> **Can a small audience be enough?**
>
> A grower films the path rain takes across her hillside. A neighbor watches eleven seconds, picks up a shovel and spends the afternoon saving his garden.
>
> He'd gladly send her fifty cents. He'd like to thank the woman who found the video, too. How much work should that take?
>
> Trust Network explores how anyone could publish, earn money from people who value their work and change providers without losing touch with their readers.

Use **Follow the fifty cents** as the primary action. Keep **Read the proposal** alongside it. Replace the prominent “Get started” prompts and the row of infrastructure benefits with the story below. Give returning visitors a quiet direct link to the lab in the footer.

### Reading order

Use **Publish**, **Find readers**, **Get paid**, **How trust travels** and **Evidence** as section links. Keep existing links into the guide and screening comparison working.

| Moment | What happens | What the visitor learns |
| --- | --- | --- |
| Publish | The grower publishes from the same tool she uses to read. She hires a host to keep one complete copy. | She can serve her first viewer before a crowd exists. Someone pays to keep the work available through seven quiet years. |
| Find the first reader | She sends the link to a local gardening group. María tries the method, adds a note about the soil and lists the edition she reviewed. A neighbor follows María because her advice has worked in his garden. | A recommendation draws on experience. Getting that first review remains real work. |
| Get paid | The neighbor directs 50¢ to the grower and 20¢ to María from his monthly budget. A payment provider combines small obligations for settlement. | A useful eleven seconds can earn support. The reader chooses where the money goes. Fees and delay matter. |
| Become a publisher | The neighbor adds a photograph of his own slope and publishes an annotated reference for his gardening club. | His observation is a new work. He can credit the grower and leave her video where it is. |
| Leave | The host raises its price on Friday. On Saturday the grower issues a correction. | Can followers receive it, can María still cite the old edition and can the grower collect her balance? Each depends on a different agreement. |

End with a short explanation of why this might support a one-person enterprise. Count the jobs the grower hired out and the decisions she still had to make. Link to the economics, the recorded trials and finally the developer guide. Move the rough-cut inspection into the guide as an example of commissioning work.

**Review before proceeding.** Show the page to a potential publisher, someone who recommends work to friends and a developer. Ask each to retell the story unaided. Listen for how the first reader found the work, who paid whom, why someone might choose a new host and which jobs the grower avoided. If the main takeaway is “run a server,” revise the opening and order first.

## 2. Let visitors exercise judgment

Use [site.js](../site/site.js) and [style.css](../site/style.css) to add choices to the story. Label this an illustrated proposal. Keep the [site's offline operation](../site/README.md) and use fictional data throughout.

- [x] **Explore the valley.** Keep the buildings fixed. Switch the lines between recommendations, delivery and payment. Name both parties and what passes between them. A nearby host can supply a video without recommending it or deciding who gets paid. Give each view an equivalent text list.
- [x] **Explore a knowledge garden.** Follow a gardening club's directory to María's branch. Reveal that three entries trace back to her single review. Offer an independent observation from another grower. Let the visitor pin one edition, follow María directly or replace her branch. Show how each choice changes what arrives on Saturday. Recommending a work gives María no authority over the reader's budget.
- [x] **Follow the money.** Start with $5. Show $4.30 remaining after the two pledges. Opening the video costs nothing in this example. Buying the field notebook requires separate approval. Follow the grower's 50¢ through a monthly settlement. With an illustrative 5¢ collection cost, she has 45¢ to spend. Show who bears the wait or the risk of advancing funds. Keep the unspent balance under the reader's control.
- [x] **Change one provider.** Show which references, subscriptions, purchase rights and balances have to survive. Compare a planned move with a vanished host. Show a failed outcome when the only remaining copy is incomplete. Keep the exit questions visible where the design still needs testing.

The short path through the page should still work without making any choices. Keep the detailed controls in the relevant sections or the paper.

## 3. Explain how separate circles can cooperate

After the story, introduce the **Trust Protocol** as shared rules for exchanging evidence and requests. A **Trust Network** decides whose credentials and authority it accepts. The **Trust Internet** emerges when independently governed networks choose to cooperate.

Reuse the valley. A library accepts the gardening club's evidence for María's signing key. It still decides whether she can edit its catalog. A reader can disagree with her advice. The club can hire the library's storage service without handing it control of membership. Let a visitor withdraw one permission and see the other relationships continue.

Use this section as a short companion to the publishing paper. Offer a deeper route into the design through the same example. María's identity persists when she changes keys. A signed claim records what she recommends. An authorized circuit carries her request to update the catalog. The library applies its own rules to that request. Explain each term when it first does useful work.

Add a lost-key example to the FAQ. Show who can approve a replacement, what another network must recognize afresh and why recovering a backup alone settles neither question. Check the example against [scoped federation](../docs/applications/federation.md), [recovery](../docs/applications/recovery.md) and the [authority rules](../docs/design/trust-network-design.md#identity-authority-and-continuity).

## 4. Show what has survived a real test

Keep the grower as the proposed experience. Introduce the film society as a separate recorded experiment. Place the evidence beside the claims it supports.

| Question | Evidence to show | Limit to make visible |
| --- | --- | --- |
| What does Jo have to buy again? | Recut the [demo](../site/site.js) around the [interrupted screenings](../docs/experiments/kerux-exit.md). Jo changes credentials, keeps membership, buys missing pieces and earns credits serving another viewer. A lost reply causes no double charge. | Show both 1,050 and 3,000 frames. Both runs funded storage. Simulated links and test credits tell us little about a grower's income. |
| What earns a payment? | The departing household earned 768 credits for delivery. Its separate 12-credit retention installment remained on hold. | Yesterday's delivery cannot establish today's availability. Keep delivery fees separate from voluntary patronage. |
| What survives a move? | The [watchlist trial](../docs/experiments/identity-resources.md) preserved the address and signed history. Jo needed a fresh grant. A separate backup missed a deletion. | Count permission renewals as a cost. The Friday-to-Saturday publisher move remains a proposed test. |

Update [the paper](../site/whitepaper.html) with the first introduction to María, a short account of what the reader's software does locally and the decisions that require approval. Expand the calculator to show how audience size, share of paying readers, pledge, fees and monthly costs affect take-home income. Keep the simple defaults. Verify that 1,000 pledges of 50¢ less 5¢ each cover $50 of expenses and $400 for the grower. Show the break-even point and handle zero supporters and fees that consume the pledge. Label assumptions and regenerate the [PDF](../site/whitepaper.pdf) with fixed examples.

## 5. Invite people to build something they now want

Open [the guide](../site/guide.html) with a film society expecting groups of 19 and 23. Can everyone fit in 42 seats? Follow the [screening room client](../docs/applications/first-application.md) from the first request to the society's own seating decision. Continue to [sharing a recording](../docs/applications/files.md), the watchlist move and recognition by a second network. For each exercise, identify what the application author supplied, what existing services handled and what a provider change would cost.

Give the guide a working way to obtain the source. This checkout has no configured Git remote. Use a verified public repository URL when available or package a source snapshot for the static site. Link the paper's sources and trial data directly. Check links with only `site/` served and keep readable checkout paths for offline use.

## Final checks

- [ ] Repeat the unaided review on the complete site. Ask the reader to describe one person whose work they would support, one judgment they would delegate and one decision they would keep. Ask the developer what they could build for that person.
- [ ] Ask which parts they can run today. Correct any suggestion that the site moves real money, that anyone is guaranteed an audience or that all relationships automatically survive exit.
- [x] Check phone and desktop layouts, keyboard navigation, reduced motion, diagram alternatives, calculator boundaries, demo controls, offline reading, print pagination and source links. Update [the site checks](../site/README.md#check-the-site) with the new paths and expected outcomes.
- [x] Verify the guide against a fresh checkout. Use the [installed offline launcher](../tests/sandbox/README.md) for socket-dependent checks. Keep current instructions and evidence on the site, then retire this plan.
