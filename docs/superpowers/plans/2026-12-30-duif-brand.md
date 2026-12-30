# Duif Brand Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the postcard icon and vermilion accent with the pigeon icon, its ink and green, and Gabarito headings.

**Architecture:** One source SVG, `icon.svg`, feeds `packaging/icons.sh`, which writes every size. The window's colours change only in `theme.slint` and its Rust mirror in `html/dark.rs`. The docs follow in `postvak.css`.

**Tech Stack:** SVG, resvg/usvg 0.50, bash, Slint, Rust, mdBook, fontTools (once, not a project dependency).

**Spec:** `docs/superpowers/specs/2026-12-30-duif-brand-design.md`

## Global Constraints

- Start only after PR #607 is merged: `gh pr view 607 --json state` says `MERGED`. All line references below are to that branch.
- Drawings come from `docs/superpowers/mockups/2026-12-30-duif-brand/`. Keep `viewBox="0 0 120 120"` on the icon.
- The word "pigeonhole" appears in no brand copy.
- Paper and near-black surfaces, `error`, `warning` and `success` do not change. No contrast threshold in `theme.rs` goes down.
- Definition of done in `AGENTS.md` applies to every task. Its checks do not depend on each other; run them in parallel where the build lock allows it.
- Three stacked PRs with `gh stack`: Task 2, Tasks 3 and 4, Task 5. One separate PR in `postvak-app/website`: Task 6.
- The stack lands together and the website the same day, because each merge deploys. Every merge needs the owner's go. Commit steps run only once the owner has approved this plan. Pushing and opening the PRs need their own approval.

## Review Focus

1. **Upgrade on Linux from a tarball:** the old scalable postcard icon must not survive (test in Task 2).
2. **Published crate:** `postvak-ui` must contain the new font, which is a symlink (check in Task 3).
3. **Dark HTML mail:** its links must take the new dark accent, not the old peach (test in Task 4).
4. **A half-changed website:** no page of the site may keep the old font, icon or accent (check in Task 6).
5. **GitHub in dark mode:** the README logo must stay readable (check in Task 5).

---

### Task 1: Similar logos and trademarks

No code. This gate comes first, because a conflict stops the work.

- [x] **Step 1 (done 2026-12-30, except the registers, which refuse automated searches; the owner searches those by hand):** Search the web, the Mac App Store and Flathub for mail and messaging apps with a pigeon or bird mark. Include Pidgin. Search EUIPO TMview and the Benelux register for figurative pigeon marks in classes 9, 38 and 42.
- [x] **Step 2 (done; a go on condition that the registers are clean):** Give the owner a list: name, link, picture, how close it is. Ask for a go or no-go. This is a designer's search, not legal advice; say so.

- [ ] **Step 3:** The owner confirms that the Benelux register and TMview show no conflict in classes 9, 38 and 42, for the image and for the name.

Expected: that confirmation before Task 2.

---

### Task 2: Icon, glyph and packaging (PR 1)

The tray outside macOS, the favicon and the window icons already use `icon.svg` or `icon.png`, so they need no change.

**Files:**
- Modify: `assets/icon.svg`, `assets/tray.svg`, `packaging/icons.sh`, `packaging/linux/install.sh`, `AGENTS.md` (Build speed)
- Delete: `assets/hicolor/scalable/`
- Regenerated: `assets/icon.png`, `assets/tray.png`, `assets/hicolor/*`, `assets/macos.iconset/*`
- Test: `tests/packaging.rs`

**Interfaces:**
- Produces: `assets/icon.svg`, which Tasks 5 and 6 use in the logo, the link preview and the website.

- [ ] **Step 1: Write the failing packaging tests** in `tests/packaging.rs`:
  - `no_scalable_icon_is_shipped`: assert that `assets/hicolor/scalable` does not exist, and that `packaging/icons.sh` does not contain `scalable`.
  - `installing_removes_an_old_scalable_icon`, with `#[cfg(target_os = "linux")]` because BSD `install` has no `-D`: create `<tempdir>/icons/hicolor/scalable/apps/io.github.postvak_app.postvak.svg`, run `packaging/linux/install.sh --prefix <tempdir>`, then assert that it succeeds, that the SVG is gone, and that `icons/hicolor/48x48/apps/io.github.postvak_app.postvak.png` exists.
