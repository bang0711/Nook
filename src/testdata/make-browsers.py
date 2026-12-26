# Makes the tiny Chromium and Firefox profiles src/import.rs's tests read. Run from this folder.
import json, os, shutil, sqlite3

PNG = b"\x89PNG\r\n\x1a\n" + b"\0" * 40
def chrome_time(unix): return (unix + 11644473600) * 1_000_000

def db(path, script, rows):
    if os.path.exists(path): os.remove(path)
    c = sqlite3.connect(path)
    c.execute("PRAGMA page_size=1024")
    c.executescript(script)
    for sql, values in rows: c.executemany(sql, values)
    c.commit(); c.close()

shutil.rmtree("chromium", ignore_errors=True); shutil.rmtree("firefox", ignore_errors=True)
os.makedirs("chromium/Profile 1"); os.makedirs("chromium/Default")
json.dump({"profile": {"last_used": "Profile 1"}}, open("chromium/Local State", "w"))
db("chromium/Profile 1/History",
   "CREATE TABLE urls(id INTEGER PRIMARY KEY AUTOINCREMENT,url LONGVARCHAR,title LONGVARCHAR,visit_count INTEGER DEFAULT 0 NOT NULL,typed_count INTEGER DEFAULT 0 NOT NULL,last_visit_time INTEGER NOT NULL,hidden INTEGER DEFAULT 0 NOT NULL);",
   [("INSERT INTO urls (url, title, visit_count, last_visit_time, hidden) VALUES (?,?,?,?,?)", [
       ("https://news.example/a", "A", 3, chrome_time(1_699_999_000), 0),
       ("https://news.example/b", "B", 4, chrome_time(1_700_000_000), 0),
       ("http://old.example/", "Old", 1, chrome_time(1_600_000_000), 0),
       ("https://hidden.example/", "Hidden", 9, chrome_time(1_700_000_500), 1),
       ("chrome://settings/", "Settings", 9, chrome_time(1_700_000_600), 0),
       ("https://never.example/", "Never", 0, 0, 0)])])
db("chromium/Profile 1/Favicons",
   "CREATE TABLE icon_mapping(id INTEGER PRIMARY KEY,page_url LONGVARCHAR NOT NULL,icon_id INTEGER,page_url_type INTEGER DEFAULT 0);"
   "CREATE TABLE favicon_bitmaps(id INTEGER PRIMARY KEY,icon_id INTEGER NOT NULL,last_updated INTEGER DEFAULT 0,image_data BLOB,width INTEGER DEFAULT 0,height INTEGER DEFAULT 0,last_requested INTEGER NOT NULL DEFAULT 0);",
   [("INSERT INTO icon_mapping (page_url, icon_id) VALUES (?,?)", [("https://news.example/a", 1), ("https://news.example/", 2)]),
    ("INSERT INTO favicon_bitmaps (icon_id, image_data, width, height) VALUES (?,?,?,?)", [(1, b"GIF89a", 32, 32), (2, PNG, 16, 16), (2, PNG + b"32", 32, 32)])])
json.dump({"roots": {
    "bookmark_bar": {"name": "Bookmarks bar", "type": "folder", "children": [
        {"type": "url", "name": "News", "url": "https://news.example/", "date_added": str(chrome_time(1_690_000_000))},
        {"type": "folder", "name": "Work/Play", "children": [
            {"type": "url", "name": "Docs", "url": "https://docs.example/", "date_added": "0"},
            {"type": "url", "name": "JS", "url": "javascript:alert(1)"}]}]},
    "other": {"type": "folder", "children": [{"type": "url", "name": "Later", "url": "https://later.example/"}]},
    "synced": {"type": "folder", "children": []}}}, open("chromium/Profile 1/Bookmarks", "w"))

profile = "firefox/Profiles/abc.default-release"
os.makedirs(profile); os.makedirs("firefox/Profiles/zzz.other")
open("firefox/profiles.ini", "w").write("[Profile1]\nName=other\nIsRelative=1\nPath=Profiles/zzz.other\nDefault=1\n\n"
    "[Profile0]\nName=default-release\nIsRelative=1\nPath=Profiles/abc.default-release\n\n"
    "[Install308046B0AF4A39CB]\nDefault=Profiles/abc.default-release\nLocked=1\n")
