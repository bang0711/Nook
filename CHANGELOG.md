# Changelog

Each version's section becomes its GitHub Release description (see the release job in .github/workflows/build.yml), so write it for people using Nook. A tag with no section here doesn't release.

## 2.7.1

### Changed
- The address bar no longer sends you to a tab that’s open already. Type `youtube.com` in a new tab and it opens there, also when YouTube is open in another one. To find an open tab, use the tab search button.

## 2.7.0

### New
- **Windows: screenshots**: ⋯ › Take a screenshot, or Ctrl+Shift+S. Drag over the part you want, or take “Whole page” for everything down to the bottom. Then copy it, or save it with your downloads.
- **Windows: record your screen**: ⋯ › Record screen. Pick a window or the whole screen, with the computer’s sound if you like, and your microphone. The time, pause and stop are in the toolbar meanwhile. It goes on while you use other tabs or apps, and ends up with your downloads as an MP4, which plays anywhere.
- **Windows: Copy image** in the right-click menu of a picture, ready to paste into a chat or a document.

### Changed
- The buttons beside a link you peek at (Shift+click) have Nook’s glass tooltips too.

## 2.6.0

### New
- **Sites as apps** (Windows and Linux): open YouTube or Gmail, then ⋯ › Install as an app. It gets its own entry in the Start menu, with its own name and icon, and opens in a window of its own without tabs. On Windows it also has its own button on the taskbar: right-click that to pin it. Links to open in a tab go to your usual Nook window. To remove an app: ⋯ in its window › Uninstall.
- **Split view: swap sides**. The ⇄ button in the toolbar slides the two pages past each other, each as wide as it was. It’s also in a tab’s right-click menu, in the one of the line between the pages, and in the address bar: type `swap`.

### Changed
- **Tooltips in Nook’s own glass**: resting on a button brings its name in softly instead of the system’s grey box, with its shortcut beside it. Move along the toolbar and the next one shows at once.

### Fixed
- Downloads: in a narrower window, “Open downloads folder” lay over the search box. It’s “Open folder” now, and goes under the search when there’s no room beside it.
- Settings: in a very narrow window, the cookies menu squeezed its own text.

## 2.5.0

### New
- **Harder to recognize**: Shields’ “Block fingerprinting” now tells sites about a common computer instead of yours. They see a usual graphics card, 8 GB of memory and plain Microsoft Edge. It also covers the scripts sites run in the background. (Graphics card, memory, Edge and background scripts: Windows. Linux and macOS already hide the card and the memory.)
- **Trackers are removed from links**: fbclid, gclid, utm_source and about 30 others, which tell a site who sent you and which click was yours. (Linux and macOS: when you follow a link in the same tab, only the page’s scripts are kept from seeing them.)
- **Sites are told not to sell or share your data**, with Global Privacy Control. In some places, such as California, companies have to follow it. (Linux and macOS: only sites whose scripts ask are told.)
- **Hide my IP** (Windows and Linux): the onion button in the toolbar sends everything Nook does through Tor, a free network, so sites see another address than yours. No account and nothing to install: Nook downloads Tor (about 24 MB) from the Tor Project the first time, and restarts to turn it on or off, with your tabs. It’s slower, and some sites turn it away; “New address” often helps. To hide the button, right-click the toolbar.
- **Use a proxy** (Windows and Linux): Settings › Privacy and security › Security › Use a proxy. Sites see its IP address instead of yours, and Nook’s own downloads go through it too. If it stops, pages don’t open rather than go around it.
- **Windows: a puzzle button in the toolbar lists your extensions**, as in Brave. Click one to use it, even if it has no button of its own in the toolbar; the pin beside it puts that button there or takes it away. To hide the puzzle button, right-click the toolbar.
- **Flags beside the languages** in Settings › Languages.
- **Windows: take your whole Nook with you**: Settings › Get started › Export everything puts your bookmarks, history, passwords, settings, extensions, open tabs and the sites you’re signed in to in one file, locked with a password. Import it on a new computer, and you don’t have to sign in everywhere again. (A few sites, such as banks, may still ask on another computer.)
- **Windows: a new installer**, in Nook’s own frosted glass and light or dark like the rest of it. The lamp in Nook’s doorway comes on when it’s in. It’s less than half the download (1 MB, was 2.2 MB), you can update over a Nook that’s open, and uninstalling looks the same. Nooks that update themselves get the new uninstaller too.

