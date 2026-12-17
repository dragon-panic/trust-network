# Trust Network website

Open [index.html](index.html) locally or serve this directory as a static document root. Ship the HTML, stylesheets, scripts, PDFs, `assets/` and `sources/` together. No build, server code, external fonts or analytics are needed. The story, evidence, essays and guide remain readable offline without JavaScript. The first Cargo dependency fetch for the lab needs a connection.

The valley follows a recommendation from a jazz listener into a joint screening. The feed, concert and personal budget illustrate the [network design](../docs/trust-internet-design.md) and [publishing proposal](../docs/trust-internet-publishing.md). They use fictional people and prices. The page neither publishes to a network nor handles money. The [recorded screening](../docs/experiments/kerux-exit.md) and [watchlist move](../docs/experiments/identity-resources.md) show what the Linux lab actually exercised.

## Local readers

[The catalog](catalog.js) holds the works, ordered references and series. The two readers in [feed.js](feed.js) share the same state. Morning sorts by release date. Sampler takes the first eligible pick from each subscription. The [developer exercise](guide.html#order) uses the same selection code. The [feed essay](feed.html) walks through both results.

All changes live in the page. Save a file before reloading. **Start over** clears the feed session, including the draft and simulated friend’s subscription. It leaves the separate pledge, concert and permission examples alone.

- `playlist.json` carries the title, note and ordered references with credits. The receiver needs the same sample catalog to resolve them. Opening one replaces the draft. Review your note before sharing it.
- `private-subscriptions.json` carries the chosen lists, simulated week, pin and filters. Keep it private. Opening it changes those settings in the active reader. Neither file contains listening history, payments or the recording itself.
- These are example JSON files for this site. The reader checks their shape and known works before applying a file up to 32 KiB. The two Fridays illustrate the subscription model. The site does not read RSS, verify publisher signatures or fetch live updates.

The valley, budget, ticket sales and recorded comparison are handled by [site.js](site.js). The [instrumental excerpt](assets/bridge.mp3) is an original synthesized piece for the fictional River Trio. Playback starts on request.

## Lab download and sources

Run `python3 site/package.py` from the repository root to refresh the [lab archive](sources/trust-network.tar.gz), [revision](sources/revision.txt) and linked source files. The script takes the Rust workspaces, documentation, tests and experiments from the same committed Git revision. It excludes the website, working changes, build output and Git metadata. Review the contents before publishing. The text files are verbatim Markdown for offline reading. The papers list the corresponding paths within the archive.

For a release, unpack the archive into an empty directory. Follow [the Linux guide](guide.html#setup) there. Expect 42 people to fit and 43 to exceed capacity. Repeating pickup should leave one posting, 90 credits earned and 30 released. Check all three [watchlist](../features/network/collection_exit.feature) and three [federation](../features/network/federation.feature) scenarios. Use the [offline launcher](../tests/sandbox/README.md) for socket checks when installed for the checkout.

## Papers and print

[The Trust Internet](trust-internet.html) is the [flagship paper](trust-internet.pdf). [Who pays for the next page?](whitepaper.html) is a [publishing essay](whitepaper.pdf). The HTML and [print styles](whitepaper.css) are the sources for the two PDFs. Print each HTML file in Chromium on A4 at 100% with backgrounds enabled and browser headers and footers off. For a local print, remove link targets in the print session so the PDF retains the source paths without machine-specific links. Check each PDF for five pages, a main section on each page, the correct running title and sources on page five. Page three has the show budget in the paper and fixed pledge examples in the essay.

## Check the site

Open the five pages with just this directory available. Check phone and desktop widths, keyboard focus and Escape on the menu and dialog, reduced motion, links, offline audio, and reading the story and papers without scripts.

1. Switch the map between discovery, support and organizing. Check each caption against the named parties. Follow only Jo’s jazz list. City politics stays out. Inspect the recording’s recommendation path and the sponsor’s offer. Neither adds paid placements.
2. On June 12, switch from Morning to Sampler. The default four items become three. Pin the first Friday, advance a week and unpin. Expect the trio’s second recording. Try hiding seen items and adding an unfamiliar artist.
3. Add two works, reorder them and write a note. Publish to the friend’s view, follow the list and publish a second edition. Inspect both files, save them, start over and reopen them in the other reader. Check the order, credits, note and filters. Try broken JSON and a changed credit. Both should leave the current feed and draft intact.
4. Set all three pledges, check $0 remains and withdraw Jo’s pledge. Verify that $1 remains after changing readers. At $10 per seat expect a $90 shortfall for 15 guests, break-even at 24 and $60 left at 30. Try neither club and the $5 ticket price. Compare ticket sellers, then withdraw Jo’s ticket authority and check that recognition and booking still stand.
5. Switch delivery routes between 1,050 and 3,000 frames. Pause, seek and replay the illustrated demo. In the [publishing calculator](whitepaper.html#calculator) check 1,000 supporters and $400 after expenses. At 25¢ per pledge it takes 1,800. At 50¢ no amount reaches the grower.
6. In the guide, ordering oldest first puts the hillside video first. Restore newest first and check the trio returns. Check all citations and download links.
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
