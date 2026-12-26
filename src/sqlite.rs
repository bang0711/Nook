//! Just enough of SQLite's file format (sqlite.org/fileformat.html) to read whole tables out of other
//! browsers' databases for importing: Chromium's History, Firefox's places.sqlite. A library would add
//! about 1 MB to Nook. Read-only table scans, with the write-ahead log (Firefox keeps one) applied.
// shortcut: WAL frame checksums aren't verified (salts are), so a log torn mid-write could slip in a bad
// page; fine for a one-off import from a copy, not for anything that writes.
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

impl Val {
    pub fn int(&self) -> i64 {
        match self {
            Val::Int(n) => *n,
            Val::Real(f) => *f as i64,
            _ => 0,
        }
    }

    pub fn text(&self) -> &str {
        match self {
            Val::Text(s) => s,
            _ => "",
        }
    }
}

pub struct Table {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Val>>,
}

impl Table {
    /// Column `name` of every row (Null where a row predates the column).
    pub fn col(&self, name: &str) -> impl Fn(&[Val]) -> &Val + '_ {
        let i = self.columns.iter().position(|c| c.eq_ignore_ascii_case(name));
        move |row| i.and_then(|i| row.get(i)).unwrap_or(&Val::Null)
    }
}

pub struct Db {
    data: Vec<u8>,
    wal: Vec<u8>,
    /// Page number → offset in `wal` of its newest committed copy.
    wal_pages: HashMap<u32, usize>,
    page_size: usize,
    usable: usize,
}

impl Db {
    /// Reads the database at `path` and its `-wal` file, if any. Works while the browser has it open.
    pub fn open(path: &Path) -> Option<Db> {
        let data = std::fs::read(path).ok()?;
        let mut wal_path = path.as_os_str().to_owned();
        wal_path.push("-wal");
        Db::parse(data, std::fs::read(wal_path).unwrap_or_default())
    }

    pub fn parse(data: Vec<u8>, wal: Vec<u8>) -> Option<Db> {
        if !data.starts_with(b"SQLite format 3\0") {
            return None;
        }
        let page_size = match u16::from_be_bytes([data[16], data[17]]) {
            1 => 65536,
            n => n as usize,
        };
        let usable = page_size.checked_sub(*data.get(20)? as usize)?;
        if page_size < 512 || usable < 480 {
            return None;
        }
        let mut db = Db { data, wal, wal_pages: HashMap::new(), page_size, usable };
        db.read_wal();
        Some(db)
    }

    /// Indexes the log's committed frames: a frame counts once a later (or its own) commit frame closes it.
    fn read_wal(&mut self) {
        let w = &self.wal;
        let be = |at: usize| w.get(at..at + 4).map(|b| u32::from_be_bytes(b.try_into().unwrap()));
        if w.len() < 32 || !matches!(be(0), Some(0x377f_0682 | 0x377f_0683)) || be(8) != Some(self.page_size as u32) {
            return;
        }
        let salts = &w[16..24];
        let mut pending = Vec::new();
        let mut at = 32;
        while at + 24 + self.page_size <= w.len() && &w[at + 8..at + 16] == salts {
            pending.push((be(at).unwrap_or(0), at + 24));
            if be(at + 4).unwrap_or(0) != 0 {
                self.wal_pages.extend(pending.drain(..));
            }
            at += 24 + self.page_size;
        }
    }

    /// Page `n` (from 1), newest copy.
    fn page(&self, n: u32) -> Option<&[u8]> {
        match self.wal_pages.get(&n) {
            Some(&at) => self.wal.get(at..at + self.page_size),
            None => {
                let start = (n as usize).checked_sub(1)? * self.page_size;
                self.data.get(start..start + self.page_size)
            }
        }
    }

    /// Every row of table `name`, with its column names (from its CREATE TABLE statement).
    pub fn table(&self, name: &str) -> Option<Table> {
        let mut master = Vec::new();
        self.scan(1, &mut master, 0)?;
        let (root, sql) = master.iter().find_map(|(_, rec)| {
            let rec = self.record(rec)?;
            if rec.first()?.text() != "table" || !rec.get(1)?.text().eq_ignore_ascii_case(name) {
                return None;
            }
            Some((rec.get(3)?.int(), rec.get(4)?.text().to_string()))
        })?;
        let (mut columns, mut rowid_col) = columns(&sql);
        // A WITHOUT ROWID table is stored as an index: its primary key's columns come first.
        let upper = sql.to_ascii_uppercase();
        if upper.trim_end().ends_with("WITHOUT ROWID") {
            rowid_col = None;
            let key = upper.find("PRIMARY KEY").and_then(|at| sql[at..].find('(').map(|p| at + p + 1)).and_then(|a| sql[a..].find(')').map(|b| &sql[a..a + b])).unwrap_or("");
            let key: Vec<String> = key.split(',').map(|k| k.trim().trim_matches(|c| matches!(c, '"' | '`' | '[' | ']')).to_string()).collect();
            let (mut first, rest): (Vec<_>, Vec<_>) = columns.into_iter().partition(|c| key.iter().any(|k| k.eq_ignore_ascii_case(c)));
            first.sort_by_key(|c| key.iter().position(|k| k.eq_ignore_ascii_case(c)));
            columns = [first, rest].concat();
        }
        let mut cells = Vec::new();
        self.scan(u32::try_from(root).ok()?, &mut cells, 0)?;
        let rows = cells
            .iter()
            .filter_map(|(rowid, payload)| {
                let mut row = self.record(payload)?;
                // An INTEGER PRIMARY KEY column is stored as NULL: its value is the row id.
                if let Some(i) = rowid_col.filter(|&i| row.get(i).is_none_or(|v| *v == Val::Null)) {
                    row.resize(row.len().max(i + 1), Val::Null);
                    row[i] = Val::Int(*rowid);
                }
                Some(row)
            })
            .collect();
        Some(Table { columns, rows })
    }

