//! Pengganti jendela Electron: jendela utama dan jendela chat melayang
use std::sync::OnceLock;
pub static PROXY: OnceLock<Box<dyn Fn(String) -> bool + Send + Sync>> = OnceLock::new();
pub fn command(c: &str) -> bool { PROXY.get().is_some_and(|p| p(c.into())) }

#[cfg(windows)]
pub fn run(data: std::path::PathBuf) -> ! {
    use tao::{dpi::LogicalSize, event::{Event, WindowEvent}, event_loop::{ControlFlow, EventLoopBuilder}, window::WindowBuilder};
    use wry::{WebViewBuilder, WebViewBuilderExtWindows};
    use tao::{platform::windows::{IconExtWindows, WindowBuilderExtWindows}, window::Icon};
    let icon = || Icon::from_resource(1, None).ok(); // ikon yang ditanam build.rs
    let lp = EventLoopBuilder::<String>::with_user_event().build();
    let proxy = lp.create_proxy();
    let _ = PROXY.set(Box::new(move |c| proxy.send_event(c).is_ok()));
    let main = WindowBuilder::new().with_title("StreamFinity").with_window_icon(icon()).with_taskbar_icon(icon()).with_inner_size(LogicalSize::new(1060.0, 760.0)).with_min_inner_size(LogicalSize::new(520.0, 480.0)).build(&lp).expect("jendela");
    let _view = WebViewBuilder::new().with_url("http://localhost:3777/").with_autoplay(true)
        // jendela utama memutar soundboard: jangan diperlambat saat di belakang game
        .with_additional_browser_args("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required --disable-background-timer-throttling --disable-renderer-backgrounding")
        .with_navigation_handler(|u| u.starts_with("http://localhost:3777"))
        .with_new_window_req_handler(|u| {
            if u.starts_with("https://") { let _ = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", &u]).spawn(); }
            false
        })
        .build(&main).expect("WebView2 belum terpasang");
    // jendela chat berjalan sebagai proses sendiri agar tidak membebani jendela utama
    type Chat = std::sync::Arc<std::sync::Mutex<Option<(std::process::Child, bool)>>>;
    let chat: Chat = Default::default();
    let launch = |data: &std::path::Path, locked: bool| {
        let mut c = std::process::Command::new(std::env::current_exe().ok()?);
        c.arg("--chat").arg(data);
        if locked { c.arg("locked"); }
        c.spawn().ok().map(|c| (c, locked))
    };
    {
        let (chat, data) = (chat.clone(), data.clone());
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_millis(200));
            let mut slot = chat.lock().unwrap();
            let Some(status) = slot.as_mut().and_then(|c| c.0.try_wait().ok().flatten()) else { continue };
            *slot = match status.code() { Some(10) => launch(&data, true), Some(11) => launch(&data, false), _ => None };
        });
    }
    lp.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                if let Some(mut c) = chat.lock().unwrap().take() { let _ = c.0.kill(); }
                *flow = ControlFlow::Exit
            }
            Event::UserEvent(cmd) if cmd == "chat" => {
                let mut slot = chat.lock().unwrap();
                // terkunci: tombol Stream Chat membukanya lagi dalam mode bisa digeser
                if slot.as_ref().is_some_and(|c| c.1) { if let Some(mut c) = slot.take() { let _ = c.0.kill(); let _ = c.0.wait(); } }
                if slot.is_none() { *slot = launch(&data, false) }
            }
            _ => {}
        }
    })
}

