//! Kata yang diblokir: tidak ikut dibacakan suara
use unicode_normalization::UnicodeNormalization;

fn key(w: &str) -> String { w.nfkc().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() }
fn squeeze(w: &str) -> String { let mut v: Vec<char> = w.chars().collect(); v.dedup(); v.into_iter().collect() }
/// sama persis, atau huruf yang dipanjang-panjangkan ("anjiiing" = "anjing")
fn same(word: &str, bad: &str) -> bool {
    if word == bad { return true }
    let v: Vec<char> = word.chars().collect();
    let stretched = v.windows(3).any(|w| w[0] == w[1] && w[1] == w[2]);
    let short = squeeze(word);
    short == bad || (stretched && short == squeeze(bad))
}

/// `list`: kata atau frasa dipisah koma / baris baru
pub fn filter(text: &str, list: &str) -> String {
    let bad: Vec<Vec<String>> = list.split([',', '\n']).map(|e| e.split_whitespace().map(key).filter(|k| !k.is_empty()).collect()).filter(|v: &Vec<String>| !v.is_empty()).collect();
    if bad.is_empty() { return text.to_string() }
    let words: Vec<&str> = text.split_whitespace().collect();
    let keys: Vec<String> = words.iter().map(|w| key(w)).collect();
    let mut gone = vec![false; words.len()];
    for b in &bad {
        for i in 0..(words.len() + 1).saturating_sub(b.len()) {
            if b.iter().enumerate().all(|(j, k)| same(&keys[i + j], k)) { gone[i..i + b.len()].fill(true) }
        }
    }
    words.iter().zip(gone).filter(|x| !x.1).filter_map(|(w, _)| {
        // "halo,kasar" : buang bagian yang diblokir saja
        let parts: Vec<&str> = w.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).collect();
        let hit = |p: &&str| bad.iter().any(|b| b.len() == 1 && same(&key(p), &b[0]));
        if !parts.iter().any(hit) { return Some(w.to_string()) }
        let rest: Vec<&str> = parts.into_iter().filter(|p| !hit(p)).collect();
        (!rest.is_empty()).then(|| rest.join(" "))
    }).collect::<Vec<_>>().join(" ")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blokir_kata() {
        let l = "anjing, ass\ndasar kamu, saat";
        assert_eq!(filter("halo ANJING!! apa kabar", l), "halo apa kabar");
        assert_eq!(filter("a.n.j.i.n.g anjiiing anjiing", l), "");
        assert_eq!(filter("halo,anjing", l), "halo");
        assert_eq!(filter("as sat Dasar  Kamu ok", l), "as sat ok");
        assert_eq!(filter("biasa saja", ""), "biasa saja");
    }
}
