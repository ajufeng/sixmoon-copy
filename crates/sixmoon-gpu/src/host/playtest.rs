//! A playtest's marks (`SIXMOON_PLAYTEST=1`, for the one who plays the whole
//! game to find what is still wrong): F8 writes a numbered line into the log
//! ("PLAYTEST MARK n") and saves what the game's window shows then, as a
//! bitmap beside the logs (`logs\marks\mark-<n>-<unix time>.bmp`), so that the
//! place can be found again in the log and seen. Off unless asked for.

use std::os::windows::ffi::OsStrExt;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SRCCOPY, SelectObject,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_F8};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, GetForegroundWindow, GetWindowThreadProcessId};

/// Whether the marks are on (`SIXMOON_PLAYTEST=1`).
fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("SIXMOON_PLAYTEST").is_some_and(|v| v == "1");
        if on {
            tracing::info!("playtest marks on (SIXMOON_PLAYTEST=1): F8 marks the log and saves the window's picture");
        }
        on
    })
}

/// At each present: a new press of F8, with the game's window in front, marks.
pub(super) fn frame() {
    if !on() {
        return;
    }
    static DOWN: AtomicBool = AtomicBool::new(false);
    // SAFETY: a plain query. (Its low bit: pressed since the last asking, so that a tap that
    // falls between two presents counts too.)
    let state = unsafe { GetAsyncKeyState(i32::from(VK_F8)) };
    let (down, tapped) = (state < 0, state & 1 != 0);
    if DOWN.swap(down, Ordering::Relaxed) || !(down || tapped) {
        return;
    }
    // SAFETY: plain queries; room for the answer.
    let window = unsafe { GetForegroundWindow() };
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(window, &mut process) };
    if process != std::process::id() {
        return;
    }
    static MARKS: AtomicU32 = AtomicU32::new(0);
    let n = MARKS.fetch_add(1, Ordering::Relaxed) + 1;
    let fps = super::METER_FPS_TENTHS.load(Ordering::Relaxed) as f32 / 10.0;
    tracing::warn!(mark = n, fps, "PLAYTEST MARK {n}: the player marked something wrong here");
    capture_pix(n);
    #[cfg(feature = "diagnostics")]
    crate::capture::list_next();
    let window = window as usize;
    let _ = std::thread::Builder::new().name("playtest mark".into()).spawn(move || {
        match save(window as HWND, n) {
            Some(path) => tracing::info!(mark = n, file = %path.display(), "playtest mark: the window's picture saved"),
            None => tracing::warn!(mark = n, "playtest mark: the window's picture could not be saved"),
        }
    });
}

/// `SIXMOON_PIX=1`: loads PIX's GPU capturer (`WinPixGpuCapturer.dll` of the newest PIX
/// installed) before the device is made, so that a mark also takes a GPU capture of the next
/// frame (`logs\marks\mark-<n>.wpix`, opened in PIX). Diagnostic: a capture costs seconds.
pub(super) fn load_pix() {
    if std::env::var_os("SIXMOON_PIX").is_none_or(|v| v != "1") {
        return;
    }
    let root = std::path::Path::new(r"C:\Program Files\Microsoft PIX");
    let newest = std::fs::read_dir(root)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path().join("WinPixGpuCapturer.dll"))
        .filter(|p| p.is_file())
        .max();
    let Some(dll) = newest else {
        tracing::warn!("SIXMOON_PIX=1: no PIX installed (WinPixGpuCapturer.dll not found)");
        return;
    };
    let wide: Vec<u16> = dll.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: a plain load of Microsoft's capturer, by its full path.
    let module = unsafe { windows_sys::Win32::System::LibraryLoader::LoadLibraryW(wide.as_ptr()) };
    if module.is_null() {
        tracing::warn!(dll = %dll.display(), "SIXMOON_PIX=1: PIX's capturer did not load");
        return;
    }
    // SAFETY: the export's documented signature: (file name, frame count) -> HRESULT.
    let f = unsafe { windows_sys::Win32::System::LibraryLoader::GetProcAddress(module, c"CaptureNextFrame".as_ptr().cast()) };
    PIX_CAPTURE.store(f.map_or(0, |f| f as usize), Ordering::Relaxed);
    tracing::info!(dll = %dll.display(), "SIXMOON_PIX=1: PIX's GPU capturer loaded; F8 takes a capture of the next frame");
}

static PIX_CAPTURE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Whether PIX's capturer is loaded (`SIXMOON_PIX=1`): pipelines are then named in the lists
/// with a marker each time one is bound, for a capture to say which pass is which.
pub(crate) fn pix_loaded() -> bool {
    PIX_CAPTURE.load(Ordering::Relaxed) != 0
}

