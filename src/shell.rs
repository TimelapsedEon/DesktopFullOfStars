use std::{
    path::{Path, PathBuf},
    ptr::null_mut as nil,
    sync::atomic::{AtomicUsize, Ordering},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::Com::*,
    UI::{Controls::Dialogs::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
pub const TITLE: &str = "Desktop Full of Stars";
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub fn notice(s: &str) {
    unsafe {
        MessageBoxW(
            nil(),
            wide(s).as_ptr(),
            wide(TITLE).as_ptr(),
            MB_ICONINFORMATION,
        );
    }
}
pub fn data() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA"))
        .join("DesktopFullOfStars")
}
pub fn launch(path: &str, args: &str, cwd: &str) {
    unsafe {
        let dir = wide(cwd);
        if ShellExecuteW(
            nil(),
            nil(),
            wide(path).as_ptr(),
            wide(args).as_ptr(),
            if cwd.is_empty() { nil() } else { dir.as_ptr() },
            SW_SHOWNORMAL,
        ) as isize
            <= 32
        {
            notice(&format!("Cannot open {path}."))
        }
    }
}
pub fn pick(folder: bool) -> Option<String> {
    unsafe {
        let mut buf = [0u16; 32768];
        if folder {
            let mut b: BROWSEINFOW = std::mem::zeroed();
            b.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE;
            let p = SHBrowseForFolderW(&b);
            if p.is_null() {
                return None;
            }
            let ok = SHGetPathFromIDListW(p, buf.as_mut_ptr());
            CoTaskMemFree(p.cast());
            if ok == 0 {
                return None;
            }
        } else {
            let mut o: OPENFILENAMEW = std::mem::zeroed();
            o.lStructSize = size_of::<OPENFILENAMEW>() as _;
            o.lpstrFile = buf.as_mut_ptr();
            o.nMaxFile = buf.len() as _;
            o.Flags =
                OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_DONTADDTORECENT | OFN_NODEREFERENCELINKS;
            if GetOpenFileNameW(&mut o) == 0 {
                return None;
            }
        }
        Some(String::from_utf16_lossy(
            &buf[..buf.iter().position(|&x| x == 0)?],
        ))
    }
}
pub fn apply_wallpaper(path: &Path) {
    unsafe {
        if SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            wide(&path.to_string_lossy()).as_mut_ptr().cast(),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        ) == 0
        {
            notice("Windows declined the wallpaper change.")
        }
    }
}
pub fn work() -> RECT {
    unsafe {
        let mut r = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut RECT as _, 0);
        r
    }
}
pub fn cursor() -> (i32, i32, bool, bool) {
    unsafe {
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        let mut buf = [0u16; 128];
        let root = GetAncestor(WindowFromPoint(p), GA_ROOT);
        let n = GetClassNameW(root, buf.as_mut_ptr(), 128);
        let desktop = matches!(
            String::from_utf16_lossy(&buf[..n as usize]).as_str(),
            "Progman" | "WorkerW"
        );
        (p.x, p.y, desktop, GetAsyncKeyState(VK_LBUTTON as i32) < 0)
    }
}
pub static ACTION: AtomicUsize = AtomicUsize::new(0);
const TRAY: u32 = WM_APP + 110;
const REQUEST: u32 = WM_APP + 111;
unsafe extern "system" fn callback(
    w: HWND,
    msg: u32,
    a: WPARAM,
    b: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    // Winit rewrites extended styles when toggling click-through.
    // Preserve the tool-window flag and prevent activation raising the layer over apps.
    if w as usize == LAYER.load(Ordering::Acquire) && b != 0 {
        if msg == WM_STYLECHANGING && a as i32 == GWL_EXSTYLE {
            let style = &mut *(b as *mut STYLESTRUCT);
            style.styleNew = (style.styleNew | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW;
        }
        if msg == WM_WINDOWPOSCHANGING {
            let pos = &mut *(b as *mut WINDOWPOS);
            if pos.hwndInsertAfter == HWND_TOP {
                pos.flags |= SWP_NOZORDER;
            }
        }
    }
    if msg == REQUEST {
        if (1..=6).contains(&a) {
            ACTION.store(a, Ordering::Release)
        }
        return 0;
    }
    if msg == TRAY {
        if b == WM_LBUTTONUP as isize {
            ACTION.store(5, Ordering::Release)
        }
        if b == WM_RBUTTONUP as isize {
            let m = CreatePopupMenu();
            for (i, s) in LABELS.iter().chain(["Quit"].iter()).enumerate() {
                AppendMenuW(m, MF_STRING, i + 1, wide(s).as_ptr());
            }
            let (x, y, ..) = cursor();
            SetForegroundWindow(w);
            let k = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, 0, w, nil());
            DestroyMenu(m);
            ACTION.store(if k == 7 { 8 } else { k as usize }, Ordering::Release);
        }
        return 0;
    }
    DefSubclassProc(w, msg, a, b)
}
pub const LABELS: [&str; 6] = [
    "Create Star – File",
    "Create Star – Folder",
    "Create Star – Command",
    "Create Star – Container",
    "Settings",
    "Toggle constellations",
];
pub fn tray(hwnd: usize, add: bool) {
    unsafe {
        let mut d: NOTIFYICONDATAW = std::mem::zeroed();
        d.cbSize = size_of::<NOTIFYICONDATAW>() as _;
        d.hWnd = hwnd as _;
        d.uID = 1;
        if add {
            SetWindowSubclass(d.hWnd, Some(callback), 1, 0);
            d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            d.uCallbackMessage = TRAY;
            d.hIcon = LoadIconW(nil(), IDI_APPLICATION);
            let s = wide(TITLE);
            d.szTip[..s.len()].copy_from_slice(&s);
        }
        Shell_NotifyIconW(if add { NIM_ADD } else { NIM_DELETE }, &d);
    }
}
pub fn start() -> bool {
    unsafe {
        let k = std::env::args()
            .nth(1)
            .and_then(|s| s.strip_prefix("--menu=")?.parse::<usize>().ok())
            .unwrap_or(0);
        let h = FindWindowW(nil(), wide(TITLE).as_ptr());
        if !h.is_null() {
            PostMessageW(h, REQUEST, if k == 0 { 5 } else { k }, 0);
            ShowWindow(h, SW_RESTORE);
            SetForegroundWindow(h);
            return false;
        }
        ACTION.store(k, Ordering::Release);
        true
    }
}
pub fn integrate(add: bool) -> std::io::Result<()> {
    use windows_sys::Win32::System::Registry::*;
    const KEY: &str = r"Software\Classes\DesktopBackground\shell\DesktopFullOfStars";
    fn result(code: u32) -> std::io::Result<()> {
        if code == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(std::io::Error::from_raw_os_error(code as i32))
        }
    }
    fn set(path: &str, name: &str, value: &str) -> std::io::Result<()> {
        let bytes = wide(value);
        unsafe {
            let mut handle = nil();
            result(RegCreateKeyExW(
                HKEY_CURRENT_USER,
                wide(path).as_ptr(),
                0,
                nil(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                nil(),
                &mut handle,
                nil(),
            ))?;
            let code = RegSetValueExW(
                handle,
                wide(name).as_ptr(),
                0,
                REG_SZ,
                bytes.as_ptr().cast(),
                (bytes.len() * 2) as u32,
            );
            RegCloseKey(handle);
            result(code)
        }
    }
    if add {
        let exe = std::env::current_exe()?;
        set(KEY, "MUIVerb", "Constellation Desktop")?;
        set(KEY, "SubCommands", "")?;
        for (idx, label) in LABELS.iter().enumerate() {
            let sub = format!(r"{KEY}\shell\{idx}");
            set(&sub, "", label)?;
            set(
                &format!(r"{sub}\command"),
                "",
                &format!(r#""{}" --menu={}"#, exe.display(), idx + 1),
            )?;
        }
    } else {
        let code = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(KEY).as_ptr()) };
        if code != ERROR_FILE_NOT_FOUND {
            result(code)?
        }
    }
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, nil(), nil()) }
    Ok(())
}
pub fn native_menu(hwnd: usize, path: &str) -> windows::core::Result<()> {
    unsafe {
        use windows::{
            core::PCWSTR,
            Win32::{
                Foundation::HWND,
                UI::{
                    Shell::{
                        IContextMenu, IShellFolder, SHBindToParent, SHParseDisplayName,
                        CMINVOKECOMMANDINFO,
                    },
                    WindowsAndMessaging::HMENU,
                },
            },
        };
        let owner = HWND(hwnd as _);
        let mut pidl = nil();
        let mut child = nil();
        SHParseDisplayName(PCWSTR(wide(path).as_ptr()), None, &mut pidl, 0, None)?;
        let result = (|| {
            let folder: IShellFolder = SHBindToParent(pidl, Some(&mut child))?;
            let menu: IContextMenu = folder.GetUIObjectOf(owner, &[child], None)?;
            let m = CreatePopupMenu();
            let res = menu.QueryContextMenu(HMENU(m), 0, 1, 0x6fff, 0);
            let (x, y, ..) = cursor();
            let k = if res.is_ok() {
                TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, 0, owner.0, nil())
            } else {
                0
            };
            DestroyMenu(m);
            res?;
            if k > 0 {
                let mut ci = CMINVOKECOMMANDINFO::default();
                ci.cbSize = size_of::<CMINVOKECOMMANDINFO>() as _;
                ci.hwnd = owner;
                ci.lpVerb = windows::core::PCSTR((k - 1) as usize as _);
                ci.nShow = 1;
                menu.InvokeCommand(&ci)?;
            }
            Ok(())
        })();
        CoTaskMemFree(pidl.cast());
        result
    }
}
pub fn icon(path: &str) -> Option<eframe::egui::ColorImage> {
    unsafe {
        let mut info: SHFILEINFOW = std::mem::zeroed();
        if SHGetFileInfoW(
            wide(path).as_ptr(),
            0,
            &mut info,
            size_of::<SHFILEINFOW>() as _,
            SHGFI_ICON,
        ) == 0
        {
            return None;
        }
        let dc = CreateCompatibleDC(nil());
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as _;
        bi.bmiHeader.biWidth = 32;
        bi.bmiHeader.biHeight = -32;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        let mut bits = nil();
        let bm = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, nil(), 0);
        let mut img = None;
        if !bits.is_null() {
            let old = SelectObject(dc, bm);
            std::ptr::write_bytes(bits as *mut u8, 0, 4096);
            DrawIconEx(dc, 0, 0, info.hIcon, 32, 32, 0, nil(), DI_NORMAL);
            GdiFlush();
            let pixels = std::slice::from_raw_parts_mut(bits as *mut u8, 4096);
            for px in pixels.chunks_exact_mut(4) {
                px.swap(0, 2)
            }
            img = Some(eframe::egui::ColorImage::from_rgba_premultiplied(
                [32, 32],
                pixels,
            ));
            SelectObject(dc, old);
        }
        DeleteObject(bm);
        DeleteDC(dc);
        DestroyIcon(info.hIcon);
        img
    }
}
pub fn sta() {
    unsafe {
        CoInitializeEx(nil(), COINIT_APARTMENTTHREADED as _);
    }
}
pub fn double_time() -> u32 {
    unsafe { GetDoubleClickTime() }
}
// The desktop passes clicks through to Explorer. Observe transitions without
// drawing the whole surface at a fixed frame rate while the pointer is idle.
pub fn monitor(on: bool, ctx: eframe::egui::Context) {
    static GENERATION: AtomicUsize = AtomicUsize::new(0);
    let id = GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
    if on {
        std::thread::spawn(move || {
            let mut last = cursor();
            let mut right = false;
            while GENERATION.load(Ordering::Relaxed) == id {
                std::thread::sleep(std::time::Duration::from_millis(14));
                let now = cursor();
                let pressed = unsafe { GetAsyncKeyState(VK_RBUTTON as i32) < 0 };
                if pressed && !right {
                    if let Ok(mut origin) = ORIGIN.lock() {
                        *origin = now.2.then(|| (std::time::Instant::now(), now.0, now.1));
                    }
                }
                right = pressed;
                if now != last && (now.2 || last.2 || now.3 != last.3) {
                    ctx.request_repaint();
                }
                last = now;
            }
        });
    }
}

static LAYER: AtomicUsize = AtomicUsize::new(0);
pub fn tool_window(hwnd: usize) {
    unsafe {
        let w = hwnd as HWND;
        LAYER.store(hwnd, Ordering::Release);
        let style = GetWindowLongW(w, GWL_EXSTYLE) as u32;
        SetWindowLongW(
            w,
            GWL_EXSTYLE,
            ((style | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW) as i32,
        );
        SetWindowPos(
            w,
            HWND_BOTTOM,
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE,
        );
    }
}
static ORIGIN: std::sync::Mutex<Option<(std::time::Instant, i32, i32)>> =
    std::sync::Mutex::new(None);
pub fn menu_origin() -> Option<(i32, i32)> {
    let (time, x, y) = ORIGIN.lock().ok()?.take()?;
    (time.elapsed().as_secs() < 30).then_some((x, y))
}
pub fn client_cursor(hwnd: usize) -> (i32, i32) {
    unsafe {
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        ScreenToClient(hwnd as _, &mut p);
        (p.x, p.y)
    }
}
