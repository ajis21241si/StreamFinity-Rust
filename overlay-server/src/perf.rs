//! Tes performa: jendela chat yang sebenarnya digeser lalu tiap fitur tampilan diuji, hasil ke tes-performa.txt
use std::{path::Path, time::{Duration, Instant}};

pub fn run_all(data: &Path) {
    let report = data.join("tes-performa.txt");
    let _ = std::fs::write(&report, "Tes performa StreamFinity\r\n\r\n");
    let _ = std::env::current_exe().and_then(|e| std::process::Command::new(e).arg("--tes-jendela").arg(data).arg("0").status());
    let _ = std::process::Command::new("notepad").arg(&report).spawn();
}

/// Pemakaian RAM semua proses aplikasi dan WebView2-nya
#[cfg(windows)]
fn memory() -> String {
    use std::os::windows::process::CommandExt;
    let Ok(out) = std::process::Command::new("tasklist").args(["/fo", "csv", "/nh"]).creation_flags(0x0800_0000).output() else { return "tidak diketahui".into() };
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let total = |image: &str| -> u64 {
        text.lines().filter(|l| l.to_lowercase().starts_with(image))
            .filter_map(|l| l.rsplit("\",\"").next()?.chars().filter(char::is_ascii_digit).collect::<String>().parse::<u64>().ok())
            .sum::<u64>() / 1024
    };
    format!("StreamFinity {} MB, WebView2 {} MB (WebView2 bisa termasuk milik aplikasi lain)", total("\"streamfinity"), total("\"msedgewebview2"))
}

/// Menarik jendela dengan mouse sungguhan, memutar 10 detik, dan mengukur seberapa jauh jendela tertinggal
#[cfg(windows)]
fn auto_drag(hwnd: isize, framed: bool) -> String {
    #[link(name = "user32")]
    extern "system" {
        fn SetCursorPos(x: i32, y: i32) -> i32;
        fn GetWindowRect(h: isize, r: *mut [i32; 4]) -> i32;
        fn mouse_event(flags: u32, x: i32, y: i32, data: u32, extra: usize);
        fn GetAsyncKeyState(vk: i32) -> i16;
        fn SetForegroundWindow(h: isize) -> i32;
    }
    #[link(name = "winmm")]
    extern "system" { fn timeBeginPeriod(ms: u32) -> u32; }
    let rect = || { let mut r = [0; 4]; unsafe { GetWindowRect(hwnd, &mut r) }; r };
    std::thread::sleep(Duration::from_secs(3));
    let from = rect();
    // berbingkai: tarik judulnya; tanpa bingkai: tarik bagian tengah halaman
    let (x, y) = ((from[0] + from[2]) / 2, if framed { from[1] + 14 } else { (from[1] + from[3]) / 2 });
    unsafe {
        timeBeginPeriod(1);
        SetForegroundWindow(hwnd);
        SetCursorPos(x, y);
        std::thread::sleep(Duration::from_millis(200));
        mouse_event(2, 0, 0, 0, 0);
    }
    std::thread::sleep(Duration::from_millis(200));
    let (start, mut last, mut changed) = (Instant::now(), from, Instant::now());
    let (mut moves, mut worst, mut lag, mut samples) = (0u32, 0u128, 0f64, 0u32);
    while start.elapsed() < Duration::from_secs(9) && unsafe { GetAsyncKeyState(27) } >= 0 {
        let a = start.elapsed().as_secs_f64() * std::f64::consts::PI;
        let (dx, dy) = (150.0 * a.sin(), 80.0 * (1.0 - a.cos()));
        unsafe { SetCursorPos(x + dx as i32, y + dy as i32) };
        std::thread::sleep(Duration::from_millis(8));
        let now = rect();
        lag += (dx - f64::from(now[0] - from[0])).hypot(dy - f64::from(now[1] - from[1]));
        samples += 1;
        if now != last { worst = worst.max(changed.elapsed().as_millis()); changed = Instant::now(); last = now; moves += 1 }
    }
    let seconds = start.elapsed().as_secs_f64().max(0.1);
    unsafe { mouse_event(4, 0, 0, 0, 0) };
    if moves == 0 { return "jendela TIDAK BISA digeser".into() }
    format!("{:.0} gerakan/detik, jeda terlama {worst} ms, tertinggal rata-rata {:.0} piksel", f64::from(moves) / seconds, lag / f64::from(samples.max(1)))
}

#[cfg(windows)]
pub fn window(data: &Path, _: usize) -> ! {
    use std::io::Write;
    use tao::{dpi::{LogicalPosition, LogicalSize}, event::{Event, WindowEvent}, event_loop::{ControlFlow, EventLoopBuilder}, platform::windows::WindowBuilderExtWindows, window::WindowBuilder};
    use tao::platform::windows::WindowExtWindows;
    use wry::WebViewBuilderExtWindows;
    let lp = EventLoopBuilder::<String>::with_user_event().build();
    let clear = !data.join("chat-tanpa-transparan.txt").exists();
    let mut b = WindowBuilder::new().with_title("Tes performa - jangan sentuh mouse").with_inner_size(LogicalSize::new(440.0, 700.0)).with_position(LogicalPosition::new(200.0, 80.0)).with_always_on_top(true);
    if clear { b = b.with_decorations(false).with_undecorated_shadow(false).with_transparent(true).with_no_redirection_bitmap(true) }
    let win = b.build(&lp).expect("jendela tes");
    let mut ctx = wry::WebContext::new(Some(data.join("tes-profil")));
    let proxy = lp.create_proxy();
    let _view = wry::WebViewBuilder::with_web_context(&mut ctx).with_url("http://localhost:3777/chat?app=1").with_initialization_script(include_str!("tes.js")).with_transparent(clear)
        .with_additional_browser_args("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-gpu --disable-gpu-compositing --disable-frame-rate-limit --disable-gpu-vsync")
        .with_ipc_handler(move |r| { let _ = proxy.send_event(r.body().clone()); }).build(&win).expect("WebView2");
    let (report, start) = (data.join("tes-performa.txt"), Instant::now());
    let (tx, rx) = std::sync::mpsc::channel();
    let (hwnd, framed) = (win.hwnd() as isize, !clear);
    std::thread::spawn(move || { let _ = tx.send(auto_drag(hwnd, framed)); });
    lp.run(move |event, _, flow| {
        *flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(500));
        let finish = |page: &str| {
            let geser = rx.recv_timeout(Duration::from_secs(8)).unwrap_or_else(|_| "tidak selesai".into());
            if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(&report) { let _ = write!(f, "geser jendela: {geser}\r\n  {page}\r\n\r\nRAM: {}\r\n", memory()); }
        };
        match event {
            Event::UserEvent(m) if m == "drag" => { let _ = win.drag_window(); }
            Event::UserEvent(m) => if let Some(page) = m.strip_prefix("hasil:") { finish(page); *flow = ControlFlow::Exit },
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => { finish("ditutup sebelum selesai"); *flow = ControlFlow::Exit }
            _ => if start.elapsed() > Duration::from_secs(90) { finish("halaman tidak memberi hasil"); *flow = ControlFlow::Exit }
        }
    })
}
#[cfg(not(windows))]
pub fn window(_: &Path, _: usize) -> ! { std::process::exit(1) }
