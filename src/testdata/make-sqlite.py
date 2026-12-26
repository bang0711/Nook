# Makes places.sqlite(-wal) for src/sqlite.rs's test. Run from this folder: python3 make-sqlite.py
import os, shutil, sqlite3, tempfile

tmp = tempfile.mkdtemp()
path = os.path.join(tmp, "places.sqlite")
db = sqlite3.connect(path)
db.execute("PRAGMA page_size=1024")
db.execute("PRAGMA journal_mode=WAL")
db.execute("PRAGMA wal_autocheckpoint=0")
db.execute("CREATE TABLE moz_places (id INTEGER PRIMARY KEY, url LONGVARCHAR, title LONGVARCHAR, visit_count INTEGER DEFAULT 0, last_visit_date INTEGER)")
for i in range(400):
    db.execute("INSERT INTO moz_places (url, title, visit_count, last_visit_date) VALUES (?, ?, ?, ?)",
               (f"https://example.com/{i}", "x" * 5000 if i == 6 else f"Page {i}", -123456789012 if i == 2 else i % 7 * i, 1700000000000000 + i))
# Stored as an index b-tree, primary key columns first; enough rows for interior pages, which hold rows too.
db.execute("CREATE TABLE pairs (a INTEGER NOT NULL, b TEXT, c INTEGER NOT NULL, PRIMARY KEY (c, a)) WITHOUT ROWID")
for i in range(300):
    db.execute("INSERT INTO pairs VALUES (?, ?, ?)", (i, "y" * 600 if i == 5 else f"b{i}", i % 10))
db.commit()
db.execute("PRAGMA wal_checkpoint(TRUNCATE)")
db.execute("ALTER TABLE moz_places ADD COLUMN added INTEGER")
db.execute("INSERT INTO moz_places (url, title, added) VALUES ('https://late.example/', 'Late', 1)")
db.execute("UPDATE moz_places SET title = 'renamed in the log' WHERE id = 2")
db.commit()
db.execute("INSERT INTO moz_places (url) VALUES ('https://uncommitted.example/')")  # never committed: not in the copy
here = os.path.dirname(os.path.abspath(__file__))
shutil.copy(path, os.path.join(here, "places.sqlite"))
shutil.copy(path + "-wal", os.path.join(here, "places.sqlite-wal"))
db.close()
shutil.rmtree(tmp)
