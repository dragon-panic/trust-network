# Personal desktop prototype

[Design companion](../docs/design/trust-network-desktop.md) · [Open the prototype](../site/desktop/index.html) · [Application host research](../docs/research/README.md)

## Question

Can someone get ready for Friday’s screening, move between personal and club work and explain what they just authorized? Let them use it before explaining the architecture. Can they tell which place and persona the next action belongs to, even with the sidebar collapsed?

## Browser prototype

Open [site/desktop/index.html](../site/desktop/index.html) in a browser with JavaScript enabled. This plan covers the offline interaction design and its review. The browser simulates the participants, grants and providers.

1. Reuse the valley, type and music from the site in a local HTML app. Start at Personal with a few familiar items.
2. Put Personal first, followed by Networks and shortcuts to Jazz Club and Workshop. Group the selected place's sections below them. Support an icon sidebar, a phone drawer, Back, search and keyboard navigation.
3. Open one section or application at a time. Keep the place and persona visible. Keep each persona's activity, drafts, searches and follows separate.
4. Let the player and a simulated background transfer continue while the participant visits other places. Show playback controls and a way to inspect the transfer.
5. Connect a guide, a bookmark and a reset. Keep all sample changes in the page for repeatable trials.

## Walkthroughs and acceptance

| Design question | Try it | Watch for |
| --- | --- | --- |
| [Where am I?](../docs/design/trust-network-desktop.md#one-screen-two-choices) | Compare Resources, Applications and Services in Personal, Jazz Club and Workshop. Collapse the sidebar and repeat. On a phone open the menu, dismiss it, then select a place. | One active page. The place and persona remain visible. Workshop offers equipment, the club offers its program and personal storage controls stay in Personal. |
| [What keeps playing?](../docs/design/trust-network-desktop.md#what-keeps-running) | Play Under the Bridge. Visit Jazz Club, tap the track, then go back to Personal and stop it with the small player's close button. | The track keeps playing under its original identity until paused, finished or stopped. |
| [Who signs?](../docs/design/trust-network-desktop.md#who-is-acting-here) | In Jazz Club choose Nightingale using the name at the top. Review a submission, visit Workshop and return to Jazz Club. | Dragon can recommend a loan at Workshop. Nightingale remains the artist at the club. Switching personas starts at Home. |
| [What did I join?](../docs/design/trust-network-desktop.md#places-i-keep-and-places-i-visit) | Open Networks and inspect the library invitation. Cancel, then accept. Visit Jo and follow his list. | Attachment grants no membership. Following does not grant Jo access to anything. |
| [Who gets my work?](../docs/design/trust-network-desktop.md#the-browser-manages-resources) | Edit the Friday note, visit Jazz Club, return to the draft in Personal and save. Cancel a publication, then publish its link. Open the item via another view. | A changed draft, saved revision and public announcement are different decisions. |
| [What can Jo keep?](../docs/design/trust-network-desktop.md#one-photograph-three-different-decisions) | Preview sharing the bridge picture. Cancel. Send a link, try Jo's read, grant access, save a copy as Jo, then withdraw. | Only one selected resource opens. A subsequent checked read fails. A delivered copy survives. |
| [Who does the work?](../docs/design/trust-network-desktop.md#what-keeps-running) | Give Jo a read grant. In Services compare hosts, start a library move and visit Workshop. Return to Personal → Activity. | The job continues. Costs are visible, addresses and revisions stay put and the new provider requires a new grant. |
| [What travels?](../docs/design/trust-network-desktop.md#can-i-take-my-desk-with-me) | In Personal → Access use Prototype guide → Save place. Change access, visit Workshop and use the guide to return. | Access opens with current grants. Drafts and progress on a running job survive. |

## Review loop

Use **Prototype guide** in the desktop for hints. Reload for fresh fixtures. For each round record the screen size, starting workspace, what the person expected before the click, what happened and where they hesitated. Ask them to find the same item by a second route. Keep observed behavior separate from our guesses.

Change the matching section of the companion and one interaction together. Repeat the failing path and the cancellation path. Check a narrow viewport, keyboard navigation, focus after closing a dialog and a clean restart. Keep real identities, package execution, persistent storage, provider protocols and signing outside this experiment. Before connecting a Rust host, test the per-instance authority and lifecycle assumptions against [agent selection](../docs/decisions/0014-personas.md) and [local application authority](../docs/decisions/0030-local-application-authority.md).
