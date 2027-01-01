//! File HTML untuk OBS "Local file": menunggu StreamFinity menyala, jadi urutan membuka tidak penting
use std::{fs, path::Path};

pub fn write(data: &Path) {
    let dir = data.join("obs");
    if fs::create_dir_all(&dir).is_err() { return }
    let mut pages: Vec<(String, String)> = (1..=10).map(|n| (format!("Interaksi-Screen-{n}.html"), format!("/overlay?screen={n}"))).collect();
    for (name, path) in [("Subtitle.html", "/subtitle-overlay"), ("Chat.html", "/chat-overlay"), ("Live-Stats.html", "/live-stats"), ("Song-Request.html", "/song-overlay?mute=1")] { pages.push((name.into(), path.into())) }
    for (name, path) in pages {
        let host = if name.starts_with("Chat") || name.starts_with("Song") { "127.0.0.1" } else { "localhost" };
        let _ = fs::write(dir.join(name), format!(r#"<!doctype html><meta charset="utf-8">
<style>html,body{{margin:0;height:100%;overflow:hidden;background:transparent}}iframe{{border:0;width:100%;height:100%}}</style>
<script>
const base = "http://{host}:3777"; let frame = null;
async function check() {{
  try {{
    await fetch(base + "/ping", {{ mode: "no-cors", cache: "no-store" }});
    if (!frame) {{ frame = document.createElement("iframe"); frame.allow = "autoplay"; frame.src = base + "{path}"; document.body.append(frame); }}
  }} catch (e) {{ if (frame) {{ frame.remove(); frame = null; }} }}
  setTimeout(check, 2000);
}}
addEventListener("DOMContentLoaded", check);
</script><body></body>"#));
    }
}
