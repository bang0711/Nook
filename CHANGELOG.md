# Changelog

Each version's section becomes its GitHub Release description (see the release job in .github/workflows/build.yml), so write it for people using Nook. A tag with no section here doesn't release.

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
