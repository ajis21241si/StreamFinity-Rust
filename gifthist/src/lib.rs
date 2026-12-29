//! Port gifthist.js: riwayat gift TikTok + YouTube (maks. 2000 baris).
use serde_json::{json, Value};
use std::{collections::HashSet, fs, path::PathBuf, sync::{Arc, Mutex}, thread, time::{Duration, SystemTime, UNIX_EPOCH}};
const MAX: usize = 2000;

/// Hasil parseGift + info dari extra.js
pub struct YtGift { pub name: String, pub count: i64, pub total: i64, pub jewels: i64, pub combo: bool, pub icon: String }

struct State { file: PathBuf, rows: Vec<Value>, seen: HashSet<String>, seq: i64, pending: bool }
#[derive(Clone)]
pub struct History(Arc<Mutex<State>>);

fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
fn keys(r: &Value) -> impl Iterator<Item = String> + '_ { r["keys"].as_array().into_iter().flatten().filter_map(|k| k.as_str().map(String::from)) }
fn write(st: &mut State) {
    st.pending = false;
    let res = st.file.parent().map_or(Ok(()), fs::create_dir_all)
        .and_then(|_| fs::write(&st.file, Value::from(st.rows.clone()).to_string()));
    if let Err(e) = res { eprintln!("Riwayat gift: {e}") }
}

impl History {
    pub fn open(dir: PathBuf) -> Self {
        let file = dir.join("gift-history.json");
        let rows: Vec<Value> = fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let seq = rows.iter().filter_map(|r| r["id"].as_i64()).max().unwrap_or(0);
        let seen = rows.iter().flat_map(keys).collect();
        History(Arc::new(Mutex::new(State { file, rows, seen, seq, pending: false })))
    }
    pub fn list(&self) -> Vec<Value> { self.0.lock().unwrap().rows.clone() }
    pub fn clear(&self) { let mut st = self.0.lock().unwrap(); st.rows.clear(); st.seen.clear(); write(&mut st) }
    /// Panggil saat aplikasi ditutup
    pub fn flush(&self) { write(&mut self.0.lock().unwrap()) }

    pub fn add(&self, m: &Value, yt: impl Fn(&str, &str) -> YtGift) -> Option<Value> {
        let (mut row, key, combo) = describe(m, yt)?;
        let mut guard = self.0.lock().unwrap();
        let st = &mut *guard;
        if !key.is_empty() && !st.seen.insert(key.clone()) { return None }
        let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        let mut out = None;
        if combo {
            // jumlah combo YouTube kumulatif: perbarui baris yang sama
            let old = st.rows.iter_mut().rev().take(50).find(|r| r["platform"] == "yt" && r["from"] == row["from"] && r["name"] == row["name"] && at - r["at"].as_i64().unwrap_or(0) < 60000);
            if let Some(old) = old.filter(|o| row["count"].as_i64() >= o["count"].as_i64()) {
                for k in ["count", "amount"] { old[k] = row[k].clone() }
                old["at"] = at.into();
                if !s(&row, "image").is_empty() { old["image"] = row["image"].clone() }
                if !key.is_empty() {
                    if !old["keys"].is_array() { old["keys"] = json!([]) }
                    if let Some(a) = old["keys"].as_array_mut() { a.push(key.clone().into()) }
                }
                out = Some(old.clone());
            }
        }
        let out = out.unwrap_or_else(|| {
            st.seq += 1;
            row["id"] = st.seq.into();
            row["at"] = at.into();
            row["keys"] = if key.is_empty() { json!([]) } else { json!([key]) };
            st.rows.push(row.clone());
            while st.rows.len() > MAX { for k in keys(&st.rows.remove(0)) { st.seen.remove(&k); } }
            row
        });
        if !st.pending {
            st.pending = true;
            let h = self.clone();
            thread::spawn(move || { thread::sleep(Duration::from_millis(1500)); let mut st = h.0.lock().unwrap(); if st.pending { write(&mut st) } });
        }
        Some(out)
    }
}

fn describe(m: &Value, yt: impl Fn(&str, &str) -> YtGift) -> Option<(Value, String, bool)> {
    let id = s(m, "id");
    let g = &m["gift"];
    if m["platform"] == "tt" && g.is_object() {
        let key = if id.is_empty() || id == "0" { String::new() } else { format!("tt:{id}") };
        return Some((json!({"platform":"tt","from":m["name"],"user":s(m,"user"),"name":g["name"],"count":g["count"],"amount":g["coins"],"unit":"koin","image":s(m,"image")}), key, false));
    }
    if m["platform"] != "yt" || m["kind"] != "gift" { return None }
    let name = s(m, "name");
    let from = name.strip_prefix('@').unwrap_or(name);
    let (text, label, money, gid) = (s(m, "giftText"), s(m, "giftLabel"), s(m, "money"), s(m, "gid"));
    let key = if gid.is_empty() { String::new() } else { format!("yt:{gid}|{}", if text.is_empty() { money } else { text }) };
    if !text.is_empty() || !label.is_empty() {
        let p = yt(text, label);
        let amount = if p.total != 0 { p.total } else { p.jewels * p.count };
        let image = if s(m, "image").is_empty() { p.icon.as_str() } else { s(m, "image") };
        return Some((json!({"platform":"yt","from":from,"name":p.name,"count":p.count,"amount":amount,"unit":"jewels","image":image}), key, p.combo));
    }
    if money.is_empty() { return None }
    Some((json!({"platform":"yt","from":from,"name":m["moneyKind"],"count":1,"amount":0,"money":money,"unit":"uang","image":s(m,"image")}), key, false))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duplikat_dan_combo() {
        let d = std::env::temp_dir().join(format!("gh{}", std::process::id()));
        let h = History::open(d.clone());
        let yt = |t: &str, _: &str| YtGift { name: "Rose".into(), count: t.parse().unwrap(), total: 0, jewels: 2, combo: true, icon: String::new() };
        let tt = json!({"platform":"tt","id":"7","name":"a","gift":{"name":"Rose","count":1,"coins":1}});
        assert!(h.add(&tt, yt).is_some());
        assert!(h.add(&tt, yt).is_none());
        let m = |n: &str| json!({"platform":"yt","kind":"gift","name":"@b","gid":"x","giftText":n});
        h.add(&m("1"), yt);
        assert_eq!(h.add(&m("3"), yt).unwrap()["amount"], 6);
        assert_eq!(h.list().len(), 2);
        h.flush();
        assert_eq!(History::open(d.clone()).list().len(), 2);
        let _ = fs::remove_dir_all(d);
    }
}
