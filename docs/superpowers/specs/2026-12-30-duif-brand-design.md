# Duif: a new icon and brand colours

Status: approved, 2026-12-30. Builds on the paper frame of PR #607 and starts after it merges.

Drawings: `docs/superpowers/mockups/2026-12-30-duif-brand/` (`icon.svg`, `tray.svg`, `sheet.png`).

## Why

The current mark, Kaart, is a flat postcard. The wish is a new logo and brand with the depth and light of Apple's current icons: the feeling, not the colours. PR #607 also makes the window paper, so the ink-blue frame that carried the brand is gone in light mode.

## Goals

- One recognisable character: a pigeon that looks out of its hole, over a sill.
- Readable at 16 px and as a one-colour menu bar glyph.
- The same brand in the window, the docs, the README and the link preview.
- Every platform and package gets the new icon, with no old one left behind.

## Not in scope

- The layout of the window, and the paper and near-black surfaces of PR #607.
- The interface fonts: Hanken Grotesk, Spline Sans Mono and Phosphor stay.
- The name Postvak, the app id and the binary name.
- A layered Icon Composer icon for macOS. The PNG icon set stays.
- Animation of the pigeon, or more illustrations of it.

## Avoid

- The word "pigeonhole" in any brand copy. The drawing may show the hole; the text does not name it.
- A look that suggests Twitter: no plain blue bird on a plain tile.
- A flat version of the icon anywhere except the one-colour glyph.

## Approaches

| Approach | Trade-off |
|---|---|
| **Duif** (chosen) | The only direction with a character. Pigeons are common among mail apps, so the arch has to set it apart. |
| `[v]`, brackets from `rules.toml` | The best system and glyph, but it looks like a developer tool and not like mail. |
| Vakje, letters in a tray | Close to the literal name, but a generic inbox. |
| Postbus P, a P that holds a letter | Says mail fastest, but it is a first-idea logo and close to the retired oxblood look. |

For the small sizes: a first version had the whole bird, and a second drawing for 48 points and below. The owner chose one drawing for every size: the head and neck in a large arch. It loses the body and wing, and gains one look everywhere and a simpler build.

## Design

### Icon

`assets/icon.svg`, one drawing for every size, on the 120-unit tile that `packaging/icons.sh` expects: a dark arch in an indigo tile, the pigeon's head and neck inside it, and a sill in front. The tray outside macOS, the favicon and the window icons already come from this file and follow it.

`tray.svg` is the one-colour menu bar glyph: the head without the arch, because with the arch it reads as a penguin. It keeps the current rule that the glyph is 12 of 18 points high, so its `viewBox` changes to fit the new shape.

**The scalable icon goes.** The new drawing uses blur filters and clip paths, and SVG icon renderers on Linux desktops do not all support those. The PNGs up to 512 px cover the sizes desktops ask for. `icons.sh` stops writing `hicolor/scalable`. `install.sh` must also delete an installed `scalable/apps/<id>.svg`: a desktop can prefer that file, and would keep showing the old logo after an upgrade.

### Wordmark and headings

"Postvak" in Gabarito Bold. It replaces Bricolage Grotesque SemiBold in the logo, the link preview, the window's headings and the docs' headings. One static Gabarito instance joins `assets/fonts/` with its OFL text, and the Bricolage files go.

`logo.svg` keeps its own background, now a paper tile with ink text, so it reads on GitHub in light and dark.

### Colours

Only the ink and the accent change. All values are on top of PR #607's `theme.slint`; a token that is not listed keeps its value.

| Token | Light | Dark |
|---|---|---|
| `text`, `heading`, `on-accent` in `paper` and `frame-day` | `#1f1f4a` | unchanged |
| `strong` in `paper` and `frame-day` | `#0b0c24` | unchanged |
| `accent`, `highlight` in the pane and frame palettes | `#08705d` | `#3fd6b0` |
| `cursor` | `#1f1f4a` | `#3f3f86` |
| `cursor-mark` | `#3fd6b0` | `#3fd6b0` |
| `switch-on` | `#1f1f4a` | `#aeb8e8` |
| `notice` | `#e3f0e8` | `#1a2b28` |