/// Jendela chat: bingkai asli Windows (bisa digeser dan diubah ukurannya), selalu di atas
#[cfg(windows)]
pub fn chat_window(data: &std::path::Path, locked: bool) -> ! {
    use wry::WebViewBuilderExtWindows;
    use tao::{dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize}, event::{Event, WindowEvent}, event_loop::{ControlFlow, EventLoopBuilder}, platform::windows::WindowBuilderExtWindows, window::WindowBuilder};
    #[link(name = "user32")]
    extern "system" {
        fn RegisterHotKey(h: isize, id: i32, mods: u32, vk: u32) -> i32;
        fn GetMessageW(m: *mut [u64; 6], h: isize, a: u32, b: u32) -> i32;
        fn GetCursorPos(p: *mut [i32; 2]) -> i32;
        fn GetAsyncKeyState(vk: i32) -> i16;
    }
    // tombol kunci/kecilkan/tutup di halaman chat ditangani proses ini, bukan server
    const BRIDGE: &str = "const f=window.fetch;window.fetch=(u,o)=>{if(u==='/api/window'){window.ipc.postMessage(JSON.parse(o.body).action);return Promise.resolve(new Response('{}'))}return f(u,o)};window.native={resize:d=>{if(d)window.ipc.postMessage('drag:'+d)},refocus:()=>{}};addEventListener('pointerdown',e=>{if(e.button===0&&e.target.closest('#top')&&!e.target.closest('button,input,select,label,a,#panel,.rz'))window.ipc.postMessage('drag:move')},true);";
    let lp = EventLoopBuilder::<String>::with_user_event().build();
    let p = lp.create_proxy();
    std::thread::spawn(move || {
        let mut msg = [0u64; 6];
        // proses sebelumnya mungkin belum selesai melepas tombol pintasnya
        let mut tries = 0;
        while unsafe { RegisterHotKey(0, 1, 2 | 4, 'L' as u32) } == 0 {
            tries += 1;
            if tries > 20 { return }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        while unsafe { GetMessageW(&mut msg, 0, 0, 0) } > 0 {
            if msg[1] as u32 == 0x0312 { let _ = p.send_event("lock".into()); }
        }
    });
    let file = data.join("chat-window.json");
    let saved: Option<[f64; 4]> = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let [x, y, w, h] = saved.unwrap_or([60.0, 60.0, 440.0, 700.0]);
    let mut builder = WindowBuilder::new().with_title("Stream Chat - geser ke posisi, lalu klik Kunci").with_inner_size(LogicalSize::new(w, h)).with_min_inner_size(LogicalSize::new(320.0, 300.0)).with_always_on_top(true);
    let clear = !data.join("chat-tanpa-transparan.txt").exists();
    if locked || clear { builder = builder.with_decorations(false).with_undecorated_shadow(false) }
    if clear { builder = builder.with_transparent(true).with_no_redirection_bitmap(true) }
    // abaikan posisi tersimpan yang berada di luar layar
    if saved.is_some() && lp.available_monitors().any(|m| {
        let (pos, size) = (m.position().to_logical::<f64>(m.scale_factor()), m.size().to_logical::<f64>(m.scale_factor()));
        x >= pos.x - 8.0 && x < pos.x + size.width - 50.0 && y >= pos.y - 8.0 && y < pos.y + size.height - 50.0
    }) { builder = builder.with_position(LogicalPosition::new(x, y)) }
    let win = builder.build(&lp).expect("jendela chat");
    // yang disimpan adalah posisi isi jendela, agar sama di mode berbingkai dan terkunci
    if let (Ok(o), Ok(i)) = (win.outer_position(), win.inner_position()) {
        win.set_outer_position(tao::dpi::PhysicalPosition::new(o.x - (i.x - o.x), o.y - (i.y - o.y)));
    }
    if locked { let _ = win.set_ignore_cursor_events(true); }
    let script = if locked { format!("{BRIDGE}addEventListener('DOMContentLoaded',()=>document.body.classList.add('locked'));") } else { BRIDGE.to_string() };
    let mut ctx = wry::WebContext::new(Some(data.join("chat-profile")));
    let p = lp.create_proxy();
    let view = wry::WebViewBuilder::with_web_context(&mut ctx).with_url("http://localhost:3777/chat?app=1").with_initialization_script(&script).with_transparent(clear).with_autoplay(true)
        // tanpa GPU: di tes performa lebih mulus (tidak macet). Argumen bawaan wry ikut ditulis karena tergantikan
        .with_additional_browser_args("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required --disable-gpu --disable-gpu-compositing")
        .with_ipc_handler(move |r| { let _ = p.send_event(r.body().clone()); })
        .build(&win).expect("WebView2");
    let mut moved: Option<std::time::Instant> = None;
    // geser/ubah ukuran: ikuti kursor selama tombol mouse ditahan (arah, kursor awal, kotak awal)
    let mut drag: Option<(String, [i32; 2], [i32; 4])> = None;
    let save = move |win: &tao::window::Window| {
        let k = win.scale_factor();
        if win.is_minimized() { return }
        let Ok(pos) = win.inner_position() else { return };
        let (pos, size) = (pos.to_logical::<f64>(k), win.inner_size().to_logical::<f64>(k));
        let _ = std::fs::write(&file, serde_json::json!([pos.x, pos.y, size.width, size.height]).to_string());
    };
    lp.run(move |event, _, flow| {
        if let Some((dir, from, r)) = &drag {
            let mut now = [0; 2];
            let held = unsafe { GetAsyncKeyState(1) < 0 || GetAsyncKeyState(2) < 0 };
            if held && unsafe { GetCursorPos(&mut now) } != 0 {
                let (dx, dy) = (now[0] - from[0], now[1] - from[1]);
                let [mut x, mut y, mut w, mut h] = *r;
                let k = win.scale_factor();
                let (min_w, min_h) = ((320.0 * k) as i32, (300.0 * k) as i32);
                if dir == "move" { x += dx; y += dy } else {
                    if dir.contains('e') { w = (r[2] + dx).max(min_w) }
                    if dir.contains('s') { h = (r[3] + dy).max(min_h) }
                    if dir.contains('w') { w = (r[2] - dx).max(min_w); x = r[0] + r[2] - w }
                    if dir.contains('n') { h = (r[3] - dy).max(min_h); y = r[1] + r[3] - h }
                    win.set_inner_size(PhysicalSize::new(w, h));
                }
                win.set_outer_position(PhysicalPosition::new(x, y));
            } else {
                drag = None;
                save(&win);
            }
        }
        *flow = if drag.is_some() { ControlFlow::WaitUntil(std::time::Instant::now() + std::time::Duration::from_millis(16)) } else { ControlFlow::Wait };
        if let Some(at) = moved {
            let due = at + std::time::Duration::from_millis(600);
            if std::time::Instant::now() >= due { moved = None; save(&win) } else if drag.is_none() { *flow = ControlFlow::WaitUntil(due) }
        }
        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => { save(&win); *flow = ControlFlow::Exit }
            Event::WindowEvent { event: WindowEvent::Moved(_) | WindowEvent::Resized(_), .. } => moved = Some(std::time::Instant::now()),
            Event::UserEvent(cmd) => match cmd.as_str() {
                "lock" => { save(&win); std::process::exit(if locked { 11 } else { 10 }) }
                "minimize" => win.set_minimized(true),
                "close" => { save(&win); *flow = ControlFlow::Exit }
                "drag:move" => { let _ = win.drag_window(); }
                c => if let Some(dir) = c.strip_prefix("drag:") {
                    let (mut at, size) = ([0; 2], win.inner_size());
                    if let (Ok(pos), true) = (win.outer_position(), unsafe { GetCursorPos(&mut at) } != 0) {
                        drag = Some((dir.into(), at, [pos.x, pos.y, size.width as i32, size.height as i32]));
                        *flow = ControlFlow::Poll;
                    }
                }
            },
            _ => {}
        }
    })
}
#[cfg(not(windows))]
pub fn chat_window(_: &std::path::Path, _: bool) -> ! { std::process::exit(1) }