- [ ] **Step 2: Run** `cargo test --test packaging`. Expected: `no_scalable_icon_is_shipped` fails.
- [ ] **Step 3: Put the drawings in place.** Copy the mockup folder's `icon.svg` and `tray.svg` to `assets/`. In `assets/tray.svg` set `viewBox="9.5 -3.8 105 129.4"`; the glyph is then 12 of 18 points high.
- [ ] **Step 4: Change `packaging/icons.sh`:** remove the two lines that write the scalable copy, and its line in the header comment.
- [ ] **Step 5: Change `install.sh`.** In the install branch, before the loop: `rm -f "$prefix/icons/hicolor/scalable/apps/$app_id.svg"`. One comment line says why: a desktop can prefer an old scalable icon to the new PNGs. Leave the uninstall line as it is. Add `assets/tray.svg` to the icon sources in `AGENTS.md`.
- [ ] **Step 6: Generate and look.** Run `packaging/icons.sh`. Look at `hicolor/16x16`, `48x48`, `256x256`, `icon_16x16@2x.png`, `icon_128x128.png` and `tray.png`. Expected: the same drawing at every size, with a clear arch at 16 px, and no scalable folder.
- [ ] **Step 7: Run the tests:** `cargo test --test packaging` and `cargo test -p postvak-gui icon`. Expected: PASS. On macOS, also run the Linux-only test in a Linux container or let CI run it, and say which.
- [ ] **Step 8: Commit** `feat(brand): the Duif icon`

---

### Task 3: Gabarito headings in the window (PR 2)

**Files:**
- Create: `assets/fonts/Gabarito-Bold.ttf`, `assets/fonts/OFL-Gabarito.txt`, and a symlink to each in `crates/postvak-ui/assets/fonts/`
- Delete: the two Bricolage symlinks in `crates/postvak-ui/assets/fonts/` (the files in `assets/fonts/` stay until Task 5, because the docs still use them)
- Modify: `crates/postvak-ui/ui/theme.slint` (import, `heading-font`), and `font-weight` at `body.slint:798`, `common.slint:220`, `common.slint:337`, `rules.slint:267`
- Test: `crates/postvak-gui/src/html/render.rs:1296-1316`

**Interfaces:**
- Produces: font family `"Gabarito"`, weight 700, at `assets/fonts/Gabarito-Bold.ttf`. Task 5 uses it.

- [ ] **Step 1: Make the static font** in a temporary folder outside the repo. This was tried on 2026-12-30 and gives a 103 KB file with family `Gabarito`, style `Bold`.

```sh
curl -sSfLo v.ttf 'https://github.com/google/fonts/raw/main/ofl/gabarito/Gabarito%5Bwght%5D.ttf'
curl -sSfLo OFL-Gabarito.txt https://github.com/google/fonts/raw/main/ofl/gabarito/OFL.txt
python3 -m venv venv && venv/bin/pip install fonttools
venv/bin/fonttools varLib.instancer v.ttf wght=700 --static --update-name-table -o Gabarito-Bold.ttf
```

- [ ] **Step 2: Change the font test.** `the_fonts_load_once_per_thread_and_a_mails_own_stay_with_it` includes `Gabarito-Bold.ttf` and asserts on `"Gabarito"`. Run `cargo test -p postvak-gui the_fonts_load_once`. Expected: it does not compile, because the font is missing.
- [ ] **Step 3: Add the files and symlinks**, change the import, set `heading-font: "Gabarito"`, and set the four weights to 700. The comment "only its SemiBold is bundled" becomes "only its Bold is bundled".
- [ ] **Step 4: Run** the same test, then `cargo package -p postvak-ui --list --allow-dirty | ggrep -i -E 'gabarito|bricolage'`. Expected: PASS, two Gabarito files, no Bricolage.
- [ ] **Step 5: Commit** `feat(gui): Gabarito for headings`

---

### Task 4: Ink and accent in the window (PR 2)

**Files:**
- Modify: `crates/postvak-ui/ui/theme.slint`, `crates/postvak-gui/src/html/dark.rs:29`
- Modify: `tests/snapshots/*.png` (regenerated), `docs/src/gui.md` where it names an accent colour
- Test: `crates/postvak-gui/src/theme.rs`

- [ ] **Step 1: Write the failing test** in `theme.rs`:

