//! Izin komentar: dipakai untuk "bacakan komentar" dan Song Request
use serde_json::Value;

/// `who` = daftar kategori yang dicentang; belum pernah diatur = semua orang
pub fn allowed(m: &Value, who: &Value, level_min: &Value, vip: &Value) -> bool {
    let Some(who) = who.as_array() else { return true };
    let has = |r: &str| m["roles"].as_array().is_some_and(|l| l.iter().any(|x| x == r));
    let min = level_min.as_i64().or_else(|| level_min.as_str()?.parse().ok()).unwrap_or(1).max(1);
    let clean = |s: &str| s.trim().trim_start_matches('@').to_lowercase();
    who.iter().filter_map(Value::as_str).any(|w| match w {
        "everyone" => true,
        "love" => m["level"].as_i64().unwrap_or(0) >= min,
        "vip" => vip.as_str().unwrap_or("").split([',', '\n']).map(clean).filter(|v| !v.is_empty())
            .any(|v| ["user", "name"].iter().any(|k| clean(m[*k].as_str().unwrap_or("")) == v)),
        r => has(r),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn izin() {
        let m = json!({"name":"Budi","level":3,"roles":["follower"]});
        let ok = |w: Value| allowed(&m, &w, &json!(2), &json!("@budi"));
        assert!(ok(Value::Null) && ok(json!(["love"])) && ok(json!(["vip"])) && ok(json!(["follower"])));
        assert!(!ok(json!(["moderator"])) && !ok(json!([])));
    }
}