### Changed
- **A link you open in a new tab stays behind**, as in Brave: Ctrl+click it (⌘+click on a Mac), middle-click it or pick “Open link in new tab”, and it loads while you stay on your page. Add Shift to the click to go to the new tab.
- When Nook restarts itself, after an update say, your tabs come back even if it doesn’t reopen them otherwise.
- Windows: calls in websites now show sites only the address of the connection you use, so not one outside your VPN. Settings › Privacy and security › WebRTC IP handling policy has the other choices.
- Extensions are now a part of Settings, and its search finds them too.
- Windows: Nook is about 7% smaller, even with everything above.
- Updates no longer need to be signed with a key of Nook’s own. They still come only from Nook’s releases on GitHub, over a secure connection.

### Security
- A website could pretend to be one of Nook’s own pages for a moment while it opened it, and so change your settings or save your passwords to a file. Seen on Linux. Nook’s pages now prove who they are, on every system.
- Windows: a file named curl.exe beside nook.exe, in your downloads folder say, could run instead of the system’s. Nook now starts only the system’s own.
- A website could work out the secret behind “Block fingerprinting” and recognize you on other sites until Nook restarted, or get around it. Both are closed.

### Fixed
- Windows: the WebRTC IP handling policy you chose had no effect. It does now.
- The highlight no longer stutters as it slides between tabs.

## 2.4.0

### New
- **AI assistants can use Nook** once you turn it on in Settings › AI assistants. An AI app that supports MCP, such as Claude or Cursor, can open and read pages, click, drag, fill in forms, take screenshots, save PDFs, translate pages on your computer and test sites (their errors, in the dark, on a phone’s screen), in a hidden Nook of its own that works even while Nook is closed. It blocks ads as yours does, but doesn’t have your sign-ins or passwords. It can see your bookmarks and your history only if you turn that on, each by itself, and can only upload files from a folder you choose. When a site needs you, to sign in or solve a captcha, the AI can show you its window, and it can open what it found in your own Nook. It takes about 5 MB until the AI opens its first page. (macOS: no screenshots or PDFs yet. Phone screens: Windows only)
- **Windows: extensions that only have a button now work**, such as ones that outline a page or clean it up. They get a button in the toolbar like the others. Many of them ask only for the page you’re on when you click; Nook can’t limit them to that, so it asks you first. For one you already have, press “Make its button work” on the Extensions page, or add its file again.
- **Search in long lists**, such as the languages in Settings › Languages. What you type there stays on your computer.

### Changed
- The Extensions page is tidier: each extension shows at a glance which websites it can reach, “What it can do” opens smoothly, and showing it in the toolbar, its options, checking for a new version and removing it are buttons beside that.

### Fixed
- A tab that a download link opened closes once the download starts, or you cancel “Save as”. It used to stay open, empty.

## 2.3.0

### New
- **Peek at a link**: Shift+click one, or right-click it and choose “Peek at link”, and it opens over the page you’re on. Esc or a click beside it closes it; its buttons make it a tab or put the two side by side.
- **Stronger ad blocking**: Shields now also uses the lists’ finer rules, about 30,000 more. They stop ads that come from the site itself or from addresses it shares with other things, and hide the empty boxes ads leave on particular sites. On Windows, tabs that ads open are blocked too. If a site stops working, put Shields down there with its button.

### Changed
- Nook is about 14% smaller.
- Windows: the Chrome Web Store’s own button now opens Nook’s window, as “Add to Nook” does, instead of Microsoft Edge’s “Allow extensions from other stores”.

### Fixed
- Windows: following a link to a site on the ad lists, a statistics service’s own page say, showed an error instead of the page.

## 2.2.0

