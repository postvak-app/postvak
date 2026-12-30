# Postvak — notes for agents

Spec: `docs/superpowers/specs/2026-10-06-postvak-core-design.md`. Read it before changing behaviour.

## Module map
Five crates in one workspace. `crates/postvak-core` holds every module below except `gui`, `update`, `mcp` and `main` + `cli/`; `crates/postvak-gui` holds `gui` (its crate root) and `update`; `crates/postvak-ui` holds the GUI's `ui/*.slint` and the Rust its `build.rs` generates from them, in a crate of their own so an edit to `postvak-gui` does not compile that code again; `crates/postvak-mcp` holds `mcp`; the root crate `postvak` is the binary, whose `gui` and `mcp` features turn the front-end crates on. Below the front ends nothing depends on Slint, Blitz or rmcp, and only `postvak-core` depends on rusqlite (the front ends only in tests), so nothing else can open a store. A published crate cannot reach files outside its directory, so what one embeds from `assets/` or `docs/src/` is a symlink inside it (`crates/postvak-ui/assets/`, `crates/postvak-core/src/docs/`).

- `account` adding an account (validate, test the login through the daemon, store the keyring secret, save config.toml) and waiting for the daemon to start it; the only code that adds one; trusting an authserv-id for one (`trust_authserv_id`)
- `actions` direct actions on chosen messages (mark, move, archive, delete); same `apply` as rules; putting back what one logged action did (`undo.rs`: moves back, flags reversed, deletes restored from their backups, mail changed since left alone); downloading a message for the reader, a large one's text, HTML and `cid:` images first (`fetch_body`), and one attachment on its own (`fetch_attachment`)
- `autostart` opening the window at login (`gui --background`): on macOS Postvak.app's login item (`autostart/login_item.rs`, `SMAppService`, macOS 13 and later) or else a launch agent, an XDG autostart entry on Linux, the Background portal in a Flatpak (`autostart/portal.rs`); the only code that turns it on or off
- `badge` the unread count on the Linux task bar or dock entry (the Unity LauncherEntry signal over D-Bus) or the macOS Dock icon; the GUI keeps it current while open
- `config` accounts and identity (address + aliases); the only writer of config.toml (`save_account`, `save_theme`, `update_sending`)
- `credentials` keyring or password command; `Secret` has no Debug
- `daemon` the background process that owns sync and IMAP: `mod.rs` the server (socket, lock, log, idle exit), `wire` the JSON-lines protocol, `client` what front ends use (CLI, GUI, MCP; auto-starts the daemon), `service` launchd and systemd
- `engine` one sync thread per account, commands in and events out; applies a config change by restarting only the changed accounts, each once its old thread ended; what the daemon runs
- `gui` the Slint window (`postvak-gui`, feature `gui`, on by default), which talks to the daemon through `daemon::Client`: `state` holds the state and is the only code that changes it, its `App` methods split by job (`html_view`, `opened`, `folder_dialog`, `rules_view`, `acting`, `composing`); `load` reads the list's rows from the stores, on a thread of its own for a view change, a sync event or a search keystroke, and on the window thread otherwise (startup, a filter, entering or leaving search, opening a message from a notification, whose row is looked up right after); `reader` reads the opened message (its row, raw bytes and MIME parse) on a thread of its own, coalescing fast steps through the list; `ui/*.slint` (in `postvak-ui`) draws; `compose` is the composer without a toolkit: its fields, checks and questions, its recovery file and its draft's files, while saving and opening drafts and the leave question live in `state/composing.rs`; `bind` shows the state in the window and turns its callbacks into `UiAction`s, with `rows` the lazy models (list rows, HTML strips); `list`, `folders`, `body`, `status`, `toolbar` (the reader's message actions), `rules` and `keys` word what the views show without a toolkit; `preferences` is the Preferences dialog without a toolkit, its General, Accounts and Sending pages (the undo delay, a signature per address, each account's SMTP server, guessed or from config.toml), and what each change writes through `config`; `menu` says what each of the window's `MenuAction`s does; `undo` keeps the window's gestures for `z` and words the toast; `avatar` picks the colour behind a sender's initials; `account` is the add-account form without a toolkit, for `lib.rs` (first run) and `state`; `opener` opens a link or file with the desktop's app, on Linux with an activation token the window asks for, so the app comes to the front; `instance` keeps to one window (`gui.lock`, `gui.sock`): a second start hands the first what it was asked and exits; `save_as` is the desktop's save dialog (the FileChooser portal on Linux, `NSSavePanel` on macOS), `open_files` its open dialog for Attach… (`NSOpenPanel` on macOS); `persist` is `window.json`; `tray` makes the macOS menu bar glyph a template image, which Slint has no property for; `worker` starts the window's background threads, one-off (`oneshot`) or taking jobs in turn (`Worker`), and logs one the OS refuses rather than panicking; tests use `test_support::Fixture` with `Driver` (the state, keys and a clock) or `Fixture::window()` (the real window under Slint's testing backend), and wait for another thread with `tick_until` or `wait_until`, and `snapshots` compares the views with `tests/snapshots/*.png`; `html` is the HTML body view, with its render thread (`html/render.rs`, Blitz), the parse that gives up on markup nested too deep (`html/depth.rs`), the net provider that serves `cid:`, `data:` and downloaded remote content from memory (`html/net.rs`), the downloads the user asks for (`html/fetch.rs`, public hosts only, never logged, kept in memory for an hour), which go into the laid-out page without parsing it again unless they are more than images, and the dark theme's colours, changed on the computed styles and never in the HTML (`html/dark.rs`); layout follows one grid, `Theme` in `postvak-ui`'s `ui/theme.slint` (kept equal to `theme.rs` by a test): rows `row` (24), icon buttons `control` (28), content `inset` (16) from a pane's edge and `pad` (8) inside a row, dialogs one of the `dialog*` widths, a divider `Hairline` (`ui/common.slint`); the folder pane and menu bar are `Theme.frame`, the list and reader one sheet in `Theme.pane` to the window's right and bottom edges, a selected row `cursor` while its pane has the keyboard; so use those rather than literal sizes
- `folder_name` folder names above the wire, where they are UTF-8: comparing them in NFC, the store's own spelling of one (`known`), and the `INBOX` + delimiter namespace the GUI's tree and the rules' warnings share
- `folder_ops` creating, renaming and deleting a folder: the checks, then the server, then the store; a delete of a folder holding mail needs a mode (move it to Trash, or back every message up first) and the count the user confirmed
- `help` help texts shared by the CLI and the MCP tool descriptions, the MCP server instructions, and the documentation pages `postvak guide` and the MCP `docs` tool serve
- `mail_ops` `MailOps` trait; `imap.rs` is the real client, which encodes and decodes folder names as modified UTF-7 (`utf7.rs`) so nothing above it sees the wire form; `RecordingOps` is the test fake
- `main` + `cli/` clap only; no logic
- `mcp` the MCP server (`postvak-mcp`, feature `mcp`, on by default): `tools` defines the tools and their scopes, `backend` is the only code touching store, rules or the daemon, `install` registers hosts
- `message` header parsing, thread id, body text, the HTML part and its `cid:` images
- `motion` whether the desktop asks for less motion: Reduce motion on macOS, the Settings portal on Linux (its `reduced-motion`, GNOME's and Plasma's own settings); the GUI's `motion` keeps `Theme.reduce-motion` equal to it, which makes every fade instant
- `notify` desktop notifications for new mail, where a click opens the message with `postvak gui --open`; on Linux over D-Bus (`notify/dbus.rs`), on macOS from Postvak.app through `UNUserNotificationCenter` (`notify/user_notifications.rs`) and from a binary that is no app through `mac-notification-sys` (`notify/mac.rs`), whose clicks arrive on the run loop the daemon's main thread runs while it waits for clients
- `output` JSON rows shared by `--json` and MCP results
- `page` pages of `list` and `search` over several accounts: one newest-first order, the keyset cursor both front ends share, and the counts
- `paths` platform dirs, atomic writes, `stable_exe` (the binary path that survives `brew upgrade` and AppImage mounts), whether this is the macOS app opened from Finder (`launched_as_app`)
- `portal` XDG desktop portals on Linux: one request and its `Response` (`request`), the save dialog (`save_file`), the desktop's settings and their changes (`settings`, `follow_settings`), and the Flatpak portal's `Spawn`, which starts the daemon in a sandbox of its own (`spawn_sandboxed`); `autostart`, the daemon's client, `motion` and the GUI's Save as… use it
- `rules` parse + validate + schema (`mod.rs`), the `forward` action's table and its pure decisions: the once-only key, the loop guard, the rate and the draft it sends (`forward.rs`), pure `evaluate` (`engine.rs`), side effects, a forward queued before the rest and whether a forward rule waits for approval (`apply.rs`), what the rules would do to a whole folder without acting (`coverage.rs`), the only writer of rules.toml (`edit.rs`), what leaves the file valid but not doing what was meant: a file sync's conflicting copy, a rule for an account not set up here (`warnings.rs`)
- `send` sending mail (`docs/superpowers/specs/2026-11-02-sending-design.md`): an account's SMTP server and the guess for it within its own domain (`guess`), building a message (`build`) and the checks before one is queued (`check`), building and reading drafts, saving them through the daemon (`drafts`), replies and forwards (`reply`) with the HTML quote (`quote_html`), the editor (`edit`), sendmail arguments for `--raw` (`sendmail`), what `postvak send` does (`compose`), the outbox on disk (`outbox`), a sender thread per account in the daemon (`sender`), the Sent copy and the flag on the original done by the IMAP thread (`sent`); the SMTP client is `SmtpOps` over lettre (`smtp.rs`), `RecordingSmtp`/`SharedSmtp` the test fakes
- `senders` sender statistics: a folder's stored mail grouped by address or registrable domain, with counts, dates, a few subjects and the rules that match; what `senders` and `rules coverage` show
- `search` the query syntax: `parse` reads what the user typed and never fails, `plan` builds the one FTS5 expression and the SQL predicates `Store::search` runs (operators such as `from:` and `after:` are column terms and predicates there); nothing else names the FTS table
- `store` one SQLite file per account; migrations in `crates/postvak-core/migrations/`
- `sync` per-account loop: sync folders in chunks, run rules, run commands, IDLE
- `time` the current Unix time, and timestamps shown in local time
- `trash` `.eml` backups before any rule delete
- `update` whether a newer release is out (GUI only): GitHub's latest release at most once a day, cached; never updates itself

`tests/architecture.rs` checks the ownership rules above that crate boundaries cannot: `mcp`, `rules` (rules.toml writes), `config` (config.toml writes), `search` (the FTS table) and `gui` views; allowed exceptions live there with a reason. It also checks the dependency graph from `cargo metadata`: nothing `postvak-core` pulls in is Slint, Blitz or rmcp, and no other crate depends on rusqlite outside its tests.

## Surfaces
- A feature ships on the CLI, MCP and GUI together unless its spec names the exception; `help` and `output` are shared so the texts and JSON rows stay identical
- Logic lives in a library module. Anything that touches IMAP goes through the daemon as a `Command`. Front ends only call `postvak-core` and `daemon::Client`

## Platforms
- Postvak supports macOS and Linux. On Linux, KDE Plasma on Wayland comes first; GNOME, other desktops and X11 are supported wherever the desktop allows it
- A desktop integration (notifications, tray, unread badge, keyring, `mailto:` handler, autostart, theme, opening links and files) ships on every supported platform, not only the one it was built on. Where a desktop lacks the mechanism, such as GNOME without a tray, fall back to what works there and say so in `docs/src/`; never leave it silently missing
- The packages carry the integration too: the `.desktop` file and metainfo, Flatpak permissions and portals, the AppImage and `Info.plist` in the macOS app

## Definition of done
- `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`, `cargo machete` and `cargo deny check` all pass
- New logic has a test; a bug fix has a regression test
- No `unwrap`, `expect`, `panic!`, `unreachable!`, `todo!` or `unimplemented!` outside tests (clippy denies them; tests use `panic!` for a case that cannot happen); where a call cannot fail, a narrow `#[expect(…, reason = "…")]` says why. Clippy denies `#[allow]` (an `#[expect]` fails once its lint stops firing) and any attribute without a `reason`
- Platform coverage reported honestly: say "compiled on" vs "ran on"
- Every new dependency has a one-line reason in `[workspace.dependencies]` of the root `Cargo.toml`; crates name it with `workspace = true`
- Do not broaden a task into adjacent features
- After changing CLI flags or rule types, run `POSTVAK_BLESS=1 cargo test` to regenerate `docs/src/cli.md` and `docs/src/rules.schema.json`, and commit them
- After GUI work, run `TZ=UTC UPDATE_SNAPSHOTS=1 cargo test -p postvak-gui snapshots` and look at the changed PNGs in `tests/snapshots/`; Slint's software renderer draws them, on any machine
- Prose lives in `docs/src/`; `README.md` contains `docs/src/index.md` verbatim

## Privacy
- Never read message bodies from a user's store, and never log bodies or secrets
- Schema, counts and your own test fixtures are fine

## Live IMAP tests
`tests/imap_live.rs` runs against two local Dovecot servers and is skipped unless `POSTVAK_TEST_IMAP_HOST` is set:

```sh
docker compose -f tests/dovecot/compose.yml up -d
POSTVAK_TEST_IMAP_HOST=localhost cargo test --features testing --test imap_live
```

Port 10993 advertises MOVE, UIDPLUS, LIST-STATUS and ID, port 11993 none of them; port 10143 is 10993's plain listener with STARTTLS, port 12143 a server without TLS at all. Each test logs in as its own throwaway user. `tests/dovecot/gen-certs.sh` regenerates the test-only CA.

The notification click test runs against a stand-in server on a private session bus, so nothing reaches your desktop: `dbus-run-session -- env POSTVAK_TEST_DBUS=1 cargo test -p postvak-core notify::dbus badge`.

## Property tests
`crates/postvak-core/tests/fuzz.rs` feeds hostile input to the message, rules and wire parsers; the only assertion is no panic. Deeper search: `PROPTEST_CASES=20000 cargo test --release -p postvak-core --test fuzz`. A finding becomes a named test; unfixed ones go in `crates/postvak-core/tests/known_bugs.rs` as `#[ignore = "BUG: …"]`. `.github/workflows/nightly.yml` runs this search, and the one below, every night with ten times the cases.

## Model-based sync tests
`crates/postvak-core/tests/sync_model.rs` runs random server events and sync passes against `RecordingOps`; search deeper with `PROPTEST_CASES=2000 cargo test -p postvak-core --features testing --test sync_model`.

## Build speed
`mise install` brings the tools the checks, docs and packaging use: cargo-deny, cargo-machete, cargo-nextest, codegraph, kache, mdbook, resvg and more. Run `codegraph init -y` once per clone and per worktree; a worktree inside this one otherwise reads the main checkout's index, which holds another branch. It re-indexes on its own after that. Run `kache init` once per machine to make kache your `RUSTC_WRAPPER`; it edits your own `~/.cargo/config.toml`, so the repo does not do it for you. Edit loop: `cargo check`, `cargo nextest run`.

Run `packaging/icons.sh` after changing `assets/icon.svg`, `assets/logo.src.svg`, `assets/social-preview.src.svg` or `assets/tray.svg`, and commit what it writes.

## Stacked PRs
When a change builds on one still in review, or is too big to review in one go, stack it with GitHub's `gh stack` extension (`gh extension install github/gh-stack`; `gh skill install github/gh-stack` teaches an agent its commands). `gh stack init` or `add` makes each layer a branch, `gh stack submit` opens one PR per branch and links them as a Stack on GitHub, each based on the branch below it.

GitHub merges a stack only when its branches are linear, so stacked branches are the one place to rebase: keep a stack current with `gh stack sync` (fetch, rebase onto `main`, push with `--force-with-lease`), and after changing a lower branch run `gh stack rebase --upstack`, then `gh stack push`. Never merge `main` into a stacked branch, and never rebase or force-push one by hand; let `gh stack` do it. Don't edit a stack's branches while GitHub's server-side rebase runs after a partial merge.

Auto-merge does not work on stacked PRs. Once a PR and those below it are green and approved, `gh stack merge <pr>` lands them together through the merge queue; then `gh stack sync --prune`.

## Releasing
Conventional commits on `main` drive everything. release-plz keeps a release PR open, with one version, one changelog and one tag for all four crates (`release-plz.toml`); merging it publishes them to crates.io and pushes the `vX.Y.Z` tag, and dist's `release.yml` builds the binaries, creates the GitHub release and updates `postvak-app/homebrew-tap`. On the tag, `macos-app.yml` runs `packaging/macos/package.sh` on macOS (Postvak.app on a DMG, notarized once the Apple secrets below exist), attaches the DMG to the release and writes `Casks/postvak.rb` in the tap from `packaging/macos/postvak.rb.in`; rerun it for a tag via workflow_dispatch. Regenerate `release.yml` with `dist generate` after changing `dist-workspace.toml`; never edit it by hand. The same tag starts `appimage.yml`, which waits for that release, repackages its Linux binaries as AppImages (`packaging/linux/appimage.sh`, pinned appimagetool and runtime) and attaches them. `docker.yml` builds the binary without the GUI (CLI, daemon and MCP server) from the tag, on a native runner per architecture, and publishes it as the `ghcr.io/postvak-app/postvak` image for amd64 and arm64 (`packaging/docker/Dockerfile`). `flatpak.yml` does the same as Flatpak bundles (`packaging/linux/flatpak.sh`, manifest in `packaging/linux/flatpak/`), then starts `docs.yml`. That workflow deploys postvak.pataar.nl: the landing page from `postvak-app/website` at the root, the book under `/docs/` with a redirect from each page's old root path (`docs/site.sh`), and the Flatpak repository; `postvak-app/website` starts it on each push to its `main`. Every deploy mirrors the Flatpak repository from the live site and imports the latest release's bundles (`packaging/linux/flatpak-repo.sh`), so `flatpak update` finds them at `postvak.pataar.nl/flatpak/`.

One-time setup, by the repo owner:
1. Create `postvak-app/homebrew-tap` (public, empty); dist writes `Formula/postvak.rb` and `macos-app.yml` writes `Casks/postvak.rb`.
2. Add repo secret `HOMEBREW_TAP_TOKEN` to `postvak-app/postvak`: a fine-grained token with Contents read/write on `postvak-app/homebrew-tap`.
3. Add repo secret `RELEASE_PLZ_TOKEN`: a fine-grained token with Contents and Pull requests read/write on `postvak-app/postvak`.
4. Publish the current version by hand (crates.io requires the first publish of a crate with a token): `cargo publish --workspace`, then `git tag vX.Y.Z && git push origin vX.Y.Z` to run the first dist release.
5. On crates.io, add a trusted publisher for each of `postvak`, `postvak-core`, `postvak-gui`, `postvak-mcp` and `postvak-ui`: repository `postvak-app/postvak`, workflow `release-plz.yml`.
6. For the macOS app, add repo secrets: `APPLE_CERTIFICATE` (base64 of the Developer ID Application .p12), `APPLE_CERTIFICATE_PASSWORD`, `KEYCHAIN_PASSWORD` (any random string), `APPLE_ID`, `APPLE_PASSWORD` (an app-specific password) and `APPLE_TEAM_ID`. Without them the DMG is signed ad hoc, and the cask keeps a `postflight` that clears the quarantine flag (the `@ADHOC@` lines in `packaging/macos/postvak.rb.in`); with them those lines are dropped. The packaging has never run on a Mac before its first PR run; check that DMG by hand once.
7. Under Settings → Code security, enable Dependabot alerts and security updates; version updates come from `.github/dependabot.yml`.
8. For a signed Flatpak repository, add repo secret `FLATPAK_GPG_PRIVATE_KEY`: an armored secret key without a passphrase, used only for this (`gpg --quick-gen-key "Postvak Flatpak repository" rsa4096 sign never`, then `gpg --armor --export-secret-keys <fingerprint>`); keep a backup offline. `docs.yml` signs every deploy with it and puts its public key in `postvak.flatpakrepo` and `postvak.flatpakref`. Losing or replacing the key means every user re-adds the remote.
9. Add secret `POSTVAK_DOCS_TOKEN` to `postvak-app/website`: a fine-grained token with Actions read/write on `postvak-app/postvak`, so a push there redeploys the site.
10. After `docker.yml` first pushes the image, make the `postvak` package on ghcr.io public (Package settings → Change visibility); new packages start private.
