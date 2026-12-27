// Monitor the icon host from our UI thread. Never parent to, send private
// messages to, or reposition Explorer. All writes target our own HWNDs.
use crate::{
    placement::{Snapshot, Step},
    shell::wide,
};
use std::{cell::RefCell, ptr::null_mut as nil};
use windows_sys::Win32::{Foundation::*, Graphics::Dwm::*, UI::WindowsAndMessaging::*};
pub const TIMER: usize = 0x44534B54;
const FLAGS: u32 =
    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING;
#[derive(Default)]
struct State {
    marker: HWND,
    host: HWND,
    root: HWND,
    lifted: bool,
    peek: i32,
    last: Snapshot,
    lifts: u32,
    returns: u32,
    restores: u32,
    failures: u32,
    retries: u8,
    reset: bool,
    enabled: bool,
    seen_raised: bool,
    seen_topmost: bool,
    seen_cloaked: bool,
}
thread_local! {static STATE:RefCell<State>=RefCell::new(State::default());}
unsafe fn bottom(w: HWND) -> bool {
    !w.is_null() && SetWindowPos(w, HWND_BOTTOM, 0, 0, 0, 0, FLAGS) != 0
}
unsafe fn peek(w: HWND, on: bool) -> i32 {
    let v = i32::from(on);
    DwmSetWindowAttribute(
        w,
        DWMWA_EXCLUDED_FROM_PEEK as u32,
        (&v as *const i32).cast(),
        4,
    )
}
pub unsafe fn install(w: HWND) {
    let marker = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        wide("STATIC").as_ptr(),
        nil(),
        WS_POPUP,
        0,
        0,
        0,
        0,
        nil(),
        nil(),
        nil(),
        nil(),
    );
    bottom(marker);
    let hr = peek(w, true);
    STATE.with(|cell| {
        *cell.borrow_mut() = State {
            marker,
            peek: hr,
            enabled: true,
            ..Default::default()
        }
    });
    SetTimer(w, TIMER, 160, None);
}
pub unsafe fn shutdown(w: HWND) {
    KillTimer(w, TIMER);
    let old = STATE.with(|cell| cell.take());
    if !old.marker.is_null() {
        DestroyWindow(old.marker);
    }
}
unsafe fn pid(w: HWND) -> u32 {
    let mut id = 0;
    GetWindowThreadProcessId(w, &mut id);
    id
}
unsafe fn discover(root: HWND) -> HWND {
    if root.is_null() {
        return nil();
    }
    let view = wide("SHELLDLL_DefView");
    let worker = wide("WorkerW");
    if !FindWindowExW(root, nil(), view.as_ptr(), nil()).is_null() {
        return root;
    }
    let id = pid(root);
    let mut h = nil();
    for _ in 0..128 {
        h = FindWindowExW(nil(), h, worker.as_ptr(), nil());
        if h.is_null() {
            break;
        }
        if id != 0 && pid(h) == id && !FindWindowExW(h, nil(), view.as_ptr(), nil()).is_null() {
            return h;
        }
    }
    nil()
}
struct Scan {
    host: HWND,
    marker: HWND,
    layer: HWND,
    count: usize,
    s: Snapshot,
}
unsafe extern "system" fn rank(w: HWND, data: LPARAM) -> BOOL {
    let a = &mut *(data as *mut Scan);
    if w == a.host {
        a.s.host = Some(a.count);
    }
    if w == a.marker {
        a.s.marker = Some(a.count)
    }
    if w == a.layer {
        a.s.layer = Some(a.count)
    }

    a.count += 1;
    i32::from(a.s.host.is_none() || a.s.marker.is_none() || a.s.layer.is_none())
}
unsafe fn topmost(w: HWND) -> bool {
    !w.is_null() && (GetWindowLongW(w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST) != 0
}
pub unsafe fn tick(w: HWND) {
    STATE.with(|cell| {
        let Ok(mut st) = cell.try_borrow_mut() else {
            return;
        };
        if !st.enabled || st.marker.is_null() {
            return;
        }
        let root = GetShellWindow();
        if st.reset
            || root != st.root
            || st.host.is_null()
            || IsWindow(st.host) == 0
            || IsWindowVisible(st.host) == 0
            || FindWindowExW(st.host, nil(), wide("SHELLDLL_DefView").as_ptr(), nil()).is_null()
        {
            st.root = root;
            st.host = discover(root);
            st.reset = false;
        }
        let mut cloak = 0u32;
        DwmGetWindowAttribute(w, DWMWA_CLOAKED as u32, (&mut cloak as *mut u32).cast(), 4);
        let mut scan = Scan {
            host: st.host,
            layer: w,
            marker: st.marker,
            count: 0,

            s: Snapshot {
                minimized: IsIconic(w) != 0,
                cloaked: cloak != 0,
                topmost: topmost(st.host),
                ..Default::default()
            },
        };
        if !st.host.is_null() && IsWindowVisible(st.host) != 0 {
            EnumWindows(Some(rank), &mut scan as *mut Scan as isize);
        }
        st.last = scan.s;
        st.seen_raised |= scan.s.raised();
        st.seen_topmost |= scan.s.topmost;
        st.seen_cloaked |= scan.s.cloaked;
        let step = scan.s.correction(st.lifted);
        if step == Step::Wait {
            st.retries = 0;
            return;
        }
        // Back off if a competing desktop manager keeps reversing the change.
        st.retries = st.retries.wrapping_add(1);
        if st.retries > 3 && st.retries % 20 != 0 {
            return;
        }
        let success = match step {
            Step::Restore => {
                ShowWindow(w, SW_SHOWNOACTIVATE);
                st.restores += 1;
                IsIconic(w) == 0
            }
            Step::Lower => {
                let ok = bottom(w);
                if ok {
                    st.lifted = false;
                    st.returns += 1;
                }
                ok
            }
            Step::Raise => {
                // Insert immediately above the icon host in the regular window band.
                // HWND_TOP here does not set the always-on-top flag.
                // EnumWindows may omit non-desktop application surfaces.
                let prior = GetWindow(st.host, GW_HWNDPREV);
                let after = if prior.is_null() || topmost(prior) {
                    HWND_TOP
                } else {
                    prior
                };
                let ok = prior != w
                    && IsWindow(st.host) != 0
                    && GetWindow(st.host, GW_HWNDPREV) == prior
                    && SetWindowPos(w, after, 0, 0, 0, 0, FLAGS) != 0;
                if ok {
                    st.lifts += 1;
                    st.lifted = true;
                }
                ok
            }
            Step::Wait => true,
        };
        if !success {
            st.failures += 1
        }
    });
}
pub fn shell_changed() {
    STATE.with(|s| {
        if let Ok(mut st) = s.try_borrow_mut() {
            st.reset = true;
        }
    });
}
pub fn status() -> String {
    STATE.with(|cell|{
 let Ok(st)=cell.try_borrow()else{return "Refreshing".into()};
 let host=if st.last.host.is_none(){"Unavailable"}else if st.root==st.host{"Shell window"}else{"WorkerW"};
 format!("Desktop protection: {}\nIcon host: {}\nPeek setting: 0x{:08X}\nDesktop raised: {}    Host topmost: {}\nMinimized: {}    Cloaked: {}\nLayer lifts: {}    Returns: {}\nRestores: {}    Failed changes: {}\nSeen since launch: raised {} / topmost {} / cloaked {}",
 if st.enabled{"on"}else{"off"},host,st.peek,st.last.raised(),st.last.topmost,st.last.minimized,st.last.cloaked,st.lifts,st.returns,st.restores,st.failures,st.seen_raised,st.seen_topmost,st.seen_cloaked)
 })
}
pub unsafe fn toggle(w: HWND) {
    STATE.with(|cell| {
        let Ok(mut st) = cell.try_borrow_mut() else {
            return;
        };
        st.enabled = !st.enabled;
        st.peek = peek(w, st.enabled);
        st.lifted = false;
        bottom(w);
        bottom(st.marker);
        st.reset = true;
    });
}