### New
- **Nook remembers the zoom of each site**, for all its tabs and the next time you’re there. Private windows start from yours but don’t save theirs.
- **Search shortcuts**: type `w cats` in the address bar to search Wikipedia for cats, or `yt`, `gh`, `rd` and `maps` for YouTube, GitHub, Reddit and Google Maps. Change them or add your own in Settings › Search engine.
- **The address bar goes to tabs you have open**: type a few letters of one, in any window, and pick “Switch to tab”.
- **The address bar does things**: type `dark`, `split`, `downloads`, `clear history` or `private window` and press Enter. For a word you might be searching for, like `print`, the search stays first and the action is under it.
- **Paste and go**: right-click the address bar.
- **Arrange the start page**: add your own sites, pin them, drag them into order, and choose a background or a picture of yours.
- **Drag the sidebar’s edge** to make it wider or narrower. A double-click brings back the usual width.
- **Your own accent colour**, in Settings › Appearance, or the colour of the workspace you’re in.
- **Change the keyboard shortcuts** in Settings › Keyboard shortcuts, which also lists them all.
- **A clear page when a site can’t be opened**, that says whether you’re offline, the address is wrong or the site is down, and tries again once you’re back online. (Not on a Mac yet.)
- **Swipe to go back and forward**: with two fingers on a touchpad on Mac and Linux, or a finger on a touch screen on Windows.

### Changed
- Find in page finds a phrase that’s partly bold, a link or split over two lines of the page’s code. On very long pages with many matches it’s also much faster.
- The address bar suggests pages from all of your history, not only the last 1,000.

### Fixed
- Windows: coming back to Nook with Alt+Tab, the page didn’t get the keyboard until you clicked it, so Space didn’t pause a video. Now what had it before gets it back, the page or the field you were typing in.
- After clicking a tab, switching with Ctrl+Tab or closing one, the keyboard goes to the page you’re on now.

## 2.1.0

### New
- **“Add to Nook” for the Chrome Web Store, on Windows**: open an extension’s page in the store and press the button in the address bar. Nook says what it will be able to do, and asks before adding it.
  - Nook only gets something from the store when you click, so these don’t update by themselves. Extensions says when you last checked each one, and has a button to check for a new version.
  - Not every extension works in Nook, and Google may block or change this at any time.
- **Downloads show how far they are**: how much is here, how fast, and the time left, in the downloads bubble and on the Downloads page. Stop one with Cancel, or its ✕ in the bubble. (Not on a Mac yet.)
- **A page that crashes says so**, with a button to load it again, instead of leaving you with a dead tab. One that crashes in the background loads again when you go to it. If the toolbar crashes it comes back by itself, and on Windows so does Nook with your tabs if the whole web engine does.
- **Export bookmarks**, on the Bookmarks page: a file with your folders that other browsers can import.
- **Updates are signed**: from this version on, Nook only installs an update signed with its own key.

### Changed
- History keeps every page for as long as Settings says. Before, only the last 1,000 pages were kept, even with “Forever”. Importing from another browser brings all of its history too.

### Fixed
- Fewer sites notice the ad blocking and cover the page with “It looks like you’re using an adblock” (Pro Game Guides, for one). Shields now stops the most common of these walls before it starts, and uses EasyList’s own list against them. The lists update every four days instead of every week.
- Windows: a program (.exe or .msi) downloaded from a page kept saying “Downloading…” when it was done, and was deleted when Nook closed.
- Windows: Nook’s windows always share one taskbar button, the pinned one too. Opened by a link or restarted by an update, Nook could get a second button.
- A download the engine tries again no longer leaves a row that never finishes.

## 2.0.0

### New
- **Browser extensions, on Windows** (⋯ › Extensions). Get Dark Reader, uBlock Origin Lite, Bitwarden, SponsorBlock, Stylus or Return YouTube Dislike with one click, straight from their makers on GitHub, or add another from its .zip or .crx file. There’s no button for Google’s store: its terms don’t let other browsers fetch from it.
  - Before anything is added, Nook says what it will be able to do. The ones from GitHub update by themselves, unless the new version wants to do more than you agreed to: then it asks.
  - Each has its button in the toolbar with its pop-up. Right-click it for its options or to hide it.
  - Extensions can’t see or change Nook’s own pages, such as your passwords, history and settings, nor its toolbar, and they don’t run in private windows.
  - Without any, Nook uses as much memory as before. Each one you add takes about 30 to 75 MB.
  - What doesn’t work yet: numbers on their buttons, their items in right-click menus and their keyboard shortcuts.

### Changed
- In Settings, the menu’s highlight slides to the section you pick, like the active tab’s does.

