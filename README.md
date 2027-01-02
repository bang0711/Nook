<p align="center"><img src="assets/icon.png" width="96" alt=""></p>

<h1 align="center">Nook</h1>

<p align="center">A small, quiet web browser. Under 2 MB, built on the web engine your system already has.</p>

<p align="center"><a href="https://github.com/bang0711/Nook/releases/latest">Download</a> · <a href="#building">Build it yourself</a></p>

---

Nook is a browser written in Rust on [wry](https://github.com/tauri-apps/wry) and [tao](https://github.com/tauri-apps/tao).
Instead of shipping its own copy of Chromium, it uses the engine built into your system: WebView2 on Windows, WebKitGTK
on Linux and WKWebView on macOS. That keeps the download under 2 MB and the memory use low. The layout takes
after Zen (tabs down the side) and the settings after Brave.

## Features

**Tabs**
- Vertical tabs in a sidebar you can collapse, or horizontal tabs on top, with hover previews of each tab
- Pinned tabs, and tab groups you can name, fold and move
- Drag a tab, several at once or a whole group out for a window of its own, or onto another window's tabs to put it there
- Workspaces: separate sets of tabs, for work and personal say, each with a name and colour
- A sidebar as wide as you like: drag its edge
- Split view: two tabs side by side, with a line between them to drag and a button to swap them
- Sites as apps: YouTube or Gmail in a window of its own without tabs, with its own icon in the Start menu and on the taskbar (Windows; Linux: in the applications menu)
- Peek: Shift+click a link to open it over the page you're on, then close it, keep it as a tab or put the two side by side
- A warning when a tab in the background keeps your processor busy or takes a lot of memory, with a way to unload it (Windows)
- Memory saver, like Chrome's (off until you turn it on): tabs you haven't used for 15 minutes (or 1 or 4 hours) unload to free memory and reload when you go back. Pinned tabs, tabs playing sound and sites you choose stay active, so chats and mail keep notifying
- A speaker on tabs playing sound (click it to mute), and mute for a tab or a whole site
- Reopens your tabs from last time; private windows are never saved

**Privacy** (Shields)
- Shields, like Brave's: blocks ads and trackers and hides the boxes they leave, with EasyList and EasyPrivacy (updated every few days, plus optional annoyance and regional lists), skips YouTube's video ads, stops many “turn off your ad blocker” walls, blocks third-party cookies and fingerprinting (sites see a common computer, slightly different on each), can block scripts, and can forget a site when you close it. A Shields button puts them down on a site that breaks
- Site permissions under the address bar's lock: location, camera, microphone, notifications, clipboard and sound (macOS: camera, microphone and sound; Linux: all but the clipboard)
- Skips click-tracking redirects (Google, Facebook, YouTube and others) and AMP pages
- Removes trackers from links (fbclid, gclid, utm_source and others)
- Sites only see your main language, to make you harder to fingerprint
- Global Privacy Control, which asks sites not to sell or share your data; optional Do Not Track
- Hide my IP: a button that sends everything Nook does through Tor, which it downloads from the Tor Project the first time and runs by itself (Windows and Linux)
- Or a proxy of your own, or Tor Browser's
- WebRTC IP handling and secure DNS (DNS over HTTPS) on Windows
- Always uses secure connections: sites open over https:// when they can, with a warning before one that can't; optional Safe Browsing (SmartScreen) on Windows, and a switch to turn off the JavaScript optimizer
- Delete browsing data by time range, and choose how long history is kept

**Extensions** (Windows)
- Dark Reader, uBlock Origin Lite, Bitwarden, SponsorBlock, Stylus and Return YouTube Dislike in one click from their makers' GitHub releases, kept up to date; others with “Add to Nook”, or the store’s own button, on their page in the Chrome Web Store, or from a `.zip` or `.crx` file (Manifest V3)
- The puzzle button in the toolbar lists them, and the pin beside each gives it a button of its own there; Settings › Extensions is where you add and manage them. One without a pop-up does its thing on the page you're on
- Nook says what each can do before adding it, and asks again if an update wants more. Nothing comes from the Chrome store without your click, so you check for new versions of those yourself
- They can't reach Nook's own pages (passwords, history, settings) or its toolbar, and don't run in private windows

**AI assistants**
- Off until you turn it on in Settings › AI assistants, and turning it off closes what an AI has open
- `nook mcp` is an [MCP](https://modelcontextprotocol.io) server: an AI app starts it and gets a browser without a window, whether Nook is open or not. Settings › AI assistants has what to copy into the app; for Claude Code it's `claude mcp add nook -- <path to nook> mcp`
- It can open, read and search pages, click, hover, drag, type, fill in forms, press keys, scroll, wait, use tabs, take screenshots and save PDFs (neither on macOS yet), run scripts, and translate a page on your computer. For testing a site it lists what went wrong in it, and shows it dark, in another size, or as a phone (Windows). Pages are told as text with numbers on what can be used, which takes far less than pictures
- It has a profile of its own, so not your sign-ins or passwords. Your bookmarks and your history each have a switch, off at first, and it can upload files only from a folder you choose, none at first. It opens websites only, not files, and may not use the camera, microphone or location. When a site needs you, it can show you its window, and it can open a page in your own Nook
- Clicks and keys are real input on Windows; on Linux and macOS they're made by a script, which a few sites ignore. On Linux it needs a screen, or `xvfb-run nook mcp`

**Everyday**
- Bookmarks: the button left of the address bar or Ctrl+D, a bookmarks bar, a panel with all of them, and a Bookmarks page with your folders in a tree, like Chrome's: nest, drag, rename, sort, undo, and export to a file other browsers can import
- Import bookmarks and history from Brave, Chrome, Edge, Vivaldi, Opera or Firefox
- Saved passwords: Nook offers to save them when you sign in and fills them when you pick one; a Passwords page to see, edit, import and export them (CSV)
- Address bar suggestions from your bookmarks and all of your history, which stay on your computer, and a choice of seven search engines (their search suggestions are off unless you turn them on)
- History, for as long as you choose. A downloads page and a Brave-style downloads bubble, with progress, time left and Cancel (macOS: without those); choose where downloads go, or be asked each time
- Translate pages on your computer (Firefox’s translator, with languages you download and remove in Settings), or with Google, DeepL (your key) or a LibreTranslate server; nothing is sent until you ask
- Reader mode (F9): just the article, without the clutter
- Screenshots (Ctrl+Shift+S) of a part or all of a page, to copy or save, and “Copy image” in a picture’s right-click menu (Windows)
- Record a window or the whole screen as an MP4, with the computer’s sound and your microphone (Windows)
- Picture in picture: a video in a small window while you use other tabs (Windows)
- The address bar also switches to tabs you have open, and does things: `dark`, `split`, `clear history`, `private window`. Right-click it for “Paste and go”
- A start page with your own sites, in your order, and a background or picture you choose
- Search shortcuts in the address bar: `w cats` searches Wikipedia, and you can add your own sites
- Find in page, zoom that’s remembered for each site (and a usual one for the rest), a QR code for the page, view source, save and print
- Tab search (Ctrl+Shift+A) through your open and recently closed tabs
- Light, dark or your computer's theme, an accent colour (or each workspace's own), and a toolbar with only the buttons you want (right-click it)
- Can be your default browser (Settings › Get started); links from other apps open in the Nook that's running
- A page that crashes says so and loads again with a click; its neighbours stay open. One that can't be reached says why, and loads by itself once you're back online (macOS: without that)
- Updates itself from GitHub Releases (Settings › About)

## Install

Get the latest version from the [releases page](https://github.com/bang0711/Nook/releases/latest).

| System | File | Notes |
|---|---|---|
| Windows 10/11 | `nook_<version>_x64-setup.exe`, or the bare `nook-windows-x86_64.exe` | Uses WebView2, which Windows already has |
| Linux (x86-64) | `.deb`, `.AppImage`, or the bare `nook-linux-x86_64` | Needs WebKitGTK 4.1 (`libwebkit2gtk-4.1-0`) |
| macOS 11+ | `.dmg` for Apple Silicon (`aarch64`) or Intel (`x64`) | |

Nook isn't code-signed yet. Windows SmartScreen will warn the first time ("More info" › "Run anyway"), and on macOS
the first launch needs right-click › Open.

## Your data

Everything stays on your computer, as small JSON files plus the engine's own cookies and cache:

| System | Folder |
|---|---|
| Windows | `%APPDATA%\nook` |
| Linux | `~/.config/nook` (or `$XDG_CONFIG_HOME/nook`) |
| macOS | `~/Library/Application Support/nook` |

To take it along, Settings › Get started › Export everything (Windows) puts all of it in one file, locked with a password
(AES-256), with the cookies that keep you signed in. Import it in another Nook, or after installing again.

Saved passwords are the exception: they're never written as plain text. Windows keeps them in that folder as
`passwords.dat`, encrypted for your Windows account (DPAPI); macOS keeps them in your Keychain, and Linux in your
keyring (GNOME Keyring, KWallet, anything with the Secret Service). With no keyring, Nook doesn't save passwords.

Nook only goes online by itself for four things: the ad blocking lists (easylist.to and adblockplus.org, every few days), the update check
(api.github.com, daily), new versions of the extensions you added from GitHub (api.github.com, daily, on Windows) and,
if you turn on secure DNS, your chosen DNS provider.

Translating on your computer uses [Firefox’s translator](https://github.com/mozilla/translations) (MPL-2.0). Nook
downloads it from Mozilla and GitHub, with the languages you ask for, into the `translate` folder there.

## Keyboard shortcuts

On macOS, use ⌘ for Ctrl. Settings › Keyboard shortcuts lists them and lets you change them.

| Keys | Does |
|---|---|
| Ctrl+T / Ctrl+W | New tab / close tab |
| Ctrl+Shift+T | Reopen the last closed tab, or all the tabs, the group or the window you closed at once |
| Ctrl+N / Ctrl+Shift+N | New window / new private window |
| Ctrl+L | Search or type an address |
| Ctrl+Tab, Ctrl+1…9 | Next tab, go to a tab |
| Ctrl+click or middle-click on a link | Open it in a new tab behind this one; with Shift, go to it |
| Shift+click on a link | Peek at it over the page |
| Ctrl+click, Shift+click on a tab | Pick several tabs, to drag, group, move or close together |
| Alt+← / Alt+→ | Back / forward |
| Ctrl+D | Bookmark the page |
| Ctrl+Shift+O | Bookmarks |
| Ctrl+Shift+B | Show or hide the bookmarks bar |
| Ctrl+H / Ctrl+J | History / downloads |
| Ctrl+F | Find in page |
| Ctrl+= / Ctrl+- / Ctrl+0 | Zoom in / out / reset |
| Ctrl+, | Settings |
| Ctrl+U / Ctrl+S / Ctrl+P | View source / save / print |
| Ctrl+Shift+S | Take a screenshot (Windows) |
| F9 | Reader mode |
| F11 | Full screen |
| F12 | Developer tools |

## Building

You need [Rust](https://rustup.rs) (stable). On Linux, also the WebKitGTK headers:

```sh
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev   # Debian, Ubuntu
```

Then:

```sh
cargo run --release           # quick build to try things
cargo build --profile dist    # small build: target/dist/nook
cargo test
```

The `dist` profile optimizes for size (`opt-level = "z"`, LTO, `panic = "abort"`, stripped), so it takes longer to
compile. Releases go one step further with `scripts/tiny.sh`: nightly Rust rebuilds the standard library with the same
settings and drops panic messages, for a binary about a fifth smaller
(`rustup toolchain install nightly --component rust-src` once).

Scripts in `scripts/` cover the rest:

| Script | Builds |
|---|---|
| `scripts/windows.sh` | The Windows exe from WSL, with the Windows Rust toolchain (`fast` and `tiny` variants), and the installer (`setup`) |
| `scripts/macos.sh` | macOS binaries and `.dmg` files (run on a Mac) |
| `scripts/release.sh` | Every installer this machine can make, into `./release` |
| `scripts/tiny.sh` | The smallest build, on nightly Rust with `build-std` |
| `scripts/sign.sh` | Nothing: it signs the programs of a release for Nook 2.1.0 to 2.4.0 (the workflow runs it) |

Linux's and macOS's installers are made with [cargo-packager](https://github.com/crabnebula-dev/cargo-packager)
(`cargo install cargo-packager --locked`). Windows has Nook's own: `setup/` packs nook.exe into one small file, and
Nook does the rest (`src/setup.rs`). With `/S` it installs without a window.

## Releasing

1. Bump `version` in `Cargo.toml`, add a `## <version>` section to `CHANGELOG.md` (it becomes the release's
   description; a tag without one doesn't release), and commit.
2. Tag the commit and push both together:
   ```sh
   git tag v0.2.0 && git push --atomic origin main v0.2.0
   ```

GitHub Actions (`.github/workflows/build.yml`) tests and builds Nook, then publishes a release with the installers and
bare binaries: Linux and Windows after a few minutes, both kinds of Mac added once GitHub has a Mac free. If it gives
up waiting for one, run the failed jobs again. Nook's update check reads that release and swaps in the binary
named for its system.

Nook 2.1.0 to 2.4.0 only install an update signed with Nook's [minisign](https://jedisct1.github.io/minisign/) key, so the
workflow signs with it as long as the repository secret `MINISIGN_KEY` is there. Later versions don't check: without the
key a release still goes out, and only those old versions have to download it by hand.

## Project layout

| Path | What's there |
|---|---|
| `src/main.rs` | Startup and the event loop |
| `src/app.rs`, `src/window.rs` | The browser: windows, tabs, commands |
| `src/tear.rs` | Dragging a tab, several or a group out into its own window, or into another one |
| `src/mcp.rs`, `src/js/agent.js`, `src/js/errors.js` | `nook mcp`: Nook without a window for AI apps, and what they see and do in a page |
| `src/picks.rs` | Several tabs picked at once: their menu and what it does |
| `src/spaces.rs`, `src/split.rs` | Workspaces, and two tabs on screen: split view and Peek |
| `src/apps.rs`, `src/js/app.js` | Sites as apps: their windows, icons and shortcuts |
| `src/capture.rs` | Screenshots, copying images and recording the screen (Windows) |
| `src/heavy.rs` | Finding background tabs that use a lot |
| `src/menus.rs` | Menus, address bar suggestions, downloads bubble |
| `src/actions.rs` | What the address bar can do besides opening pages, and the tabs it switches to |
| `src/keys.rs` | Keyboard shortcuts and the ones you changed |
| `src/start.rs` | The start page as you arranged it |
| `src/store.rs` | Settings, history and other saved data |
| `src/bookmarks.rs` | Bookmarks and their folders |
| `src/adblock.rs`, `src/filters.rs` | Ad and tracker blocking, and matching the lists' finer rules |
| `src/site.rs` | Site permissions, muting and the tabs' speaker |
| `src/shields.rs` | Shields' page protections: script blocking and fingerprint randomizing |
| `src/secure.rs` | "Always use secure connections": https:// first, a warning before http:// |
| `src/passwords.rs` | Saved passwords and the system keystores that keep them |
| `src/extensions.rs` | Browser extensions: getting, checking and updating them, their buttons and pop-ups (Windows) |
| `src/translate.rs` | Page translation and the services it can use |
| `src/packs.rs` | Translating on your computer: downloading, checking and removing languages |
| `src/import.rs`, `src/sqlite.rs` | Importing from other browsers, and a tiny read-only SQLite reader for it |
| `src/update.rs` | Updates from GitHub Releases |
| `src/profile.rs` | Everything in one locked file, and back (Windows) |
| `src/default.rs` | Being the default browser |
| `src/setup.rs`, `setup/` | Windows: installing and uninstalling, and the small program people download for it |
| `src/platform.rs` | Windows, Linux and macOS specifics |
| `src/ui/` | The browser's own interface (toolbar, sidebar, menus), as HTML |
| `src/pages/` | `nook://` pages: start page, settings, history, bookmarks, passwords, downloads, welcome, the insecure-site warning, screenshots and recording, and what shows when a site can't be reached |
| `src/styles/` | The CSS of `src/ui` and `src/pages`, one file per page; `base.css` and `accent.css` are shared. The build puts it into the pages |
| `src/scripts/` | The JavaScript of those pages, one file per page; put in the same way |
| `src/js/` | Scripts added to web pages (shortcuts, find, right-click menu, icons…) and to extensions' pop-ups |
| `assets/` | Icons and logos. `assets/icons/` has one file per drawing in Nook’s pages (`16` and `24`: the size it’s drawn on); `<svg icon="24/folder"></svg>` in a page or script puts one in |
