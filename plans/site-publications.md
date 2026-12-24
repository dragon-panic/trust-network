# From listener to publisher

**Retired · 17 December 2026** · [Current site](../site/index.html) · [Community story](site-communities.md) · [Publishing vision](../docs/design/trust-network-publishing.md) · [Network design](../docs/design/trust-network-design.md)

## Implementation and review

The [playlist editor](../site/index.html#publish) lets a friend check a series after a revision, a move and a Saturday announcement. [Both readers](../site/index.html#readers) keep the original review separate from the corrected recording. The [cost example](../site/whitepaper.html#rush) separates the public questions a Directory can answer from the cost of delivering the recording.

The [site checks](../site/README.md#check-the-site) covered local Chromium sessions at phone and desktop widths, reduced motion, keyboard navigation, file transfers, invalid files and reading without scripts. Each PDF has five A4 pages. All 12 citations match the archive at `5a280e3`. A fresh offline build from that download ran the [journal exercise](../site/guide.html#friday), seating checks and repeat pickup. The journal returned Friday, no alert, Saturday and no alert. All five feature files below passed through the installed offline launcher. The questions at the end are for a future reader review. No interviews were conducted.

## Original scope

Jo introduces you to the River Trio. You put their recording beside the film society’s request for musicians and write a sentence about the chase scene. A friend follows your list. On Friday you change hosts. On Saturday she opens her usual reader and finds your next pick.

**First working result** — let a visitor play through those two days in the existing playlist editor. The friend should receive exactly one new announcement, even if you fix a typo and move the list along the way.

Keep the valley, typography, local music, personal budget and joint screening. Use the five existing pages. Keep the browser demonstration offline and clearly fictional. Give visitors a short route from each claim to the Linux lab that exercises it.

## 1. Give the new publisher a reader

- [x] At the end of [the playlist editor](../site/index.html#publish), use **Your first publication** to connect the friend’s view to the next Friday. Replace generic instructions where possible. Give someone scrolling without scripts the same short story.
- [x] In [the catalog](../site/catalog.js) and [reader code](../site/feed.js), distinguish an ordered playlist from a feed announcing playlists. Give each publication a stable address, each edition a revision and each announcement an ID within its feed. Keep the friend’s last checked edition and seen announcement IDs in the friend’s view. Keep listening history separate. Follow [the publication rules](../docs/decisions/0046-publications.md).
- [x] Replace the automatic inbox message with **Check for updates**. Let the author revise the list and separately announce a pick. Show what changed in ordinary words. Let the visitor inspect the small example files for the underlying IDs.

| Visitor action | What the friend sees on checking |
| --- | --- |
| Share the first list directly and follow the series | The original order, credits and note. A repeat check is quiet. |
| Fix the note or reorder two tracks | The revised playlist at the same address. No new announcement. |
| Move the publication to another host | The host changes. The follow, exact pin and previous alerts survive. |
| Announce Saturday’s pick, then check twice | One new entry on the first check. Zero on the second. A pin still opens the original list. |

Keep the example files readable in both sample readers. Give each new control a clear effect and keep the less common choices behind the existing details or friend’s view. Avoid adding another full section to the homepage.

## 2. Let Jo change his mind

- [x] Extend **Why here?** for *Under the Bridge*. Let the listener follow the trio directly as well as through Jo. Show one recording with both introductions. Credit the clubs’ quotations to Jo and keep Ana’s independent review distinct.
- [x] Let the trio issue a corrected cut. When the listener opens the current recording, show which cut Jo reviewed. Keep the original pin inspectable. Label the sample audio honestly if only one excerpt is available. A new cut alone creates no new Friday entry.
- [x] Let Jo remove his recommendation. The direct follower still sees the trio. Someone following only Jo loses that introduction from the current selection. Neither action changes an existing pledge, a saved list or a membership. Let Jo change hosts and publish next Friday to the same followers. Reuse the move behavior from the friend’s view.
- [x] Add **Does Jo know I follow him?** to the [FAQ](../site/index.html#faq). Explain that an offline follow creates no subscriber registration with Jo. A later direct request can reveal interest to his provider. A shared Directory can see who asked for which item. Show why the private subscription file stays private and point out that the demo’s downloaded JSON is readable plaintext.

**Check** — run both paths in Morning and Sampler. Switching readers must preserve the session. Export a playlist and private settings separately, reset, then reopen each in the other reader. Check the advertised contents of each file, including the direct follow. Keep history, private choices and payments out of the public file. Invalid imports must leave the session intact.

## 3. Show who does the work when a hundred readers arrive

- [x] Lead [What works today?](../site/index.html#examples) with the signed journal, the provider move and a compact comparison from the [reader trials](../docs/experiments/publications.md). Keep the interrupted screening and watchlist evidence. Link to a small interactive example under **A rush, then seven quiet years** in [the publishing essay](../site/whitepaper.html#publication).
- [x] Let visitors vary readers and independent Directories. Start at 100 readers sharing one Directory. Compare a first visit, an immediate repeat and a repeat after the reader’s freshness limit expires. Explain how readers can check a shared signed answer and why a Directory cannot renew it by itself.

| Measured with 100 reader processes | Public observations at each authority |
| --- | ---: |
| First visit, everyone asks directly | 200 |
| First visit, 100 independent empty Directories | 200 |
| First visit, one shared empty Directory | 2 |
| Immediate repeat through the shared Directory | 0 |
| After expiry, one shared Directory / two independent Directories | 1 / 2 |

The first visit checks two items, home and the recording. Repeat polls check home alone. Count the network’s identity service and the publisher’s storage service separately. For a simple estimate with every Directory in use, multiply the number of items needing refresh by the number of independent Directories. Direct polling uses the number of readers instead. Limit Directories to the number of readers. Label calculated cases as estimates and match measured cases to [load.json](../experiments/publications/load.json) and [expiry.json](../experiments/publications/expiry.json).

- [x] Show what still costs money or work. The test used separate processes on one Linux machine, established circuits and a 1,000-byte synthetic recording. Even the shared route transferred about 2.24 MB at the Archive and 657 kB at the network authority during delivery. Explain [the limits on reuse](../docs/decisions/0048-public-query-admission.md). Keep a readable measured example in print and with scripts disabled.

## 4. Connect the essays to a runnable publication

- [x] Update [Your first publication](../site/feed.html#share) and [What survives a change?](../site/trust-internet.html#tests). Distinguish the fictional browser readers and concert finances from the signed releases, private follows, independent SDK reader and host changes exercised in the lab. Link the grower’s rush of readers to the measurements. Preserve the question of who pays for seven quiet years.
- [x] In [the developer guide](../site/guide.html#order), keep the browser sorting exercise first. After Linux setup, put **Publish a Friday list** before the seating calculator. Include disposable personal network setup, node and agent terminals, and commands adapted from [the participant guide](../docs/applications/publications.md). Explain where to get each approval digest, exact link and private item key.
- [x] Have the author preview and sign a journal, approve disclosure of the test placement and release the exact edition. Have a second enrolled persona derive home from the author’s identity, save a private follow and refresh it. Release a wording edit and then a new announcement. Show the expected alert counts and repeat the last check. Keep browser sample files and real [signed records](../docs/protocols/publications.md) clearly distinguished.

## 5. Ship the evidence with the site

- [x] Update [package.py](../site/package.py) to export citations by explicit destination. The participant guide, proof specification and experiment report all have the basename `publications.md`. Use distinct names such as `publication-guide.txt`, `publication-proofs.txt` and `publication-trials.txt`. Include the two raw result files and link them beside the figures.
- [x] Run `python3 site/package.py` against a committed revision containing the advertised lab. Check the revision file against the archive, compare citations with their archived originals, and build and follow the guide from a fresh extraction. Regenerate both five-page PDFs using [the print instructions](../site/README.md#papers-and-print). Check page breaks, sources and the absence of machine-local links.
- [x] Extend [the browser checks](../site/README.md#check-the-site). Test phone and desktop widths, keyboard and focus, reduced motion, reset, file round trips, invalid files, offline use and the story without scripts. Preserve the existing sorting, sponsor, pledge, concert, ticket and screening checks. Verify links with only `site/` available.
- [x] Run the publication, move and federation examples through the [installed offline launcher](../tests/sandbox/README.md) from the checkout. Match the source and feature files to the download.

```sh
"$HOME/.local/bin/tn-ipc-test" spec features/applications/publications.feature features/network/public_placement.feature features/services/public_mirrors.feature features/network/collection_exit.feature features/network/federation.feature
```

**Done when** a visitor can publish a list, follow the artist independently, see whose review covers which cut, and receive the next announcement after a move. The site explains who can observe a follow and who still pays for delivery. The download lets a developer reproduce the signed journal exercise from the guide alone.

For a fresh-reader review, ask what the friend had to do when the publisher moved, what Jo learned when someone followed him and why the hundredth listener still costs something. Record actual responses separately from browser checks.
