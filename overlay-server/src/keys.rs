//! Simulasi tombol keyboard/mouse langsung dari aplikasi (pengganti keys.exe).
//! Baris perintah berbentuk "lamaTahanMs|kode,kode"; kode kosong berarti jeda.

#[cfg(windows)]
mod win {
    #[link(name = "user32")]
    extern "system" {
        pub fn keybd_event(vk: u8, scan: u8, flags: u32, extra: usize);
        pub fn mouse_event(flags: u32, dx: u32, dy: u32, data: u32, extra: usize);
        pub fn MapVirtualKeyW(code: u32, kind: u32) -> u32;
        pub fn GetForegroundWindow() -> isize;
        pub fn GetWindowTextW(window: isize, text: *mut u16, max: i32) -> i32;
    }
}

#[cfg(windows)]
fn key(code: u32, up: bool) {
    unsafe {
        match code {
            1 => win::mouse_event(if up { 0x0004 } else { 0x0002 }, 0, 0, 0, 0),
            2 => win::mouse_event(if up { 0x0010 } else { 0x0008 }, 0, 0, 0, 0),
            _ => {
                // panah, insert, delete, home, end, win = tombol "extended"
                let extended = if matches!(code, 35..=40 | 45 | 46 | 91) { 1 } else { 0 };
                let scan = win::MapVirtualKeyW(code, 0) as u8;
                win::keybd_event(code as u8, scan, extended | if up { 2 } else { 0 }, 0);
            }
        }
    }
}

/// Jalankan satu baris perintah, kembalikan judul jendela yang menerima tombol
#[cfg(windows)]
pub fn send(line: &str) -> Result<String, String> {
    let (hold, codes) = line.split_once('|').ok_or("perintah tombol tidak valid")?;
    let hold = std::time::Duration::from_millis(hold.parse().map_err(|_| "lama tahan tidak valid")?);
    let codes: Vec<u32> = codes.split(',').filter_map(|c| c.parse().ok()).collect();
    for &c in &codes { key(c, false); }
    std::thread::sleep(hold);
    for &c in codes.iter().rev() { key(c, true); }
    if codes.is_empty() { return Ok(String::new()) }
    let mut text = [0u16; 256];
    let n = unsafe { win::GetWindowTextW(win::GetForegroundWindow(), text.as_mut_ptr(), 256) };
    Ok(String::from_utf16_lossy(&text[..n.max(0) as usize]))
}

#[cfg(not(windows))]
pub fn send(_line: &str) -> Result<String, String> {
    Err("keystroke hanya tersedia di Windows".into())
}
