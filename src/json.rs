//! `json!`, for all of Nook: what serde_json's does, in less code. Theirs writes out the whole of each insert and each value's
//! making where it's used, and Nook has hundreds; here they're calls. (In main.rs, before the modules, so they all see it.)
use serde_json::{Map, Value};

#[inline(never)]
pub(crate) fn value(v: &(impl serde_core::Serialize + ?Sized)) -> Value {
    serde_json::to_value(v).unwrap_or_default()
}

#[inline(never)]
pub(crate) fn put(map: &mut Map<String, Value>, key: &str, value: Value) {
    map.insert(key.into(), value);
}

macro_rules! json {
    (@list $list:ident) => {};
    (@list $list:ident [$($v:tt)*] $(, $($rest:tt)*)?) => { $list.push(json!([$($v)*])); $(json!(@list $list $($rest)*);)? };
    (@list $list:ident {$($v:tt)*} $(, $($rest:tt)*)?) => { $list.push(json!({$($v)*})); $(json!(@list $list $($rest)*);)? };
    (@list $list:ident null $(, $($rest:tt)*)?) => { $list.push(json!(null)); $(json!(@list $list $($rest)*);)? };
    (@list $list:ident $v:expr $(, $($rest:tt)*)?) => { $list.push(json!($v)); $(json!(@list $list $($rest)*);)? };
    (@map $map:ident) => {};
    (@map $map:ident $key:tt : [$($v:tt)*] $(, $($rest:tt)*)?) => { crate::json::put(&mut $map, $key, json!([$($v)*])); $(json!(@map $map $($rest)*);)? };
    (@map $map:ident $key:tt : {$($v:tt)*} $(, $($rest:tt)*)?) => { crate::json::put(&mut $map, $key, json!({$($v)*})); $(json!(@map $map $($rest)*);)? };
    (@map $map:ident $key:tt : null $(, $($rest:tt)*)?) => { crate::json::put(&mut $map, $key, json!(null)); $(json!(@map $map $($rest)*);)? };
    (@map $map:ident $key:tt : $v:expr $(, $($rest:tt)*)?) => { crate::json::put(&mut $map, $key, json!($v)); $(json!(@map $map $($rest)*);)? };
    (null) => { serde_json::Value::Null };
    ([]) => { serde_json::Value::Array(Vec::new()) };
    ([$($v:tt)+]) => {{ let mut list = Vec::new(); json!(@list list $($v)+); serde_json::Value::Array(list) }};
    ({}) => { serde_json::Value::Object(serde_json::Map::new()) };
    ({$($v:tt)+}) => {{ let mut map = serde_json::Map::new(); json!(@map map $($v)+); serde_json::Value::Object(map) }};
    ($v:expr) => { crate::json::value(&$v) };
}

#[cfg(test)]
mod tests {
    #[test]
    fn same_as_serde_jsons() {
        let (name, list, none) = ("x", vec![1, 2], None::<u32>);
        let ours = json!({ "a": 1 + 1, "b": [name, { "c": null, "d": [] }, [true], null], "e": list, "f": none, "g": {}, "h": if name == "x" { "y" } else { "z" }, });
        let theirs = serde_json::json!({ "a": 1 + 1, "b": [name, { "c": null, "d": [] }, [true], null], "e": list, "f": none, "g": {}, "h": if name == "x" { "y" } else { "z" }, });
        assert_eq!(ours, theirs);
        assert_eq!((json!(name), json!([])), (serde_json::json!(name), serde_json::json!([])));
    }
}