    /// Collects the (row id, payload) of every cell in the b-tree rooted at page `n`: a table's, or a WITHOUT
    /// ROWID table's (an index, row id 0, rows in interior pages too).
    fn scan(&self, n: u32, out: &mut Vec<(i64, Vec<u8>)>, depth: u32) -> Option<()> {
        if depth > 20 {
            return None; // a loop in a damaged file
        }
        let page = self.page(n)?;
        let h = if n == 1 { 100 } else { 0 };
        let kind = *page.get(h)?;
        let cells = u16::from_be_bytes([*page.get(h + 3)?, *page.get(h + 4)?]) as usize;
        let interior = matches!(kind, 0x02 | 0x05);
        let header = if interior { 12 } else { 8 };
        let child = |at: usize| Some(u32::from_be_bytes(page.get(at..at + 4)?.try_into().ok()?));
        for c in 0..cells {
            let p = h + header + 2 * c;
            let at = u16::from_be_bytes([*page.get(p)?, *page.get(p + 1)?]) as usize;
            match kind {
                0x05 => self.scan(child(at)?, out, depth + 1)?,
                0x0d => out.push(self.cell(page, at, true)?),
                0x02 => {
                    self.scan(child(at)?, out, depth + 1)?;
                    out.push(self.cell(page, at + 4, false)?);
                }
                0x0a => out.push(self.cell(page, at, false)?),
                _ => return None,
            }
        }
        if interior {
            self.scan(u32::from_be_bytes(page.get(h + 8..h + 12)?.try_into().ok()?), out, depth + 1)?;
        }
        Some(())
    }

    /// A cell's (row id, payload), following its overflow pages.
    fn cell(&self, page: &[u8], at: usize, table: bool) -> Option<(i64, Vec<u8>)> {
        let (size, a) = varint(page, at)?;
        let (rowid, b) = if table { varint(page, at + a)? } else { (0, 0) };
        let start = at + a + b;
        let size = usize::try_from(size).ok()?;
        let u = self.usable;
        let max_local = if table { u - 35 } else { (u - 12) * 64 / 255 - 23 };
        let local = if size <= max_local {
            size
        } else {
            let min = (u - 12) * 32 / 255 - 23;
            let k = min + (size - min) % (u - 4);
            if k <= max_local { k } else { min }
        };
        let mut payload = page.get(start..start + local)?.to_vec();
        if local < size {
            let mut next = u32::from_be_bytes(page.get(start + local..start + local + 4)?.try_into().ok()?);
            let mut hops = 0;
            while payload.len() < size && next != 0 && hops < 1_000_000 {
                let over = self.page(next)?;
                let take = (size - payload.len()).min(u - 4);
                payload.extend_from_slice(over.get(4..4 + take)?);
                next = u32::from_be_bytes(over[..4].try_into().ok()?);
                hops += 1;
            }
        }
        (payload.len() == size).then_some((rowid as i64, payload))
    }

    fn record(&self, payload: &[u8]) -> Option<Vec<Val>> {
        let (header_len, mut at) = varint(payload, 0)?;
        let mut body = usize::try_from(header_len).ok()?;
        let mut row = Vec::new();
        while at < header_len as usize {
            let (kind, n) = varint(payload, at)?;
            at += n;
            let int = |len: usize| -> Option<i64> {
                let bytes = payload.get(body..body + len)?;
                let first = if bytes.first().is_some_and(|b| b & 0x80 != 0) { -1i64 } else { 0 };
                Some(bytes.iter().fold(first, |acc, &b| (acc << 8) | b as i64))
            };
            let (val, len) = match kind {
                0 => (Val::Null, 0),
                1..=4 => (Val::Int(int(kind as usize)?), kind as usize),
                5 => (Val::Int(int(6)?), 6),
                6 => (Val::Int(int(8)?), 8),
                7 => (Val::Real(f64::from_bits(int(8)? as u64)), 8),
                8 => (Val::Int(0), 0),
                9 => (Val::Int(1), 0),
                10 | 11 => return None,
                k => {
                    let len = ((k - 12) / 2) as usize;
                    let bytes = payload.get(body..body + len)?;
                    if k % 2 == 1 { (Val::Text(String::from_utf8_lossy(bytes).into_owned()), len) } else { (Val::Blob(bytes.to_vec()), len) }
                }
            };
            row.push(val);
            body += len;
        }
        Some(row)
    }
}

