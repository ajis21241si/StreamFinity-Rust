//! Tes performa: 4 susunan jendela chat, pengguna menggeser, hasil ditulis ke tes-performa.txt
use std::{path::Path, time::{Duration, Instant}};
/// (nama, transparan, GPU)
const VARIANTS: [(&str, bool, bool); 4] = [("A transparan + GPU", true, true), ("B transparan tanpa GPU", true, false), ("C berbingkai + GPU", false, true), ("D berbingkai tanpa GPU", false, false)];
const SECONDS: u64 = 15;

pub fn run_all(data: &Path) {
    let report = data.join("tes-performa.txt");
    let _ = std::fs::write(&report, "Tes performa Stream Chat (otomatis). geser = gerak jendela saat ditarik; frame = jeda gambar halaman.\r\n\r\n");
    for i in 0..VARIANTS.len() {
        let _ = std::env::current_exe().and_then(|e| std::process::Command::new(e).arg("--tes-jendela").arg(data).arg(i.to_string()).status());
    }
    let _ = std::process::Command::new("notepad").arg(&report).spawn();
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
pub fn window(data: &Path, i: usize) -> ! {
    use std::io::Write;
    use tao::{dpi::{LogicalPosition, LogicalSize}, event::{Event, WindowEvent}, event_loop::{ControlFlow, EventLoopBuilder}, platform::windows::WindowBuilderExtWindows, window::WindowBuilder};
    use tao::platform::windows::WindowExtWindows;
    use wry::WebViewBuilderExtWindows;
    let (name, clear, gpu) = VARIANTS[i.min(3)];
    let lp = EventLoopBuilder::<String>::with_user_event().build();
    let mut b = WindowBuilder::new().with_title(format!("TES {}/4 otomatis - jangan sentuh mouse", i + 1)).with_inner_size(LogicalSize::new(440.0, 700.0)).with_position(LogicalPosition::new(200.0, 80.0)).with_always_on_top(true);
    if clear { b = b.with_decorations(false).with_undecorated_shadow(false).with_transparent(true).with_no_redirection_bitmap(true) }
    let win = b.build(&lp).expect("jendela tes");
    let script = format!(r#"addEventListener('pointerdown',e=>{{if(e.button===0)window.ipc.postMessage('drag')}},true);
addEventListener('load',()=>{{const n=document.createElement('div');n.textContent='TES {}/4 otomatis: jangan sentuh mouse ({} detik). Esc = batal';n.style.cssText='pointer-events:none;position:fixed;top:40%;left:8%;right:8%;padding:16px;background:#c00;color:#fff;font:bold 18px sans-serif;text-align:center;z-index:99';document.body.append(n);
const g=[];let last=performance.now();const t0=last;const tick=t=>{{g.push(t-last);last=t;if(t-t0<{}000)requestAnimationFrame(tick);else{{g.sort((a,b)=>a-b);let r='tidak diketahui';try{{const x=document.createElement('canvas').getContext('webgl'),d=x.getExtension('WEBGL_debug_renderer_info');r=x.getParameter(d.UNMASKED_RENDERER_WEBGL)}}catch(e){{}}
window.ipc.postMessage('hasil:frame rata2 '+(g.reduce((a,b)=>a+b,0)/g.length).toFixed(0)+' ms, 95% di bawah '+g[Math.floor(g.length*0.95)].toFixed(0)+' ms, terburuk '+g[g.length-1].toFixed(0)+' ms, macet(>50ms) '+g.filter(x=>x>50).length+'x | grafis: '+r)}}}};requestAnimationFrame(tick)}});"#, i + 1, SECONDS, SECONDS);
    let mut ctx = wry::WebContext::new(Some(data.join(if gpu { "tes-gpu" } else { "tes-tanpa-gpu" })));
    let proxy = lp.create_proxy();
    let args = format!("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection{}", if gpu { "" } else { " --disable-gpu --disable-gpu-compositing" });
    let _view = wry::WebViewBuilder::with_web_context(&mut ctx).with_url("http://localhost:3777/chat?app=1").with_initialization_script(&script).with_transparent(clear)
        .with_additional_browser_args(args).with_ipc_handler(move |r| { let _ = proxy.send_event(r.body().clone()); }).build(&win).expect("WebView2");
    let (report, start) = (data.join("tes-performa.txt"), Instant::now());
    let (tx, rx) = std::sync::mpsc::channel();
    let (hwnd, framed) = (win.hwnd() as isize, !clear);
    std::thread::spawn(move || { let _ = tx.send(auto_drag(hwnd, framed)); });
    lp.run(move |event, _, flow| {
        *flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(500));
        let finish = |page: &str| {
            let geser = rx.recv_timeout(Duration::from_secs(8)).unwrap_or_else(|_| "tidak selesai".into());
            if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(&report) { let _ = write!(f, "{name}\r\n  geser: {geser}\r\n  {page}\r\n\r\n"); }
        };
        match event {
            Event::UserEvent(m) if m == "drag" => { let _ = win.drag_window(); }
            Event::UserEvent(m) => if let Some(page) = m.strip_prefix("hasil:") { finish(page); *flow = ControlFlow::Exit },
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => { finish("ditutup sebelum selesai"); *flow = ControlFlow::Exit }
            _ => if start.elapsed() > Duration::from_secs(SECONDS + 10) { finish("halaman tidak memberi hasil"); *flow = ControlFlow::Exit }
        }
    })
}
#[cfg(not(windows))]
pub fn window(_: &Path, _: usize) -> ! { std::process::exit(1) }
