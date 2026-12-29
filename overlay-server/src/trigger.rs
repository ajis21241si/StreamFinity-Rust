//! Port extra.js (match, why), parseKeys, speakable
use serde_json::Value;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
fn n(v: &Value) -> f64 { v.as_f64().or_else(|| v.as_str().and_then(|x| x.parse().ok())).unwrap_or(0.0) }
fn allowed(who: &str, e: &Value) -> bool {
    let (f, sub) = (e["follower"] == true, e["subscriber"] == true);
    matches!(who, "" | "all") || (who == "follower" && f) || (who == "subscriber" && sub) || (who == "both" && (f || sub))
}
fn canon(x: &str, alias: &[(String, String)]) -> String {
    let k = x.to_lowercase().trim_end_matches(|c: char| c == '.' || c == '!' || c.is_whitespace()).split_whitespace().collect::<Vec<_>>().join(" ");
    alias.iter().find(|a| a.0 == k).map_or(k, |a| a.1.clone())
}
pub fn matches<'a>(acts: &'a [Value], e: &Value, alias: &[(String, String)]) -> Vec<&'a Value> {
    let on: Vec<&Value> = acts.iter().filter(|a| a["enabled"] == true && allowed(s(a, "who"), e)).collect();
    let pick = |t: &str| on.iter().copied().filter(|a| a["trigger"] == t).collect::<Vec<_>>();
    // hanya ambang tertinggi yang tercapai
    let highest = |t: &str, field: &str, have: f64| {
        let l: Vec<&Value> = pick(t).into_iter().filter(|a| n(&a[field]) <= have).collect();
        let m = l.iter().map(|a| n(&a[field])).fold(f64::MIN, f64::max);
        l.into_iter().filter(|a| n(&a[field]) == m).collect::<Vec<_>>()
    };
    match s(e, "type") {
        "follow" => pick("follow"),
        "ytgift" => {
            let mut out: Vec<&Value> = pick("ytgift").into_iter().filter(|a| a["ytGift"] == "*" || canon(s(a, "ytGift"), alias) == canon(s(e, "name"), alias)).collect();
            out.extend(highest("ytjewel", "minJewels", n(&e["jewels"])));
            out
        }
        _ => {
            let mut out: Vec<&Value> = pick("gift").into_iter().filter(|a| a["giftId"] == e["giftId"] || e["same"].as_array().is_some_and(|x| x.contains(&a["giftId"]))).collect();
            out.extend(highest("coin", "minCoins", n(&e["coins"])));
            out
        }
    }
}
pub fn why(acts: &[Value], e: &Value) -> String {
    let (types, tag): (&[&str], _) = match s(e, "type") { "follow" => (&["follow"], "[TikTok]"), "ytgift" => (&["ytgift", "ytjewel"], "[YouTube]"), _ => (&["gift", "coin"], "[TikTok]") };
    let list: Vec<&Value> = acts.iter().filter(|a| types.contains(&s(a, "trigger"))).collect();
    if list.is_empty() { return format!("belum ada aktivitas {tag} untuk kejadian ini") }
    let on: Vec<_> = list.into_iter().filter(|a| a["enabled"] == true).collect();
    if on.is_empty() { return "aktivitasnya belum dicentang".into() }
    if !on.iter().any(|a| allowed(s(a, "who"), e)) { return "ditahan oleh \"Siapa yang bisa menggunakan ini\" (ubah ke Semua Orang untuk tes)".into() }
    "gift yang dipilih berbeda, atau jumlah minimalnya belum tercapai".into()
}
fn code(k: &str) -> u32 {
    let named = [("MOUSE_LEFT",1),("MOUSE_RIGHT",2),("BACKSPACE",8),("TAB",9),("ENTER",13),("SHIFT",16),("CTRL",17),("ALT",18),("BREAK",19),("CAPSLOCK",20),("ESC",27),("SPACE",32),("END",35),("HOME",36),("LEFT",37),("UP",38),("RIGHT",39),("DOWN",40),("INSERT",45),("DELETE",46),("WIN",91)];
    if let Some(x) = named.iter().find(|x| x.0 == k) { return x.1 }
    for i in 1..=12 { if k == format!("F{i}") { return 111 + i } }
    for i in 0..=9 { if k == format!("NUMPAD{i}") { return 96 + i } }
    match k.as_bytes() { [c] if c.is_ascii_uppercase() || c.is_ascii_digit() => *c as u32, _ => 0 }
}
pub fn parse_keys(text: &str) -> Result<Vec<String>, String> {
    let mut out = vec![];
    for line in text.to_uppercase().replace("MOUSE LEFT", "MOUSE_LEFT").replace("MOUSE RIGHT", "MOUSE_RIGHT").split('\n') {
        let mut p: Vec<&str> = line.split_whitespace().collect();
        if p.is_empty() { continue }
        let mut hold = 80;
        if p[0] == "DELAY" || p[0] == "HOLD" {
            let c = p.remove(0);
            let d = if p.is_empty() { None } else { p.remove(0).parse::<u32>().ok() }.filter(|d| *d <= 10000).ok_or(format!("{c} harus diikuti angka 0-10000"))?;
            if c == "DELAY" { out.push(format!("{d}|")); continue }
            hold = d;
        }
        let (mut combos, mut mods): (Vec<Vec<u32>>, Vec<u32>) = (vec![], vec![]);
        for c in p {
            let d: Vec<u32> = c.split('+').map(code).collect();
            if d.contains(&0) { return Err(format!("Tombol tidak dikenal: {c}")) }
            if d.len() == 1 && [16, 17, 18, 91].contains(&d[0]) { mods.push(d[0]) } else { let mut x = std::mem::take(&mut mods); x.extend(d); combos.push(x) }
        }
        if !mods.is_empty() { combos.push(mods) }
        if combos.is_empty() { return Err(format!("Tombol belum diisi: {}", line.trim())) }
        for c in combos {
            out.push(format!("{hold}|{}", c.iter().map(u32::to_string).collect::<Vec<_>>().join(",")));
            if c.contains(&27) { out.push("150|".into()) }
        }
    }
    Ok(out)
}
pub fn speakable(x: &str) -> String {
    x.nfkc().map(|c| if c.is_alphanumeric() || is_combining_mark(c) || c.is_whitespace() { c } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn tombol_dan_ambang() {
        assert_eq!(parse_keys("shift a\ndelay 5\nhold 9 esc").unwrap(), ["80|16,65", "5|", "9|27", "150|"]);
        assert!(parse_keys("xx").is_err());
        let a = vec![json!({"enabled":true,"trigger":"coin","minCoins":1}), json!({"enabled":true,"trigger":"coin","minCoins":10})];
        assert_eq!(matches(&a, &json!({"type":"gift","coins":50}), &[]), vec![&a[1]]);
    }
}
