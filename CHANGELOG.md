# Changelog

Each version's section becomes its GitHub Release description (see the release job in .github/workflows/build.yml), so write it for people using Nook. A tag with no section here doesn't release.

## 0.1.2

### Fixed
- Messenger, chats and mail no longer get stuck loading when you come back to their tab. Background tabs aren't frozen or unloaded anymore: they keep running, so their notifications keep coming.
- With memory saver on, pinned tabs still never unload. Pin the sites you want notifications from, like Facebook or Gmail.

### Privacy
- Search suggestions from your search engine are now off unless you turn them on (Settings › Search engine), since what you type is sent to it. When on, addresses you type are never sent. Suggestions from your history and bookmarks stay on your computer and keep working.

### Improved
- Standard ad blocking (the default, as in Brave) no longer blocks a site's own domains, which could break sites like Google Analytics' own dashboard. Aggressive blocks them too.
- A cleaner top bar, like Brave's: a shorter title row, brighter buttons, and a wider address bar centred on the window, with Nook's logo on its own pages.
- A tab's right-click menu opens beside the sidebar, so it no longer covers your tabs.

### New
- **Memory saver** in Settings › Performance, like Chrome's. It's off, so no tab unloads, until you turn it on: then choose when unused tabs unload (15 minutes, 1 hour or 4 hours) and which sites to always keep active.
- **Unload tab** in a tab's right-click menu frees its memory right away. It loads again when you go back to it.
- **Downloads settings** (Settings › Downloads): choose the folder downloads go to, have Nook ask where to save each file, and choose whether the downloads list opens by itself.
- **Security settings** (Settings › Privacy and security › Security), like Brave's. **Always use secure connections** is on: Nook opens sites over https:// when they support it, and warns you before loading one that doesn't (choose whether sites on your own network count). Also there: Safe Browsing with Microsoft Defender SmartScreen on Windows (off unless you turn it on, since it sends the sites you visit to Microsoft), turning off the JavaScript optimizer for fewer ways to attack, and a shortcut to your system's certificates. Secure DNS moved here.
- **Shields settings and a Shields button**, like Brave's. A shield in the address bar puts Shields down on a site that breaks (and back up), and on Windows shows how many trackers and ads it blocked on the page. Settings › Shields adds Standard or Aggressive blocking, Block scripts, Block fingerprinting (on: canvas, audio and processor details are slightly randomized per site and session), Block third-party cookies (on, Windows and Linux; macOS already blocks them), Forget me when I close this site, and Content filtering with optional lists for annoyances, cookie notices and 12 regions.
- **Tab search**, like Brave's: the button next to the sidebar button, or Ctrl+Shift+A, finds a tab among your open and recently closed ones as you type. Close tabs from the list too.
- **Appearance settings** (Settings › Appearance), like Brave's: a Light or Dark theme or your computer's (sites with a dark design follow it too), a home button, the tab search button, a default page zoom for new tabs, and a switch to keep pictures of your tabs out of their hover cards.

## 0.1.1

### New
- **Saved passwords.** Nook offers to save your password after you sign in, and shows your saved logins when you click into a sign-in form. Nothing is filled until you pick one. A new Passwords page (⋯ › Passwords) lets you see, copy, edit and delete them, and import or export them as CSV. They're kept encrypted by your system: Windows' data protection, the macOS Keychain, or your Linux keyring.
- **Bookmarks.** Click the star in the address bar or press Ctrl+D, then rename the bookmark or pick a folder in its card. All your bookmarks are on the Bookmarks page (Ctrl+Shift+O).
- **Import from another browser.** Bring your history and bookmarks from Brave, Chrome, Edge, Vivaldi, Opera or Firefox, from the welcome page on first run or Settings › Get started.
- **Address bar autocomplete.** Sites you've visited fill in as you type, and your search engine suggests searches (turn that off in Settings › Search engine). Never in private windows.

### Improved
- Linux and macOS: about half the memory at startup (setting up ad blocking briefly used 330 MB).
- Smaller downloads, even with everything above: each app is now about 1 MB (from 1.07–1.28 MB).
- Windows: Task Manager and Explorer now call the app "Nook".

### Fixed
- The address bar shows the page's address after you press Enter, instead of what you typed.
- Clicking away from the address bar no longer leaves its text selected.

## 0.1.0

The first release: a small, quiet browser on your system's own web engine (WebView2 on Windows, WebKitGTK on Linux, WebKit on macOS), so it's about 1 MB.

- Vertical tabs in a sidebar you can collapse, with previews, pinned tabs and tab groups
- Unused tabs go to sleep to free memory; your tabs come back next time
- Shields: blocks ads and trackers (EasyList, EasyPrivacy) and YouTube's video ads, skips tracking redirects and AMP pages, and makes you harder to fingerprint
- Secure DNS and WebRTC settings on Windows, Do Not Track, and deleting browsing data by time range
- A choice of search engines, history, downloads, find in page, zoom, QR codes, private windows
- Updates itself from GitHub Releases (Settings › About)