```rust
/// Red only means trouble: the accent and the error colour must not look alike.
#[test]
fn the_accent_is_green_in_every_palette() {
    for p in palettes() {
        for color in [p.accent, p.highlight] {
            assert!(color.green() > color.red(), "{:?}: {color:?}", p.panel);
        }
    }
}
```

- [ ] **Step 2: Run** `cargo test -p postvak-gui the_accent_is_green`. Expected: FAIL on the first palette.
- [ ] **Step 3: Change `theme.slint`** to the two colour tables in the spec, value for value. "Pane and frame palettes" means light `paper` and `frame-day`, dark `night` and `frame-night`. The first comment's theme name becomes Duif, and comments that say vermilion, peach or ink blue describe the new colour.
- [ ] **Step 4: Change `LINK`** in `dark.rs` to `rgb8(0x3f, 0xd6, 0xb0)`. `dark_html_mail_uses_the_dark_pane_colours` fails without it.
- [ ] **Step 5: Run** `cargo test -p postvak-gui theme`. Expected: all pass with unchanged thresholds. If an avatar or account dot fails, change that tint only.
- [ ] **Step 6: Regenerate the snapshots:** `TZ=UTC UPDATE_SNAPSHOTS=1 cargo test -p postvak-gui snapshots`. Look at every changed PNG. Expected: no vermilion or peach on a link, dot or main button, no cut-off heading, and a tick, word or mark beside each success green.
- [ ] **Step 7: Run** `ggrep -rnE '1c2436|b83d1c|c4441f|a93a1a|b2391a|f08a68|e8562f' crates --include=*.slint --include=*.rs`. Expected: only the last light entry of `account-dots`, which stays.
- [ ] **Step 8: Commit** `feat(gui): Duif ink and green accent`

---

### Task 5: Logo, link preview and docs (PR 3)

**Files:**
- Modify: `assets/logo.src.svg`, `assets/social-preview.src.svg`, `docs/theme/postvak.css`, `docs/theme/head.hbs` (only if its `og:image:alt` is no longer true)
- Delete: `assets/fonts/BricolageGrotesque-SemiBold.ttf`, `assets/fonts/OFL-BricolageGrotesque.txt`
- Regenerated: `assets/logo.svg`, `assets/social-preview.png`

- [ ] **Step 1: `logo.src.svg`:** keep `viewBox="0 0 382 120"`. Background `#efe9dc`, `rx="26"`. Put the content of `icon.svg` where the postcard was, and "Postvak" in Gabarito 700, `#1f1f4a`. Fit the font size and spacing by eye.
- [ ] **Step 2: `social-preview.src.svg`:** keep 2560×1280. Background `#efe9dc`, the icon, "Postvak" in Gabarito 700, the line "Your inbox, organized by rules you write." and, smaller, "Your mail knows where to go." in `#08705d`. Keep the `rules.toml` card, on `#1f1f4a` with values in `#3fd6b0`.
- [ ] **Step 3: `postvak.css`:** Gabarito 700 in `@font-face` and the headings. Then:

| Variable | Light | Dark |
|---|---|---|
| `--sidebar-bg` | `#efe9dc` | unchanged |
| `--sidebar-fg` | `#1f1f4a` | unchanged |
| `--sidebar-non-existant` | `#5e5d67` | unchanged |
| `--sidebar-spacer` | `#dcd4c2` | unchanged |
| `--fg`, `--searchbar-fg` | `#1f1f4a` | unchanged |
| `--sidebar-active`, `--sidebar-header-border-color`, `--icons-hover`, `--links`, `--inline-code-color` | `#08705d` | `#3fd6b0` |
| `--search-mark-bg`, `--footnote-highlight` | unchanged | `#08705d` |
| `--blockquote-note-color` | `#3f3f86` | `#aeb8e8` |
| `--overlay-bg` | `rgba(31, 31, 74, 0.3)` | unchanged |

  The note colour is indigo, so it differs from the green tip. The first comment names Duif and the paper sidebar.
- [ ] **Step 4: Delete Bricolage** and run `packaging/icons.sh`. Expected: no font warning, and `git grep -il bricolage -- ':!docs/superpowers' ':!*CHANGELOG.md'` prints nothing.
- [ ] **Step 5: Check by eye:** build the book with the command that `.github/workflows/docs.yml` uses. Look at one page in light and in dark, the logo on white and on `#0d1117`, and the preview at 600 px wide. Expected: all text readable, and the favicon shows the head in its arch.
- [ ] **Step 6: Run** `cargo test --test docs --test packaging`. Expected: PASS.
- [ ] **Step 7: Commit** `docs(brand): Duif logo, link preview and docs theme`

