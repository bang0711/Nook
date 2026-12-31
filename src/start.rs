//! The start page as you arranged it, in start.json: { pins: [{ url, name }], background, most }. The sites you pinned come
//! first, in your order; then, with `most`, the ones you visit most (sites.json).

use crate::{shields, store};
use serde_json::{Value, json};
use std::{path::Path, sync::OnceLock};

/// Tiles without pins; with more pins than this, all of those.
const TILES: usize = 8;
const MAX_PINS: usize = 24;
/// Backgrounds newtab.css draws, and your own picture.
const BACKGROUNDS: &[&str] = &["nook", "plain", "ocean", "forest", "sunset", "night", "picture"];
/// newtab.js makes the picture smaller than this.
const MAX_PICTURE: usize = 8 << 20;

/// What was saved or sent, with only what belongs there.
pub fn read(v: &Value) -> Value {
    let mut pins: Vec<Value> = Vec::new();
    for p in v["pins"].as_array().into_iter().flatten() {
        let (url, name) = (p["url"].as_str().unwrap_or(""), p["name"].as_str().unwrap_or(""));
        if store::origin(url).is_some() && url.len() <= 2000 && !url.contains(char::is_whitespace) && !pins.iter().any(|x| x["url"] == url) && pins.len() < MAX_PINS {
            pins.push(json!({ "url": url, "name": name.trim().chars().take(60).collect::<String>() }));
        }
    }
    let background = v["background"].as_str().filter(|b| BACKGROUNDS.contains(b)).unwrap_or(BACKGROUNDS[0]);
    json!({ "pins": pins, "background": background, "most": v["most"].as_bool().unwrap_or(true) })
}

/// The tiles: { url, name, icon, pinned }. A visited site whose address is pinned isn't there twice.
pub fn tiles(start: &Value, sites: &[Value]) -> Vec<Value> {
    let icon = |url: &str| store::origin(url).and_then(|o| sites.iter().find(|s| s["url"] == o.as_str())).map_or(Value::Null, |s| s["icon"].clone());
    let mut tiles: Vec<Value> = start["pins"].as_array().into_iter().flatten().map(|p| json!({ "url": p["url"], "name": p["name"], "icon": icon(p["url"].as_str().unwrap_or("")), "pinned": true })).collect();
    if start["most"] == true {
        let same = |a: &Value, b: &Value| a.as_str().map(|u| u.trim_end_matches('/')) == b.as_str().map(|u| u.trim_end_matches('/'));
        let more: Vec<_> = sites.iter().filter(|s| !tiles.iter().any(|t| same(&t["url"], &s["url"]))).take(TILES.saturating_sub(tiles.len())).cloned().collect();
        tiles.extend(more);
    }
    tiles
}

/// The word in your picture's address, nook://newtab/picture?<word>-<when it was saved>: a website could ask for it too, so
/// it has to know a word only Nook does.
fn word() -> &'static str {
    static WORD: OnceLock<String> = OnceLock::new();
    WORD.get_or_init(|| format!("{:x}-", shields::random()))
}

/// What comes after the ? in its address, if there is a picture.
pub fn picture() -> Option<String> {
    let saved = std::fs::metadata(store::file("start.jpg")?).ok()?.modified().ok()?;
    Some(format!("{}{}", word(), saved.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis())))
}

/// Whether `uri` is its address: Some(false) without the word.
pub fn is_picture(uri: &str) -> Option<bool> {
    uri.strip_prefix("nook://newtab/picture").map(|rest| rest.strip_prefix('?').is_some_and(|r| r.starts_with(word())))
}

/// Your picture, sent by newtab.js as a data: URL: a JPEG.
pub fn save_picture(path: &Path, data: &str) -> bool {
    let bytes = data.strip_prefix("data:image/jpeg;base64,").filter(|b| b.len() <= MAX_PICTURE * 4 / 3).and_then(store::unbase64);
    match bytes.filter(|b| b.starts_with(&[0xff, 0xd8, 0xff])) {
        Some(bytes) => path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(path, bytes)).inspect_err(|e| eprintln!("nook: could not save the picture: {e}")).is_ok(),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_belongs_on_it() {
        let v = read(&json!({ "pins": [{ "url": "https://a.com/x", "name": " A " }, { "url": "javascript:1" }, { "url": "https://a.com/x" }, 3], "background": "evil" }));
        assert_eq!(v, json!({ "pins": [{ "url": "https://a.com/x", "name": "A" }], "background": "nook", "most": true }));
    }

    #[test]
    fn pins_come_first_and_once() {
        let sites: Vec<Value> = (0..12).map(|i| json!({ "url": format!("https://{i}.com/"), "icon": format!("i{i}") })).collect();
        let start = |pins: Value, most| read(&json!({ "pins": pins, "most": most }));
        let urls = |t: &[Value]| t.iter().map(|t| t["url"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let t = tiles(&start(json!([{ "url": "https://3.com" }, { "url": "https://new.org/a" }]), true), &sites);
        assert_eq!((t.len(), &urls(&t)[..4]), (8, &["https://3.com", "https://new.org/a", "https://0.com/", "https://1.com/"].map(String::from)[..]));
        assert_eq!((&t[0]["icon"], &t[1]["icon"], t.iter().filter(|t| t["pinned"] == true).count()), (&json!("i3"), &Value::Null, 2));
        assert_eq!(urls(&t).iter().filter(|u| u.contains("3.com")).count(), 1);
        assert_eq!(tiles(&start(json!([{ "url": "https://3.com" }]), false), &sites).len(), 1);
    }

    #[test]
    fn only_nook_knows_the_pictures_address() {
        let guess = |rest: &str| is_picture(&format!("nook://newtab/picture{rest}"));
        assert_eq!((guess(""), guess("?1"), guess(&format!("?{}5", word())), is_picture("nook://newtab/")), (Some(false), Some(false), Some(true), None));
    }

    #[test]
    fn a_picture_is_a_jpeg() {
        let path = std::env::temp_dir().join(format!("nook-start-{}.jpg", std::process::id()));
        let jpeg = [0xff, 0xd8, 0xff, 0xe0, 1, 2, 3];
        assert!(save_picture(&path, &format!("data:image/jpeg;base64,{}", store::base64(&jpeg))));
        assert_eq!(std::fs::read(&path).unwrap(), jpeg);
        assert!(!save_picture(&path, "data:image/jpeg;base64,aGVsbG8=") && !save_picture(&path, "data:text/html;base64,/9j/"));
        std::fs::remove_file(&path).unwrap();
    }
}
