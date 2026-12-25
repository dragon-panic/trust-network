# Trust Network website

Open [index.html](index.html) locally or serve this directory as a static document root. Ship the HTML, stylesheets, scripts, PDFs, `assets/`, `concepts/`, `desktop/` and `sources/` together. No build, server code, external fonts or analytics are needed. The story, evidence, essays and guide remain readable offline without JavaScript. The first Cargo dependency fetch for the lab needs a connection.

The valley follows a recommendation from a jazz listener into a joint screening. The feed, concert and personal budget illustrate the [network design](../docs/design/trust-network-design.md) and [publishing proposal](../docs/design/trust-network-publishing.md). They use fictional people and prices. The page neither publishes to a network nor handles money. The [reader trials](../docs/experiments/publications.md), [recorded screening](../docs/experiments/kerux-exit.md) and [watchlist move](../docs/experiments/identity-resources.md) show what the Linux lab actually exercised.

## Workshop map

[Who gets to read the note?](concepts/index.html) introduces the [basic concepts](../docs/concepts/README.md) through one illustrated example. [How it works](concepts/index.html#ideas) shows which resources Notes, Publisher and Reader use and how the workshop’s three services answer Jo. The page uses the valley artwork, a local font and a [small model](concepts/workshop.js) in memory. No accounts, messages or real grants are created. With scripts off, check the [two permissions diagram](concepts/choices.svg) and the expandable explanations.

To check the page with scripts on, follow the story through Jo’s enrollment and Mira’s two notes. Sharing opens only Friday’s directions. Forming the class opens the chat. Withdrawal closes only the note. Share it again and move the collection. The link survives but the cooperative needs a new grant. Connecting the growers leaves Sam waiting for the workshop’s approval. Approve one week, then end the visit. Neither changes Jo’s access.

In **Try your own choices**, remove Jo from class while he can read Friday. Check that the chat closes while the note stays open. Return to the story, go back one decision and start over. Check the map at phone width and repeat the exercise with the keyboard.

In [Three computers, one network](concepts/index.html#computers), compare closing Mira’s desktop with shutting down the machine that hosts the services. Check the four choices with the arrow keys. Jo can fetch Lee’s post in the first two cases. The last two prevent a fresh read. The [live desktop lab](../tests/netlab/README.md#try-three-live-desktops) runs the applications and services pictured here.

## Desktop prototype

Open [desktop/index.html](desktop/index.html) with JavaScript enabled. Keep the sibling `assets/` directory in place. No server or installation is needed. The desktop uses the same valley illustrations and audio as the story, with its own [record sleeve](desktop/bridge.svg) and [icons](desktop/art.js). The [desktop proposal](../docs/design/trust-network-desktop.md) explains the decisions behind the [walkthroughs](../plans/desktop.md).

Choose **Personal** or a network in the sidebar. **Networks** lists connections and invitations. The sections below reflect the active place. Open an application in the main view, then use Back or pick another section. The button beside Trust Network collapses the sidebar to icons. On a phone, open it with the menu at the top left.

Choose the name at the top right to change personas for this place. Under **Prototype guide**, jump to an exercise or save your place and return later in this tab. Reload to discard the sample data. No keys, live services or payments are involved.

From **Prototype guide**, try [Mira and Jo’s desktops](desktop/walkthrough.html) in another tab. Compare Journal and Compact, post as Mira, copy the feed link and read the post as Jo. The [study notes](../docs/experiments/application-presentation.md#offline-design-study) cover cancellation, missing replies, file access and the browser check. **Copy feed link** writes a fictional address to the clipboard when permitted. The demo also keeps a copy in the tab.

The fixtures and interactions are in [desktop.js](desktop/desktop.js). Try [two identities](desktop/index.html?try=identities), [a transfer](desktop/index.html?try=services) or [Jo’s access](desktop/index.html?try=sharing) from a fresh tab. Review the same question in the design companion when changing an interaction.

## Local readers

[The catalog](catalog.js) holds the works, ordered references and series. The Friday feed announces ordered playlists. Each announcement has its own ID. A revision can change the picks or the note while the announcement stays put. The two readers in [feed.js](feed.js) share the same state. Morning sorts by release date. Sampler takes the first eligible pick from each subscription. The [developer exercise](guide.html#order) uses the same selection code. The [feed essay](feed.html) walks through both results.

The friend starts with a direct copy and knows the Friday announcement. **Check for updates** compares the latest playlist with her copy and looks for unfamiliar IDs in the feed. Opening the original pin leaves her last check intact. Moving the publisher changes the host while the address stays put. The trio’s current cut can change independently of Jo’s review or a listener’s saved playlist.

All changes live in the page. Save a file before reloading. **Start over** clears the feed session, including the draft and simulated friend’s subscription. It leaves the separate pledge, concert and permission examples alone.

- `playlist.json` carries the example address, revision, title, note and ordered references with credits. The receiver needs the same sample catalog to resolve them. Opening a file copies its contents into a local draft. Only publishing assigns the next local revision. Review your note before sharing it.
- `private-subscriptions.json` carries the chosen lists, including a direct follow of the trio, the simulated week, pin and filters. It is plain text. Keep it private. Opening it changes those settings in the active reader. Neither file contains listening history, payments or the recording itself.
- These are example JSON files for this site. The reader checks their shape and known works before applying a file up to 32 KiB. The two Fridays illustrate the subscription model. The site does not read RSS, verify publisher signatures or fetch live updates.

The valley, budget, ticket sales and recorded comparison are handled by [site.js](site.js). The [instrumental excerpt](assets/bridge.mp3) is an original synthesized piece for the fictional River Trio. Playback starts on request.

## Lab download and sources

Run `python3 site/package.py` from the repository root to refresh the [lab archive](sources/trust-network.tar.gz), [revision](sources/revision.txt) and linked source files. The script takes the Rust workspaces, root guides, documentation, supporting plans, tests and experiments from the same committed Git revision. It includes the workshop map, desktop prototype and their local assets. It excludes the rest of the website, working changes, build output and Git metadata. Review the contents before publishing. The text files are verbatim Markdown for offline reading.

The [operator walkthrough](sources/getting-started.txt) and [contributor guide](sources/contributing.txt) match the files at the archive root. The [desktop publishing guide](sources/desktop-publishing.txt) and [community instructions](sources/communities.txt) cover mixed feeds and private programs. The three publications documents ship as [participant guide](sources/publication-guide.txt), [proof specification](sources/publication-proofs.txt) and [reader trials](sources/publication-trials.txt). Check that every citation matches its mapped archive member and that the Git archive comment matches the revision file. The [discovery example](whitepaper.html#rush) counts public observations separately at each authority. Check the measured cells against [load.json](sources/load.json) and [expiry.json](sources/expiry.json), including the initial and repeat results for two Directories. The papers list the corresponding paths within the archive.

For a release, unpack the archive into an empty directory. Follow [the Linux guide](guide.html#setup) there. Check the root guides and the [standalone client](sources/first-application.txt). Run [Publish a Friday list](guide.html#friday) with a fresh home. The four refresh results should report `["friday"]`, `[]`, `["saturday"]` and `[]` in `new_entries`. Expect 42 people to fit and 43 to exceed capacity. Repeating pickup should leave one posting, 90 credits earned and 30 released. Run the [publication](../features/applications/publications.feature), [placement](../features/network/public_placement.feature) and [mirror](../features/services/public_mirrors.feature) features along with all three [watchlist](../features/network/collection_exit.feature) and five [federation](../features/network/federation.feature) scenarios. Use the [offline launcher](../tests/sandbox/README.md) for socket checks when installed for the checkout.

## Papers and print

[The Trust Internet](trust-internet.html) is the [flagship paper](trust-internet.pdf). [Who pays for the next page?](whitepaper.html) is a [publishing essay](whitepaper.pdf). The HTML and [print styles](whitepaper.css) are the sources for the two PDFs. Print each HTML file in Chromium on A4 at 100% with backgrounds enabled and browser headers and footers off. For a local print, remove link targets in the print session so the PDF retains the source paths without machine-specific links. Check each PDF for five pages, a main section on each page, the correct running title and sources on page five. Page three has the show budget in the paper and fixed pledge examples in the essay.

## Check the site

Open the five main pages and the desktop with just this directory available. Check phone and desktop widths, keyboard focus and Escape on the menu and dialog, reduced motion, links, offline audio, and reading the story and papers without scripts.

1. Switch the map between discovery, support and organizing. Check each caption against the named parties. Follow only Jo’s jazz list. City politics stays out. Inspect the recording’s recommendation path and the sponsor’s offer. Neither adds paid placements.
2. On June 12, switch from Morning to Sampler. The default four items become three. Pin the first Friday, advance a week and unpin. Expect the trio’s second recording. Try hiding seen items and adding an unfamiliar artist.
3. In each reader, open **Why here?** and follow the trio directly. Expect one recording with two introductions. Correct the cut, inspect the original excerpt and check the two clubs’ quotations against Jo’s review and Ana’s separate note. No new Friday entry should appear. Withdraw Jo’s recommendation with and without the direct follow. Only the direct route should survive in the current selection. A pin still opens the first list. Move Friday Jazz and advance a week. Look for the library and *Night Ferry* at the same address.
4. Add two works, write a note and share the list. Follow from the friend’s view. Check, revise the note, reorder the picks and publish the revision. The friend should see the old copy until checking. Expect no new announcement for an edit or a move. Announce Saturday’s pick and check twice. Expect one new entry, then zero. The original pin keeps the first order and note. Compare the playlist, feed and last check.
5. Switch readers mid-session. Save both files separately, start over and reopen them in the other reader. Check order, credits, note, direct follow and filters. Look for private settings only in the subscription file and history and payments in neither. Try broken JSON, a changed credit, an unknown source and more than 32 KiB. Each should leave the current session intact.
6. Set all three pledges, check $0 remains and withdraw Jo’s pledge. Verify that $1 remains after changing readers. At $10 per seat expect a $90 shortfall for 15 guests, break-even at 24 and $60 left at 30. Try neither club and the $5 ticket price. Compare ticket sellers, then withdraw Jo’s ticket authority and check that recognition and booking still stand.
7. Switch delivery routes between 1,050 and 3,000 frames. Pause, seek and replay the illustrated demo. In the [publishing calculator](whitepaper.html#calculator) check 1,000 supporters and $400 after expenses. At 25¢ per pledge it takes 1,800. At 50¢ no amount reaches the grower.
8. At 100 readers and one Directory check 200 direct and two shared observations per authority. Expect zero on an immediate shared repeat. After expiry expect one with a single Directory and two with a pair. Set 100 independent Directories, then reduce the audience to seven. Check the limit, the estimate of 14 on each route and the measured labels when you return to 100. Read the fixed example without scripts and on page two of the printed essay.
9. In the guide, ordering oldest first puts the hillside video first. Restore newest first and check the trio returns. Check all citations and download links.
7. Ask fresh readers to retell the story. Whose interests determine the feed? What did the clubs gain? How might Jo earn a living? What follows a reader to another provider? What could you organize with people you know? Keep human feedback separate from software checks.

## Artwork

The mark and diagrams are SVG. The local [Adwaita Sans font](assets/adwaita.woff2) is a Latin subset distributed under the [SIL Open Font License](assets/adwaita-LICENSE.txt). The WebP illustrations use the built-in image generation tool. The prompts below include the reference sequence for regenerating the artwork. Keep the map’s landmark positions in sync with the SVG paths in `index.html` and place labels in `style.css`.

### `assets/screening.webp`

Use case: illustration-story. Asset: landscape hero illustration for Trust Network.
Create a gorgeous panoramic hand printed illustrated map vignette of a small network of neighbors, a lush mountain river valley seen from a high oblique birds-eye angle, detailed and sophisticated, like a hand carved woodcut, modern folk-art screenprint meets vintage national park field guide. Wide 3:2 landscape. A winding pale teal river curls from the mountains to the foreground, little wooden bridge, layered hills, footpaths, groves of dark evergreen trees. Five distinct well-spaced architectural landmarks among the hills, separated by open meadows, at different depths: a lone off-white cottage with vivid burnt orange pitched roof in the front left, a small cluster of white houses with orange roofs at mid-right, a taller gabled village library with clock tower near the center, a lone little house further up the hill on the left, and a simple small white barn on the near right. In the distance fading mint and sage rugged mountain peaks with a single round golden apricot sun rising behind them. A few tiny flying black birds. Crisp elegant shapes, visible rough ink hatch marks and stippling, warm daylight, intentional negative space, limited ink palette, deep forest pine greens, light sage green, golden grass, warm ivory paper and sharp accents of vermilion orange. Delicious print texture. Make buildings clearly visible with charm and character.
Isolated freestanding vignette on plain white paper: the outer edges of the entire landscape dissolve irregularly into blank WHITE with dry brush marks and scattered shrubs, no straight edges on any side. The sky is white. Fill the canvas with the landscape with just a sliver of white margin on all sides. No floating island or cutaway. No text, labels, lettering, numbers, symbols, icons, dashed lines, map pins or overlays, no watermark or border.

### `assets/valley.webp`

Reference image [Screening](assets/screening.webp).

Use case: illustration-story. Asset type: wide landscape illustration on a website. Use the supplied image for a style reference, create a NEW much more distant, airy, panoramic view of the village, zoomed well out. Elegant sophisticated vintage woodcut screenprint with very fine pen and ink hatching on WHITE paper. A valley of small, widely spaced homes and a river. Much more subtle greens, soft sage, olive and pine green, accents of vermilion red-orange rooftops, a peach-orange round sun above the mountains, tiny black flying birds. Distant mountain layers in greyish pale mint green fading to white. Airy serene pastoral landscape.
Composition: wide 3:2 ratio horizontal. Upper third of canvas is WHITE open sky with sparse fine wispy cloud outlines like an engraving, a few birds and a single warm orange sun sitting just above mountain tops. Middle third: receding mountains and hills and plenty of open green empty pasture, a distinct small white farmhouse with red roof on left hillside among dark green pine trees, an old town with clocktower in the center distance and two small houses among trees on right hillside. Bottom third: a pretty winding river, a wooden bridge, on left bank a modest cottage, and on right bank a larger white cottage with red roof and chimney between groves of trees. Buildings are small. Five distinctly separated groups of buildings. No dominant buildings. Vary the angles of the houses. No tree taller than a distant hill.
Important: full bleed along RIGHT edge. The landscape tapers off into blank white paper towards the left in a graceful diagonal slope, and the bottom edge fades to white paper in irregular ink-grain flecks and a few grasses. No straight cuts at bottom or left. White sky. Avoid yellow tint, avoid loud colors, no text, no frame, no icons or watermarks.

### `assets/home.webp`, `assets/key.webp` and `assets/records.webp`

Reference image [Valley](assets/valley.webp). Export each object separately.

Use case: illustration-story. Create a clean sheet of three beautiful small vintage spot illustrations using the supplied valley print for style. White background, wide LANDSCAPE 3:2 canvas. Put three freestanding isolated miniature objects in ONE HORIZONTAL ROW across the middle of the page, EQUALLY spaced with big white gaps, all objects similar size. Centered at 1/6, 1/2 and 5/6 across. Objects occupy 24% of page width each. Everything fully visible.
1 on left: A small cozy gabled cream cottage with a vivid orange tiled roof and a couple of green pine trees beside it.
2 in middle: A single ornate vintage golden brass skeleton key lying diagonally over a small sprig of green leaves.
3 on right: A small tied stack of ivory envelopes with a terracotta red wax seal and natural twine wrapped around, one sprig of greenery.
Fine dark forest-green pen and ink woodcut hatching, richly textured limited palette of warm creams, sage greens, warm amber and burnt orange. Restrained, bold, legible silhouettes, simplified details suitable for small use. No backgrounds whatsoever, no frames, no separators, no numbers or letters or typography.