### Fixed
- Windows: Facebook’s encrypted chats, and other sites that share a worker between tabs, could stop loading after a reload. This was back since 1.0.6.
- An open menu no longer closes by itself when Nook checks for an update.

## 1.1.2

### Changed
- **Dragging a tab out of a maximized window shows what’s behind it**: the window steps out of the way while you hold the tab, so you can drop it into another window. It’s back when you let go or press Esc. A window whose only tab you drag does this at any size, and moves to where you let go.
- Over another window’s sidebar or tabs, the tab you hold slides in among them with its icon and name, just like dragging one of that window’s own, and glides into its place when you let go. A whole group shows its name and colour.

## 1.1.1

### New
- **Several tabs at once**: Ctrl+click tabs to pick them, or Shift+click for all the ones up to there. Drag any of them and the rest come along, into a group, to another place or to another window; or right-click to pin, mute, unload, group, move or close them together. A plain click or Esc ends it. (⌘+click on a Mac)
- **Drag a whole group out**: take a group by its name and drop it outside for a window of its own, or on another window’s tabs to put it there. It keeps its name and colour, and its pages don’t load again. Its right-click menu has “Move group to new window”.
- **Full screen with F11**, or “Full screen” in the ⋯ menu: only the page, or both in split view. F11 again brings everything back.
- **Tabs you closed together come back together**: Ctrl+Shift+T, or their row under “Recently closed” in the ⋯ menu’s History and in tab search, brings back a whole group with its name and colour, or a whole window. They go back where they were. To stay light, only the first one loads right away; the others load when you open them.
- A tab’s right-click menu has “Close other tabs” and “Close tabs below” (“to the right” with tabs on top). Pinned tabs stay.

### Changed
- Closing a tab you opened from a link takes you to the next one opened from the same page, then back to that page, instead of whichever tab is beside it.
- Pinning, grouping or moving tabs from a menu slides them to their new place.
- A page from the History menu, or a bookmark, opens right next to the tab you’re on instead of at the end of the list.
- Dragging a tab out of its window moves just the tab, not a whole window. Over another window its tabs make room for it, and it joins them when you let go, not before. Let go anywhere else and it gets its own window there. Bring it back to its own list to carry on sorting, or press Esc to leave it where it was.
- Uses about 11 MB less memory. (Windows)

## 1.1.0

### New
- **Workspaces**: separate sets of tabs, for work and personal say, one shown at a time. Make one with “New workspace” in the ⋯ menu and give it a name and colour; from then on a button under the tabs switches between them. Tabs in the others keep running, each workspace has its own pinned tabs and groups, and a tab’s right-click menu can move it to another. They share cookies and logins.
- **Split view**: two tabs side by side. Right-click a tab and pick “Open in split view”, or a link and “Open link in split view”. Click a page to make it the one the toolbar is for, drag the line between them to resize, and double-click it for equal halves. The two stay together when you switch to other tabs and after a restart.
- **Reader mode**: just the article, in a clean layout that follows light and dark. When a page has one, a book button shows in the address bar; F9 works too, and Esc closes it.
- **Picture in picture**: keep a video in a small window on top while you use other tabs. The button is in the address bar while a page plays sound, and in the right-click menu of a video. (Windows)
- **Heavy tab warning**: a button appears in the toolbar when a tab in the background keeps your processor busy, or takes over 1 GB of memory. It says how much, and can unload the tab. Tabs you’re using or that play sound are left alone. You can turn it off in Settings › Performance. (Windows)
- **Drag a tab out to give it its own window**, as in Chrome: the window follows the pointer, and the page moves along as it is, without loading again. Drag it onto another window’s tabs to put it there: a line shows where it will go, also inside a group or among the pinned tabs. It works from the sidebar, the collapsed one and tabs on top, and a tab’s right-click menu has “Move to new window”.

### Changed
- The title row is gone: the window buttons sit at the end of the toolbar, so pages get 24 pixels more. (With tabs on top, they stay in the tabs’ row.)
- A link opened in a new tab goes right next to the tab it’s on, and into its group, instead of the end of the list. Several in a row keep their order. The same goes for “Duplicate tab” and searching for selected text.
- Much lighter with tabs that keep changing their title, as chats do for a new message: Nook used up to 15% of a processor core for one blinking tab, and now about 2%. It also no longer rewrites the history file at every blink.
- Opening tabs and loading pages takes less work in the toolbar, more so the more tabs you have.
- The start page shows a little sooner when Nook starts.