db(profile + "/places.sqlite",
   "CREATE TABLE moz_places (id INTEGER PRIMARY KEY, url LONGVARCHAR, title LONGVARCHAR, rev_host LONGVARCHAR, visit_count INTEGER DEFAULT 0, hidden INTEGER DEFAULT 0 NOT NULL, typed INTEGER DEFAULT 0 NOT NULL, frecency INTEGER DEFAULT -1 NOT NULL, last_visit_date INTEGER , guid TEXT, foreign_count INTEGER DEFAULT 0 NOT NULL, url_hash INTEGER DEFAULT 0 NOT NULL, description TEXT, preview_image_url TEXT, site_name TEXT, origin_id INTEGER REFERENCES moz_origins(id), recalc_frecency INTEGER NOT NULL DEFAULT 0, alt_frecency INTEGER, recalc_alt_frecency INTEGER NOT NULL DEFAULT 0);"
   "CREATE TABLE moz_bookmarks (id INTEGER PRIMARY KEY, type INTEGER, fk INTEGER DEFAULT NULL, parent INTEGER, position INTEGER, title LONGVARCHAR, keyword_id INTEGER, folder_type TEXT, dateAdded INTEGER, lastModified INTEGER, guid TEXT, syncStatus INTEGER NOT NULL DEFAULT 0, syncChangeCounter INTEGER NOT NULL DEFAULT 1);",
   [("INSERT INTO moz_places (id, url, title, visit_count, hidden, last_visit_date) VALUES (?,?,?,?,?,?)", [
       (1, "https://mozilla.example/", "Mozilla", 2, 0, 1_700_000_000_000_000),
       (2, "https://mozilla.example/b", "B", 3, 0, 1_700_000_100_000_000),
       (3, "https://unvisited.example/", "Unvisited", 0, 0, None),
       (4, "place:sort=8&maxResults=10", "", 0, 1, None)]),
    ("INSERT INTO moz_bookmarks (id, type, fk, parent, position, title, dateAdded, guid) VALUES (?,?,?,?,?,?,?,?)", [
       (1, 2, None, 0, 0, "", 0, "root________"), (2, 2, None, 1, 0, "menu", 0, "menu________"),
       (3, 2, None, 1, 1, "toolbar", 0, "toolbar_____"), (4, 2, None, 1, 2, "tags", 0, "tags________"),
       (5, 2, None, 1, 3, "unfiled", 0, "unfiled_____"), (6, 2, None, 1, 4, "mobile", 0, "mobile______"),
       (7, 1, 1, 3, 0, "Mozilla", 1_690_000_000_000_000, "a"), (8, 2, None, 3, 1, "Reading", 0, "b"),
       (9, 1, 2, 8, 0, "B", 0, "c"), (10, 1, 3, 2, 0, "Unvisited", 0, "d"),
       (11, 2, None, 4, 0, "rust", 0, "e"), (12, 1, 1, 11, 0, None, 0, "f"), (13, 1, 4, 3, 2, "Query", 0, "g")])])
db(profile + "/favicons.sqlite",
   "CREATE TABLE moz_icons (id INTEGER PRIMARY KEY, icon_url TEXT NOT NULL, fixed_icon_url_hash INTEGER NOT NULL, width INTEGER NOT NULL DEFAULT 0, root INTEGER NOT NULL DEFAULT 0, color INTEGER, expire_ms INTEGER NOT NULL DEFAULT 0, flags INTEGER NOT NULL DEFAULT 0, data BLOB);"
   "CREATE TABLE moz_pages_w_icons (id INTEGER PRIMARY KEY, page_url TEXT NOT NULL, page_url_hash INTEGER NOT NULL);"
   "CREATE TABLE moz_icons_to_pages (page_id INTEGER NOT NULL, icon_id INTEGER NOT NULL, expire_ms INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (page_id, icon_id), FOREIGN KEY (page_id) REFERENCES moz_pages_w_icons ON DELETE CASCADE, FOREIGN KEY (icon_id) REFERENCES moz_icons ON DELETE CASCADE) WITHOUT ROWID;",
   [("INSERT INTO moz_icons (id, icon_url, fixed_icon_url_hash, width, data) VALUES (?,?,?,?,?)", [(1, "https://mozilla.example/favicon.ico", 0, 32, PNG)]),
    ("INSERT INTO moz_pages_w_icons (id, page_url, page_url_hash) VALUES (?,?,?)", [(1, "https://mozilla.example/", 0)]),
    ("INSERT INTO moz_icons_to_pages (page_id, icon_id) VALUES (?,?)", [(1, 1)])])