| Token, the same in both modes | Value |
|---|---|
| `brand` | `#08705d` |
| `brand-hover` | `#065a4b` |
| `brand-glow` | `#17a68c66` |
| `brand-soft` | `#aeb8e8` |
| `ink-day` `background`, `panel` | `#1f1f4a` |
| `ink-day` `faint`, `hover` | `#28285a` |
| `ink-day` `border`, `selected` | `#2f2f66` |
| `ink-day` `pressed` | `#45457f` |
| `ink-day` `muted` | `#b3b6d6` |
| `ink-day` `accent`, `highlight` | `#3fd6b0` |

- **Green now means two things.** The accent is a blue-green and `success` stays olive. They are close, so `success` must always come with an icon, a mark or a word, never as colour alone. The builder checks its uses in `body.slint` and `rules.slint`.
- `error` and `warning` do not change. Without the vermilion accent, red now only means trouble.
- The theme's name in comments changes from Inkt to Duif.

### Copy

- The main line stays "Your inbox, organized by rules you write." in the README, the docs and the link preview's text.
- "Your mail knows where to go." is a second line, for the link preview image and the website.

### Docs

- `docs/theme/postvak.css`: the light sidebar turns paper like the window's frame, and ink, links and active page take the values above. Dark keeps its surfaces and takes the dark accent.
- `docs/theme/head.hbs`: the image's alt text, if the new preview no longer matches it.
- `AGENTS.md`: `assets/tray.svg` joins the sources that need a run of `icons.sh`.

### Website

`postvak-app/website` is a static landing page with its own copies of everything: font, favicon, touch icon, link preview, colours and three screenshots.

- **The hero stays dark**, in the new indigo ink. The app's window is paper now, so it stands out on it. The rest of the page is already paper.
- The headline stays "Your inbox, organized by rules you write." The word "you" and its underline turn green, and so do the buttons, links, ticks and the sorting animation.
- Syntax colours in the code samples stay, so TOML keys and strings remain easy to tell apart.
- The screenshots are copies of the app's snapshots, so they show the paper window and the new colours only after the app's PRs merge.

## Delivery

Three stacked PRs in this repo after #607, then one in the website repo:

1. **Icon:** the drawings, `icons.sh`, `install.sh`, `AGENTS.md`.
2. **Window:** colours, heading font, snapshots.
3. **Docs and logo:** `logo.src.svg`, `social-preview.src.svg`, `postvak.css`.
4. **Website:** everything under Website above.

A merge that touches `assets/` or `docs/` deploys the docs at once, and a merge in the website repo deploys the landing page. So the stack lands together and the website follows the same day, or visitors see two brands on one site.

Outside this repo, by the owner: the `postvak-app` avatar, the GitHub social preview and the organisation README.

## Checks

- The existing contrast tests in `theme.rs` pass without lower thresholds. The planned pairs were computed: the lowest AA pair is 4.98:1.
- `install.sh` over an install that has the old scalable icon leaves no `scalable/apps/<id>.svg`.
- Snapshots are regenerated and looked at, in light and dark.
- By eye on a real desktop: the Dock and menu bar on macOS, the task bar, launcher and tray on KDE Plasma, and the launcher on GNOME.
- **Before PR 1 merges:** a search for similar pigeon and bird marks among mail and messaging apps, and for trademarks. A first search on 2026-12-30 found no close copy among about 40 app icons. At least five mail apps are called Pigeon, so the arch must stay clear at every size of the colour icon. The trademark registers are not checked yet; the owner does that by hand. A conflict stops the work.

## Risks

- This is the fourth identity in three months. Users who just learned the postcard must learn a new icon.
- The glyph reads as a bird, but not clearly as a pigeon. The builder may refine its beak and neck, within the same silhouette.
- The glass look can date. The effects live only in `icon.svg`, so a later refresh does not touch the rest.

## Left to the builder

- Small corrections to the curves, if the concept, the parts and the colours stay.
- The composition of the link preview image, on paper.
- Avatar tints and account dots, if the new accent makes one hard to tell apart.