### Fixed
- Full screen on a video (YouTube, for one) fills the whole screen. It only filled the page’s place in the window. (Windows and Linux)
- In dark mode, plain websites that don’t set a background colour had black text on a dark page. They’re white again, as in other browsers.

## 1.0.6

### New
- **Translate a page**: right-click it, or use the new button in the address bar when a page is in another language. Links and layout stay as they are, more text is translated as you scroll, and pages you open on the same site stay translated until you pick “Show original”. It uses Google with no account; Settings › Languages has other services too, and the language to translate to: On your computer (below), DeepL (your own free key) and LibreTranslate (open source, your own server). Nothing is sent until you ask.
- **Translate on your computer**: pick “On your computer” in Settings › Languages and no page’s text leaves it. It’s Firefox’s translator, with English and 46 more languages from Mozilla. Nook downloads a language the first time you need it (20 to 70 MB each), and Settings lists the ones you have, to add more or remove them. It’s slower than the online services, and uses about 400 MB of memory while it works, given back a minute later.
- Pop-ups from websites (“This page says… OK / Cancel”, and “Leave this page?”) are frosted glass cards that fade and zoom in, like Nook’s menus, instead of plain grey boxes. If a page keeps showing them, you can tell it to stop. They no longer block the rest of Nook: other tabs and the toolbar keep working. (Windows and Linux)

### Changed
- The side menu in Settings, History, Bookmarks and Passwords is a sheet of glass, and so is the bar at the top of those pages.
- A toolbar button stays lit while its menu is open, so you can see which one it belongs to.

### Fixed
- Right-clicking a page no longer pauses its videos (Facebook’s feed did this): opening Nook’s menu looked to the page as if you had left it.
- Resting on the collapsed sidebar no longer makes it flicker before it opens: the tab names flashed, the glass changed colour, and a white or black strip could show along its edge.
- Clicking a toolbar button again closes its menu. The lock, Shields, Translate, bookmark, bookmarks, downloads, tab search and ⋯ buttons, and folders in the bookmarks bar, closed it and opened it straight away again.

## 1.0.5

### Changed
- The sidebar and toolbar are no longer separate rounded boxes: the glass is one sheet behind the whole window, with no outline, and the page sits on it.

### Fixed
- Menus, dropdowns and tab previews fade and zoom in again as they open. Since 1.0.2 the animation played before the menu was on screen, so they just popped up.
- Right-clicking something in the bookmarks list no longer closes the list: the menu opens over it. The list also stays open after you delete, sort or undo from there.

## 1.0.4

### New
- **Make Nook your default browser** in Settings › Get started, so links in other apps open in Nook. On Windows, Nook now also shows up in the list of browsers in Windows’ own settings.

### Changed
- Opening a link from another app, or starting Nook again, on Windows uses the Nook that’s already running instead of starting a second one.
- Back and Forward are greyed out when there’s no page to go to. (Not on macOS yet.)

### Fixed
- YouTube no longer stops with “Something went wrong. Please try again later” (282054944) because ads are being blocked. Nook now asks YouTube for each video without ads instead of removing them afterwards. Putting Shields down on YouTube now also turns this off.
- The address bar follows sites that switch pages without loading a new one.
- Reload turns into a stop button, and the loading bar appears, the moment you click it or open a page, instead of once the site has answered. (On Windows and Linux.)
- Stop also works while a site hasn’t answered yet, and leaves the page you were on as it was.

## 1.0.2

### New
- **Glass toolbar**: the title row (or your tabs, when they’re on top), the address row and the bookmarks bar sit on a pane of glass in the blurred colours of the page you’re on, matching the glass sidebar. Turn it off in Settings › Appearance › Glass toolbar. (Not on macOS.)

### Changed
- The bookmarks bar no longer takes up a row when you have no bookmarks. It appears with your first one.
- The bookmark button is right beside the address bar again, also in a wide window.

### Fixed
- Menus, right-click menus, suggestions, tab previews and the slide-out sidebar open as frosted glass right away, instead of showing plain for a moment and then changing.
- Going back to a tab you hadn’t used for a while no longer flashes blank on Windows: the page you’re leaving stays until the other one has drawn. The same goes for closing a tab and opening a new one.
- Windows’ list of installed apps shows Nook’s real size after an update, not the size it had when first installed.