fn capture_pix(n: u32) {
    let f = PIX_CAPTURE.load(Ordering::Relaxed);
    if f == 0 {
        return;
    }
    let Some(dir) = folder() else { return };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let path = dir.join(format!("mark-{n:03}-{now}.wpix"));
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: the capturer's export, called with a path that lives through the call.
    let hr = unsafe {
        let capture: extern "system" fn(*const u16, u32) -> i32 = std::mem::transmute(f);
        capture(wide.as_ptr(), 1)
    };
    tracing::warn!(mark = n, hr, file = %path.display(), "playtest mark: PIX capture of the next frame asked for");
}

/// The folder of the marks' pictures: beside the log (`SIXMOON_LOG_FILE`).
fn folder() -> Option<std::path::PathBuf> {
    let log = std::path::PathBuf::from(std::env::var_os("SIXMOON_LOG_FILE")?);
    let dir = log.parent()?.join("marks");
    std::fs::create_dir_all(&dir).ok()?;
    // The newest 40 pictures (and captures) kept: on for every player, a mark is 15 MB.
    let mut all: Vec<_> = std::fs::read_dir(&dir).into_iter().flatten().flatten().collect();
    all.sort_by_key(|e| e.metadata().and_then(|m| m.modified()).ok());
    let excess = all.len().saturating_sub(40);
    for gone in &all[..excess] {
        let _ = std::fs::remove_file(gone.path());
    }
    Some(dir)
}

/// What the window's client area shows on the screen now, as a bitmap file.
fn save(window: HWND, n: u32) -> Option<std::path::PathBuf> {
    let (width, height, pixels) = grab(window)?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let path = folder()?.join(format!("mark-{n:03}-{now}.bmp"));
    std::fs::write(&path, bitmap_file(width, height, &pixels)).ok()?;
    Some(path)
}

/// The client area's pixels from the screen (BGRA, top row first).
fn grab(window: HWND) -> Option<(u32, u32, Vec<u8>)> {
    // SAFETY: GDI calls on a window of ours and on the screen's device context, each object made
    // here released before the return; the buffer holds the rows GetDIBits writes.
    unsafe {
        let mut rect: RECT = std::mem::zeroed();
        if GetClientRect(window, &mut rect) == 0 {
            return None;
        }
        let mut origin = POINT { x: 0, y: 0 };
        ClientToScreen(window, &mut origin);
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        if w <= 0 || h <= 0 {
            return None;
        }
        let screen = GetDC(std::ptr::null_mut());
        if screen.is_null() {
            return None;
        }
        let memory = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(memory, bitmap);
        let copied = BitBlt(memory, 0, 0, w, h, screen, origin.x, origin.y, SRCCOPY) != 0;
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let mut pixels = vec![0u8; w as usize * h as usize * 4];
        SelectObject(memory, old);
        let rows = if copied {
            GetDIBits(memory, bitmap, 0, h as u32, pixels.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS)
        } else {
            0
        };
        DeleteObject(bitmap);
        DeleteDC(memory);
        ReleaseDC(std::ptr::null_mut(), screen);
        (rows == h).then_some((w as u32, h as u32, pixels))
    }
}

/// A 32-bit top-down BMP file of `pixels` (BGRA rows, top first).
fn bitmap_file(width: u32, height: u32, pixels: &[u8]) -> Vec<u8> {
    let data = (width * height * 4) as usize;
    let mut file = Vec::with_capacity(54 + data);
    file.extend(b"BM");
    file.extend(((54 + data) as u32).to_le_bytes());
    file.extend([0u8; 4]);
    file.extend(54u32.to_le_bytes());
    file.extend(40u32.to_le_bytes());
    file.extend((width as i32).to_le_bytes());
    file.extend((-(height as i32)).to_le_bytes());
    file.extend(1u16.to_le_bytes());
    file.extend(32u16.to_le_bytes());
    file.extend(0u32.to_le_bytes());
    file.extend((data as u32).to_le_bytes());
    file.extend([0u8; 16]);
    file.extend(&pixels[..data.min(pixels.len())]);
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The file's header says what its pixels are.
    #[test]
    fn a_mark_picture_is_a_bitmap() {
        let pixels = vec![7u8; 3 * 2 * 4];
        let file = bitmap_file(3, 2, &pixels);
        assert_eq!(&file[..2], b"BM");
        assert_eq!(u32::from_le_bytes(file[2..6].try_into().unwrap()) as usize, file.len());
        assert_eq!(i32::from_le_bytes(file[18..22].try_into().unwrap()), 3);
        assert_eq!(i32::from_le_bytes(file[22..26].try_into().unwrap()), -2, "rows top first");
        assert_eq!(file.len(), 54 + pixels.len());
    }
}