/// SQLite's variable-length integer at `at`: (value, bytes used).
fn varint(b: &[u8], at: usize) -> Option<(u64, usize)> {
    let mut v = 0u64;
    for i in 0..9 {
        let byte = *b.get(at + i)?;
        if i == 8 {
            return Some(((v << 8) | byte as u64, 9));
        }
        v = (v << 7) | (byte & 0x7f) as u64;
        if byte & 0x80 == 0 {
            return Some((v, i + 1));
        }
    }
    None
}

/// The column names in a CREATE TABLE statement, and which one is the INTEGER PRIMARY KEY (the row id).
fn columns(sql: &str) -> (Vec<String>, Option<usize>) {
    let inner = sql.find('(').zip(sql.rfind(')')).map_or("", |(a, b)| &sql[a + 1..b]);
    let (mut parts, mut depth, mut start) = (Vec::new(), 0, 0);
    for (i, c) in inner.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&inner[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&inner[start..]);
    let mut names = Vec::new();
    let mut rowid = None;
    for part in parts {
        let part = part.trim();
        let first = part.split(|c: char| c.is_whitespace() || c == '(').next().unwrap_or("");
        if ["PRIMARY", "UNIQUE", "CHECK", "FOREIGN", "CONSTRAINT"].iter().any(|k| first.eq_ignore_ascii_case(k)) {
            continue;
        }
        let upper = part.to_ascii_uppercase();
        if upper.split_whitespace().collect::<Vec<_>>().windows(3).any(|w| w == ["INTEGER", "PRIMARY", "KEY"]) {
            rowid = Some(names.len());
        }
        names.push(first.trim_matches(|c| matches!(c, '"' | '`' | '[' | ']' | '\'')).to_string());
    }
    (names, rowid)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made by src/testdata/make-sqlite.py: 1 KB pages, so many of them and overflow pages, a column added
    /// later, and the newest changes still in the write-ahead log.
    #[test]
    fn reads_tables() {
        let db = Db::parse(include_bytes!("testdata/places.sqlite").to_vec(), include_bytes!("testdata/places.sqlite-wal").to_vec()).unwrap();
        let t = db.table("moz_places").unwrap();
        assert_eq!(t.columns, ["id", "url", "title", "visit_count", "last_visit_date", "added"]);
        let (id, url, title, visits, added) = (t.col("id"), t.col("url"), t.col("title"), t.col("visit_count"), t.col("added"));
        assert_eq!(t.rows.len(), 401);
        let first = &t.rows[0];
        assert_eq!((id(first).int(), url(first).text(), visits(first).int()), (1, "https://example.com/0", 0));
        assert_eq!(*added(first), Val::Null); // before the column was added
        let long = t.rows.iter().find(|r| id(r).int() == 7).unwrap();
        assert_eq!(title(long).text(), "x".repeat(5000)); // spills onto overflow pages
        let neg = t.rows.iter().find(|r| id(r).int() == 3).unwrap();
        assert_eq!(visits(neg).int(), -123456789012);
        // Only in the log:
        let late = t.rows.iter().find(|r| id(r).int() == 401).unwrap();
        assert_eq!((url(late).text(), added(late).int()), ("https://late.example/", 1));
        let renamed = t.rows.iter().find(|r| id(r).int() == 2).unwrap();
        assert_eq!(title(renamed).text(), "renamed in the log");
        assert!(db.table("nope").is_none());
        let pairs = db.table("pairs").unwrap();
        assert_eq!(pairs.columns, ["c", "a", "b"]);
        assert_eq!(pairs.rows.len(), 300);
        let (a, b, c) = (pairs.col("a"), pairs.col("b"), pairs.col("c"));
        assert!(pairs.rows.iter().all(|r| c(r).int() == a(r).int() % 10 && (b(r).text() == format!("b{}", a(r).int()) || a(r).int() == 5)));
        assert_eq!(b(pairs.rows.iter().find(|r| a(r).int() == 5).unwrap()).text(), "y".repeat(600)); // overflows
        // Without the log, the last commits are missing.
        let old = Db::parse(include_bytes!("testdata/places.sqlite").to_vec(), Vec::new()).unwrap().table("moz_places").unwrap();
        assert_eq!(old.rows.len(), 400);
        assert!(Db::parse(b"not a database".repeat(100), Vec::new()).is_none());
    }

    #[test]
    fn column_names() {
        let (names, rowid) = columns(r#"CREATE TABLE urls(id INTEGER PRIMARY KEY AUTOINCREMENT,url LONGVARCHAR,"title" TEXT DEFAULT (''), n INT, UNIQUE(url, n))"#);
        assert_eq!((names, rowid), (vec!["id".into(), "url".into(), "title".into(), "n".into()], Some(0)));
        assert_eq!(varint(&[0x81, 0x00], 0), Some((128, 2)));
    }
}