## 1.0.1

### New
- **Choose your toolbar buttons**: right-click an empty spot in the toolbar and tick the ones you want to see. The ⋯ menu always stays.

### Changed
- Clicking a bookmark opens it in a new tab instead of replacing the page you’re on. On an empty new tab, it opens right there.
- Clicking the address bar puts the cursor where you click. Double-click it, or press Ctrl+L, to select the whole address.
- The maximize button shows a different icon while the window is maximized, so you can tell at a glance.
- A tab, tab group or bookmark stays highlighted while its menu is open, so you can see which one it's for.
- **Dragging tabs and tab groups feels alive**: the one you drag lifts up and follows the pointer, the others glide aside to make room, and it settles into place when you let go. Press Esc to put it back. In the sidebar and in horizontal tabs.
- Folders in the bookmarks panel slide open and shut instead of jumping.
- The bookmark button sits right next to Reload, instead of drifting away from it in a wide window.

### Fixed
- **Facebook chats no longer load for minutes** on Windows. After a page reload, background workers that some sites share between tabs froze, so encrypted chats kept spinning while the rest of the site worked.

## 1.0.0

### New
- **Site permissions**: click the lock in the address bar (or right-click a tab › Site permissions) to allow or block a site's location, camera, microphone, notifications, clipboard and sound, or reset them all. Changes apply right away.
- **Mute tab** and **Mute site** in a tab's right-click menu. A muted site stays muted after a restart.
- **Horizontal tabs**: keep your tabs in a row at the top of the window instead of the sidebar. Switch in Settings › Appearance › Tab layout, or from a tab's right-click menu.
- **Bookmark folders in a tree**, like Chrome's, on the Bookmarks page (Ctrl+Shift+O): folders inside folders, drag bookmarks and folders where you want them, make, rename, sort and delete them, edit a bookmark's address, and undo your last change. Folders stay when they're empty.
- **Bookmarks bar**, like Chrome's, under the address bar: your bookmarks and folders one click away. Drag to arrange them, right-click to edit, delete or undo. Show it always, only on new tabs, or never in Settings › Appearance › Bookmarks bar, or press Ctrl+Shift+B.
- **Bookmarks show their site's icon**, kept with the bookmark: importing bookmarks brings their icons along, and the rest get theirs the first time you visit the site.
- **Bookmarks panel**: a button at the right of the toolbar opens all your bookmarks as a folder tree with a search box.
- **A speaker on tabs that play sound**. It stays for 3 seconds after the last sound, so you can see which tab a notification came from. Click it to mute or unmute the tab.

### Privacy
- macOS: websites now have to ask before using your camera or microphone. Before, every site was allowed once Nook itself was.

### Improved
- Menus, tab search, address suggestions and tab hover cards are real frosted glass: the page behind them shows through, blurred, and the tint adapts so text stays readable.
- The bookmark button moved to the left of the address bar, as in Brave, with a bookmark icon instead of a star.
- **The active tab's highlight slides** to the tab you switch to, and in the sidebar its accent line is now on the left. Turn the sliding off in Settings › Appearance › Tabs.
- **Glass sidebar**: the sidebar takes on the blurred colours of the page you're on, and is see-through when it slides out over the page. Turn it off in Settings › Appearance › Glass sidebar. (Windows and Linux)
- macOS: Settings › Appearance has the Tab layout choice too.
- The sidebar button is highlighted while the sidebar is expanded.
- Linux: Nook remembers your answer when a site asks for a permission, instead of asking every time.
- A tab's right-click menu opens right next to the tab, instead of leaving a gap.

### Fixed
- Windows' list of installed apps shows Nook's current version after an update, not the one you first installed.
- YouTube, and other sites with the same strict security rules, have rounded page corners like the rest, and Find in page (Ctrl+F) counts and scrolls to matches there.
- Windows: a page's corners are round from the start, instead of square until it has loaded.
- Hovering a tab shows its picture again after you switch tabs with the keyboard, tab search or several clicks in a row. Before, many tabs were left without one.
- A new tab left before it finished loading no longer shows a loading spinner forever.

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
