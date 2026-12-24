# A more human Internet

**Retired · 17 December 2026** · [Current site](../site/index.html) · [Earlier site plan](site.md) · [Network design](../docs/design/trust-network-design.md) · [Publishing vision](../docs/design/trust-network-publishing.md)

## Implementation and review

The [homepage](../site/index.html) follows one recommendation from a [personal feed](../site/feed.html) to a joint screening. [The Trust Internet](../site/trust-internet.html) is the flagship paper. The [guide](../site/guide.html#order) starts with the ordering rule a reader can change. The proposal below records the scope of the work.

**Editorial review.** A listener can follow Jo for jazz, see why the trio appeared and take the list to a second reader. Jo can earn money for his notes through voluntary pledges. A sponsor’s bid leaves the order alone. At $10 a seat, either club alone falls $90 short. Together they can pay the musicians and the room bill and share $60. They can replace the seller if they can still honor tickets and settle outstanding balances.

**Verification.** The [site checks](../site/README.md#check-the-site) covered offline interactions, keyboard use, narrow screens, reduced motion, reading without scripts, sample file transfers, costs, local links and both five-page PDFs. All six network scenarios passed from the packaged source. The final question below remains open for fresh readers. No interviews were conducted.

## The question the site should answer

**How can we build a network of trusted communities where people earn a living, help each other and have a say in what gets built?**

A large platform can introduce an artist to an audience, deliver the work and collect money for it. When the same company also controls discovery, a change in what earns a prominent spot can cost the artist years of relationships. A listener may have spent those same years teaching the service what she likes.

Show what people could do together if they could keep those relationships and hire different firms for each job. Start with a decision almost anyone can make over breakfast. Whose judgment do I want in my morning feed? Follow that choice all the way to two communities putting on a show neither could afford alone.

The feed is the first example. The broader promise is that individuals, businesses and associations can cooperate on their own terms at a scale that works for them. Test the site against both ideas.

## 1. Rewrite the invitation

- [x] Rework [the homepage](../site/index.html), including its title, summary and navigation. Keep the valley, illustrations, type and quiet visual style. Put people and the things they make in the foreground.

### Draft opening

> **A more human Internet.**
>
> Build communities. Earn a living. Support each other.
>
> Imagine opening a feed chosen by people whose taste you trust. You discover a musician through a friend, pay for her next recording and help bring her to your town.
>
> Trust Network explores how people could do all three while keeping control of whom they follow, what they share and where their money goes.

Lead with **Build your feed** and **Explore the vision**. Give the feed section the heading *What if you owned your feed?* Use **Your feed**, **Work together**, **How it works**, **Essays** and **Evidence** for navigation. Keep the lab accessible in the footer. Offer it in the main story once the reader has seen something worth building.

- [x] Write a complete short version before adding controls. A visitor who only scrolls should see the recommendation, the money, the joint undertaking and what survives a change of supplier. The page should still make sense if the feed demonstration is removed.

## 2. Let a visitor build a morning feed

Use a small, fictional catalog bundled with the site. Show a working feed immediately, with a few named sources and a visible reason for each item. Put the choices beside the results. Changing a choice must change the feed itself. Keep one set of choices throughout the demonstration and offer **Start over**.

| Visitor action | Visible result |
| --- | --- |
| Follow Jo for jazz | His Friday playlist brings a local trio into the feed. His political commentary stays out. Add María’s garden notes and the film society’s screenings independently. |
| Ask “Why am I seeing this?” | Trace the recording from the trio through Jo to the listener. Two clubs copied Jo’s review. Show the track once, preserve both paths and distinguish an independent review. |
| Choose how to sort | Switch between newest first and one pick per source. Mark a piece as heard, hide repeats or reserve a place for an unfamiliar artist. Show which rule moved each item. |
| Inspect a sponsor’s offer | A record label offers to pay for the top spot. Show who would earn the fee and whose pick would move down. The offer has no effect on the listener’s chosen order. She can follow the label’s releases herself. |
| Pin Friday’s list or follow the series | Advance to next Friday. A follower gets Jo’s new playlist. The pinned edition keeps its original sequence. An unavailable recording remains listed with an explanation. |
| Publish a playlist | Pick two works, reorder them, add a note and preview what a friend receives. Switch to the friend’s view and follow the new list. Keep listening history, private subscriptions and spending choices out of the shared file. |
| Change readers | Open the same subscriptions in a second local reader with a different layout and ordering rule. Keep the chosen sources, pins and authored lists. Show which preferences carried over and let the visitor switch back. |

Explain the mechanics through **Look inside this playlist**. A playlist is an ordinary shared file containing ordered references and optional notes. Jo keeps a second file, *Friday Jazz*, listing the playlists as he publishes them. Following that list works much like subscribing to RSS. A small app on the listener’s device checks for additions, combines the lists and decides what to display according to the listener’s rules. Point out where a separate purchase or permission is needed to play a work.

- [x] Make portability tangible. Let visitors save the public playlist as a file and open it in the other sample reader. Keep private subscriptions in a separate personal file. Show what each contains before export. A visitor should be able to start over, reopen the playlist and see the same credits and sequence without revealing whom they follow.

- [x] Implement the interactions in [the site script](../site/site.js) and [styles](../site/style.css). Keep the sample files readable and separate from the display code. Let both readers consume the same example files. Label the local simulation clearly. It needs no account, analytics, live publishing, advertising service or wallet. Treat the sample format as a teaching aid. Avoid promising RSS compatibility or general portability between existing applications.

## 3. Follow the recommendation into the community

- [x] Reuse the valley to show a jazz club and a film society organizing a live score for a silent film. Jo’s playlist introduces the trio. The society has a room and a projector. The club knows the musicians and can reach listeners. Each decides whether to commit. Let the visitor see the result when one declines.

Give the visitor two different economic decisions.

1. **Who would you like to support?** Adapt the $5 monthly budget. Allocate small amounts to the trio, Jo for his listening notes and the developer of the reader. Show fees, net receipts and the unspent balance. Listening alone commits nothing. Changing the order of the feed never changes a pledge.
2. **Can we afford the show?** Suppose each group can bring 15 different people at $10 a ticket. The trio quotes $180 and the room costs $60. Either group alone falls $90 short. Together they have $60 left after those two bills. Let visitors vary attendance or price, find the 24-ticket break-even point and see who bears a shortfall. Show how the groups agree to divide any surplus. Keep these illustrative ticket sales separate from personal patronage.

Then let the club replace its ticket seller. The society still controls admission, the musicians still own their recording and Jo can still reach his subscribers. Ask what happens to tickets already sold, outstanding balances and an existing booking. Show which agreements the replacement must honor. A supplier earns the business by doing a useful job. The cost of leaving determines how much bargaining power the groups really have.

- [x] Close with two short applications beyond entertainment. A teacher can sell a course built around public reading lists. Neighboring growers can pool orders for equipment while keeping separate membership rules. Link the grower’s film to the publishing essay. Give the reader room to imagine a project with people they know.

## 4. Explain the architecture and reorganize the writing

- [x] After the examples, name the [three ideas](../docs/design/trust-network-design.md#introduction). The Trust Protocol supplies common rules for exchanging evidence and requests. Each Trust Network decides whose authority to recognize. The Trust Internet grows through voluntary cooperation between networks. Show the society recognizing Jo’s credential while refusing him permission to issue tickets. Let the listener drop his jazz list independently.
- [x] Make **The Trust Internet** the flagship paper, with the subtitle *An economic and institutional architecture for voluntary cooperation*. Publish it as `site/trust-internet.html` and a printable PDF. Cover why services become bundled, the economics of buying them separately, trust within and across communities, who handles mistakes, recovery and disputes, and the cost of exit. End with the [design’s practical tests](../docs/design/trust-network-design.md#architectural-fitness-criteria).
- [x] Give **Essays** a small index on the homepage. Keep [Who pays for the next page?](../site/whitepaper.html), its calculator, PDF and existing addresses as a publishing essay. Change its label, metadata and links accordingly. Add *What if you owned your feed?* with a worked example of a shared playlist and two local readers. Link each essay to the relevant demonstration. Regenerate changed PDFs.
- [x] Keep the Kerux comparison, watchlist move and recovery examples under **Evidence**. Pair each proposal with the closest working example and its limit. [Files and Viewer](../docs/applications/files.md#give-jo-a-link) demonstrate ordered shares, exact and following links. [Kerux](../docs/experiments/kerux-exit.md#what-happened) measures interrupted delivery with test credits. [The watchlist move](../docs/experiments/identity-resources.md) required a new grant. The morning feed and concert economics are proposed uses.
- [x] Introduce [the developer guide](../site/guide.html) through the joint screening. Offer a first exercise that changes the local ordering rule on the sample playlists. Then link to the existing seating, sharing and federation exercises. Show which work the developer supplies and which services the group can hire.

## 5. Check that the message and the mechanics agree

- [x] Test the same session from both sides. Follow jazz only, publish a list, open it as a friend, advance a week, change readers and withdraw a pledge. Verify the source choices, history, order, permissions and money independently. Check that the sponsor’s bid never buys a place in the feed. Test a playlist round trip and a malformed file that leaves the existing feed intact. Run the concert at 15, 24 and 30 tickets.
- [x] Check keyboard use, narrow screens, reduced motion, offline operation, reset, readable examples without JavaScript, source links and printed papers. Preserve existing links to the calculator, screening comparison and guide scenarios. Update [the site checks](../site/README.md#check-the-site) and any packaged citations.
- [ ] Ask fresh readers to explain what the two groups gained, whose interests determine the feed, how Jo earns anything and what they can take to another provider. Ask what they would organize with people they already know. If they describe only a music app or a tipping service, revise the opening and the joint undertaking. Record actual reader feedback separately from editorial review and browser tests.