---

### Task 6: Website (PR in `postvak-app/website`)

Work in a clone of that repo, on a branch from `origin/main`. Prepare it after Task 5; its screenshots need the merged stack.

**Files:**
- Create: `assets/fonts/Gabarito-Bold.woff2`, `assets/fonts/OFL-Gabarito.txt`
- Replace: `favicon.svg` (the app's `icon.svg`), `assets/icon.png`, `assets/social-preview.png`, `assets/gui_{inbox_light,inbox_dark,rules}.{png,avif}`
- Modify: `style.css`, `index.html:11-12`, `rule-examples.html:11-12`, and the screenshots' `alt` and nearby text where the window changed
- Delete: `assets/fonts/BricolageGrotesque-SemiBold.woff2`, `assets/fonts/OFL-BricolageGrotesque.txt`

- [ ] **Step 1: Font.** With the venv from Task 3 and `brotli` installed in it: `venv/bin/fonttools ttLib.woff2 compress Gabarito-Bold.ttf`. Change the `@font-face`, `--display`, both preload links, and the weight to 700 wherever `var(--display)` is used (`h1, h2, h3`, `.brand`, and any other hit).
- [ ] **Step 2: Colours in `style.css`.** Rename `--vermilion` to `--accent`, `--vermilion-ink` to `--accent-ink` and `--peach` to `--code-key`, and add `--accent-bright`:

| Token or value | New value |
|---|---|
| `--ink`, `--text` (light) | `#1f1f4a` |
| `--ink-deep` | `#12122f` |
| `--ink-line` | `#35356b` |
| `--accent` | `#17a68c` |
| `--accent-ink` | `#08705d` |
| `--accent-bright` (new) | `#3fd6b0` |
| `--code-key` | `#f3b39d`, unchanged, for `.k` only |
| dark `--link`, dark `--accent-text` | `var(--accent-bright)` |
| `.hero .eyebrow`, `.trust li::before`, `.hero h1 em` text, `.p`, `.hero.compact .newcomer a`, `.hero.compact .lede a` | `var(--accent-bright)` |
| `.button.primary:hover` | `#065a4b` |
| `.copy:hover` | `#45457f` |
| every `rgba(232, 86, 47, x)` | `rgba(23, 166, 140, x)` |
| `rgba(43, 54, 80, 0.9)` | `rgba(53, 53, 107, 0.9)` |
| `theme-color` in both pages | `#1f1f4a` |

- [ ] **Step 3: Images.** Copy the icon files and the link preview from the app repo. Take the three screenshots from the app's merged `main`, and make the AVIFs with the `ffmpeg` command in `.claude/skills/feature-sync/SKILL.md`. Decode one and look at it: text must stay sharp. Do not change the feature-sync commit in `README.md`; this is not a full sync.
- [ ] **Step 4: Check for leftovers.** Run `ggrep -rniE 'bricolage|vermilion|e8562f|b83d1c|f06a44|a3361a|1c2436|232, 86, 47|pigeonhole' --include=*.html --include=*.css --include=*.svg --include=*.md .` Expected: no output.
- [ ] **Step 5: Check the pages.** Run `pnpx html-validate@10.17.0 index.html rule-examples.html`. Expected: no errors. Look at both pages at 1280 and 390 px wide, in light and dark: contrast on the hero, the sorting animation, the current-page mark in the menu, and code samples.
- [ ] **Step 6: Commit** `feat: the Duif brand`. After the owner's go, merge it on the day the stack lands. Then check https://postvak.pataar.nl/ and `/docs/` for one matching favicon, font and accent.

---

### Task 7: Real desktops and the steps outside these repos

- [ ] **Step 1:** Ask the owner to look at the built app: the Dock and menu bar on macOS, and the task bar, launcher and tray on KDE Plasma and the launcher on GNOME. Record in each PR what it was compiled on and what it ran on.
- [ ] **Step 2:** Give the owner the outside list: the `postvak-app` avatar, the GitHub social preview of both repos, and the organisation README.
