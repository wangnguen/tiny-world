//! Tự ẩn pet khi màn hình pet đang ở có app toàn màn hình (game, video, trình chiếu) đang hiện, hết thì hiện lại.
//!
//! Xét theo từng màn hình và theo thứ tự chồng cửa sổ, không theo cửa sổ đang có focus: video toàn màn hình vẫn phủ
//! màn hình khi cửa sổ chat nhỏ bật lên trên nó, khi bấm taskbar hay bấm sang màn hình khác. Cửa sổ phóng to còn thanh
//! tiêu đề không tính, kể cả khi phủ kín màn hình (taskbar tự ẩn, màn hình phụ không có taskbar); phóng to mà bỏ viền
//! (cách WPF, WinForms làm toàn màn hình) thì vẫn tính.
//!
//! Windows báo mỗi khi cửa sổ đổi focus, thu nhỏ, mở, đóng, ẩn, hiện, đổi thứ tự chồng (`SetWinEventHook`) thì xét lại
//! ngay. Bật toàn màn hình tại chỗ (bấm F trên YouTube) chỉ đổi khung cửa sổ, mà hook việc đổi khung thì bị gọi mỗi lần
//! chuột nhích, nên cứ `QUICK` lại xem khung của cửa sổ đang focus (rất nhẹ), khác thì xét lại; `FULL` xét lại hết.

use crate::geometry::PhysicalRect;
use std::thread;
use std::time::{Duration, Instant};

/// Xem khung cửa sổ đang focus mỗi chừng này.
const QUICK: Duration = Duration::from_millis(250);
/// Không có gì đổi thì cứ chừng này xét lại hết một lần, phòng khi sót event.
const FULL: Duration = Duration::from_secs(2);
/// Hai lần xét cách nhau ít nhất chừng này: mở hay đóng app báo cả loạt event.
const MIN_INTERVAL: Duration = Duration::from_millis(30);

/// Một cửa sổ cấp cao đang hiện, toạ độ desktop theo pixel vật lý.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layer {
    pub rect: PhysicalRect,
    /// Phóng to còn thanh tiêu đề.
    pub maximized: bool,
}

/// Một màn hình, toạ độ desktop theo pixel vật lý.
#[derive(Debug, Clone, PartialEq)]
pub struct Monitor {
    /// Tên thiết bị (`\\.\DISPLAY1`), như `Display::name`.
    pub name: String,
    pub monitor: PhysicalRect,
    pub work_area: PhysicalRect,
}

/// Tên các màn hình đang có app toàn màn hình hiện lên, theo thứ tự `monitors`. `layers` xếp từ trên xuống dưới.
pub fn fullscreen_monitors(layers: &[Layer], monitors: &[Monitor]) -> Vec<String> {
    monitors
        .iter()
        .filter(|m| fullscreen_on(layers, m))
        .map(|m| m.name.clone())
        .collect()
}

/// Xét các cửa sổ trên màn hình `m` từ trên xuống: cửa sổ đầu tiên phủ hết vùng làm việc quyết định. Nó phủ kín cả
/// chỗ taskbar và không phải cửa sổ phóng to thì là toàn màn hình; phóng to hay chỉ phủ vùng làm việc thì nó che mọi
/// thứ bên dưới, không còn app toàn màn hình nào lộ ra. Cửa sổ nhỏ hơn (chat, thông báo, cửa sổ thường) thì bỏ qua.
fn fullscreen_on(layers: &[Layer], m: &Monitor) -> bool {
    layers
        .iter()
        .find(|layer| covers(layer.rect, m.work_area))
        .is_some_and(|layer| !layer.maximized && covers(layer.rect, m.monitor))
}

fn covers(outer: PhysicalRect, inner: PhysicalRect) -> bool {
    let right = |r: PhysicalRect| i64::from(r.x) + i64::from(r.width);
    let bottom = |r: PhysicalRect| i64::from(r.y) + i64::from(r.height);
    outer.x <= inner.x && outer.y <= inner.y && right(outer) >= right(inner) && bottom(outer) >= bottom(inner)
}

/// Theo dõi trong một luồng nền; tập màn hình đang toàn màn hình đổi thì gọi `changed` với tên các màn hình đó.
pub fn spawn(mut changed: impl FnMut(Vec<String>) + Send + 'static) {
    thread::spawn(move || {
        win32::init();
        let _hooks = win32::Hooks::install();
        let mut last: Vec<String> = Vec::new();
        let mut focus = win32::focus();
        let mut checked: Option<Instant> = None;
        loop {
            let now = Instant::now();
            let due = checked.map_or(true, |at| {
                let since = now - at;
                since >= FULL || (since >= MIN_INTERVAL && win32::dirty())
            });
            let next_focus = win32::focus();
            if !due && next_focus == focus {
                win32::wait(if win32::dirty() { MIN_INTERVAL } else { QUICK });
                continue;
            }
            focus = next_focus;
            win32::clear_dirty();
            checked = Some(now);
            let busy = fullscreen_monitors(&win32::layers(), &win32::monitors());
            if busy != last {
                last.clone_from(&busy);
                changed(busy);
            }
        }
    });
}

#[cfg(windows)]
mod win32 {
    use super::{Layer, Monitor};
    use crate::geometry::PhysicalRect;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;
    use windows_sys::core::BOOL;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
    };
    use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, EnumWindows, GetAncestor, GetClassNameW, GetForegroundWindow, GetWindowLongPtrW,
        GetWindowRect, IsIconic, IsWindowVisible, IsZoomed, MsgWaitForMultipleObjects, PeekMessageW, CHILDID_SELF,
        EVENT_OBJECT_CLOAKED, EVENT_OBJECT_CREATE, EVENT_OBJECT_DESTROY, EVENT_OBJECT_REORDER, EVENT_OBJECT_UNCLOAKED,
        EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MOVESIZEEND,
        GA_ROOT, GWL_EXSTYLE, GWL_STYLE, MSG, OBJID_WINDOW, PM_REMOVE, QS_ALLINPUT, WINEVENT_OUTOFCONTEXT,
        WS_CAPTION, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
    };

    /// Có cửa sổ vừa đổi, chưa xét lại.
    static DIRTY: AtomicBool = AtomicBool::new(true);

    /// Không theo dõi việc đổi khung (`EVENT_OBJECT_LOCATIONCHANGE`): con trỏ chuột cũng báo event đó mỗi lần nhích,
    /// đang chơi game thì luồng này bị đánh thức liên tục.
    const EVENTS: [(u32, u32); 5] = [
        (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
        (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
        (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
        // Tạo, huỷ, hiện, ẩn, đổi thứ tự chồng.
        (EVENT_OBJECT_CREATE, EVENT_OBJECT_REORDER),
        // Cửa sổ UWP ẩn/hiện, chuyển desktop ảo.
        (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
    ];

    /// Desktop, taskbar, Start, tìm kiếm, trung tâm thông báo, Alt-Tab: thuộc Windows, không phải app toàn màn hình
    /// (Alt-Tab phủ cả màn hình trong lúc chọn cửa sổ).
    const SHELL_CLASSES: [&str; 9] = [
        "Progman",
        "WorkerW",
        "Shell_TrayWnd",
        "Shell_SecondaryTrayWnd",
        "Windows.UI.Core.CoreWindow",
        "MultitaskingViewFrame",
        "XamlExplorerHostIslandWindow",
        "ForegroundStaging",
        "TaskListThumbnailWnd",
    ];

    pub fn init() {
        DIRTY.store(true, Ordering::Relaxed);
    }

    pub fn dirty() -> bool {
        DIRTY.load(Ordering::Relaxed)
    }

    pub fn clear_dirty() {
        DIRTY.store(false, Ordering::Relaxed);
    }

    /// Các hook đang gắn, chạy trên luồng gọi `install` (luồng đó phải gọi `wait`); bỏ đi (drop) thì gỡ.
    pub struct Hooks(Vec<HWINEVENTHOOK>);

    impl Hooks {
        pub fn install() -> Self {
            let mut hooks = Vec::with_capacity(EVENTS.len());
            for (min, max) in EVENTS {
                // SAFETY: `on_event` đúng chữ ký WINEVENTPROC; WINEVENT_OUTOFCONTEXT không cần DLL.
                let hook = unsafe {
                    SetWinEventHook(min, max, std::ptr::null_mut(), Some(on_event), 0, 0, WINEVENT_OUTOFCONTEXT)
                };
                if hook.is_null() {
                    log!("Không theo dõi được cửa sổ toàn màn hình (event {min:#x}–{max:#x}).");
                } else {
                    hooks.push(hook);
                }
            }
            Self(hooks)
        }
    }

    impl Drop for Hooks {
        fn drop(&mut self) {
            for hook in self.0.drain(..) {
                // SAFETY: `hook` do SetWinEventHook trả về trên chính luồng này, chưa gỡ lần nào.
                unsafe { UnhookWinEvent(hook) };
            }
        }
    }

    unsafe extern "system" fn on_event(
        _hook: HWINEVENTHOOK,
        event: u32,
        hwnd: HWND,
        id_object: i32,
        id_child: i32,
        _thread: u32,
        _time: u32,
    ) {
        if hwnd.is_null() || id_object != OBJID_WINDOW || id_child != CHILDID_SELF as i32 {
            return;
        }
        // Chỉ cần cửa sổ cấp cao nhất. Cửa sổ vừa bị huỷ thì không hỏi được nữa nên luôn tính.
        // SAFETY: GetAncestor chỉ đọc, HWND không hợp lệ thì trả về null.
        if event != EVENT_OBJECT_DESTROY && unsafe { GetAncestor(hwnd, GA_ROOT) } != hwnd {
            return;
        }
        DIRTY.store(true, Ordering::Relaxed);
    }

    /// Chờ event hoặc hết `timeout`, rồi xử lý hết message đang chờ (hook được gọi trong lúc này).
    pub fn wait(timeout: Duration) {
        let ms = u32::try_from(timeout.as_millis()).unwrap_or(u32::MAX).max(1);
        // SAFETY: không truyền handle nào; MSG là biến cục bộ hợp lệ.
        unsafe {
            MsgWaitForMultipleObjects(0, std::ptr::null(), 0, ms, QS_ALLINPUT);
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&msg);
            }
        }
    }

    /// Cửa sổ đang focus và khung, trạng thái của nó: đổi thì xét lại (bật, tắt toàn màn hình tại chỗ).
    pub fn focus() -> (isize, [i32; 4], bool) {
        // SAFETY: chỉ đọc thông tin cửa sổ; `r` là biến cục bộ hợp lệ.
        unsafe {
            let hwnd = GetForegroundWindow();
            let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            if !hwnd.is_null() {
                GetWindowRect(hwnd, &mut r);
            }
            let zoomed = !hwnd.is_null() && IsZoomed(hwnd) != 0;
            (hwnd as isize, [r.left, r.top, r.right, r.bottom], zoomed)
        }
    }

    /// Cửa sổ cấp cao đang hiện, xếp từ trên xuống dưới theo thứ tự chồng.
    pub fn layers() -> Vec<Layer> {
        let mut layers: Vec<Layer> = Vec::new();
        // SAFETY: `collect` chỉ dùng `lparam` như con trỏ tới `layers`, còn sống suốt lúc EnumWindows chạy.
        unsafe { EnumWindows(Some(collect), &mut layers as *mut Vec<Layer> as LPARAM) };
        layers
    }

    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: `layers` truyền con trỏ tới `Vec<Layer>`.
        let layers = unsafe { &mut *(lparam as *mut Vec<Layer>) };
        layers.extend(inspect(hwnd));
        1
    }

    fn inspect(hwnd: HWND) -> Option<Layer> {
        // SAFETY: các hàm dưới chỉ đọc thông tin của `hwnd`, handle hỏng thì trả về lỗi/0.
        unsafe {
            if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
                return None;
            }
            // Cửa sổ công cụ (tooltip, menu, overlay của app khác, kể cả overlay của pet) và cửa sổ để chuột đi xuyên.
            let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            if ex_style & (WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT) != 0 {
                return None;
            }
            let mut cloaked: u32 = 0;
            let ok = DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED as u32,
                (&mut cloaked as *mut u32).cast::<c_void>(),
                size_of::<u32>() as u32,
            ) >= 0;
            if ok && cloaked != 0 {
                return None;
            }
            let mut class = [0u16; 64];
            let len = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
            let class = String::from_utf16_lossy(&class[..usize::try_from(len).unwrap_or(0)]);
            if SHELL_CLASSES.contains(&class.as_str()) {
                return None;
            }
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
            let maximized = IsZoomed(hwnd) != 0 && style & WS_CAPTION == WS_CAPTION;
            frame(hwnd).map(|rect| Layer { rect, maximized })
        }
    }

    /// Khung nhìn thấy của cửa sổ. `GetWindowRect` trên Windows 10/11 tính cả viền kéo giãn trong suốt (khoảng 7 px
    /// mỗi bên, cửa sổ phóng to tràn sang màn hình bên cạnh) nên hỏi DWM trước.
    unsafe fn frame(hwnd: HWND) -> Option<PhysicalRect> {
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        // SAFETY: `r` là biến cục bộ đúng kích thước truyền vào.
        let dwm = unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS as u32,
                (&mut r as *mut RECT).cast::<c_void>(),
                size_of::<RECT>() as u32,
            )
        } >= 0;
        // SAFETY: như trên.
        if !dwm && unsafe { GetWindowRect(hwnd, &mut r) } == 0 {
            return None;
        }
        Some(physical(r)).filter(|p| p.width > 0 && p.height > 0)
    }

    fn physical(r: RECT) -> PhysicalRect {
        PhysicalRect {
            x: r.left,
            y: r.top,
            width: u32::try_from(r.right - r.left).unwrap_or(0),
            height: u32::try_from(r.bottom - r.top).unwrap_or(0),
        }
    }

    /// Mọi màn hình đang cắm.
    pub fn monitors() -> Vec<Monitor> {
        unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
            // SAFETY: `data` là con trỏ tới Vec do `monitors` truyền vào, còn sống suốt lúc liệt kê.
            let list = unsafe { &mut *(data as *mut Vec<Monitor>) };
            // SAFETY: MONITORINFOEXW toàn số và mảng, giá trị 0 hợp lệ.
            let mut info: MONITORINFOEXW = unsafe { std::mem::zeroed() };
            info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            // SAFETY: `info` đủ chỗ cho MONITORINFOEXW như `cbSize` báo.
            if unsafe { GetMonitorInfoW(monitor, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO) } != 0 {
                let name = String::from_utf16_lossy(&info.szDevice);
                list.push(Monitor {
                    name: name.trim_end_matches('\0').to_owned(),
                    monitor: physical(info.monitorInfo.rcMonitor),
                    work_area: physical(info.monitorInfo.rcWork),
                });
            }
            1
        }
        let mut list: Vec<Monitor> = Vec::new();
        // SAFETY: `each` chỉ dùng `data` như con trỏ tới `list`, còn sống suốt lúc liệt kê.
        unsafe {
            EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(each), &mut list as *mut Vec<Monitor> as LPARAM)
        };
        list
    }
}

#[cfg(not(windows))]
mod win32 {
    use super::{Layer, Monitor};
    use std::time::Duration;

    pub fn init() {}
    pub fn dirty() -> bool {
        false
    }
    pub fn clear_dirty() {}
    pub struct Hooks;
    impl Hooks {
        pub fn install() -> Self {
            Self
        }
    }
    pub fn wait(timeout: Duration) {
        std::thread::sleep(timeout);
    }
    pub fn focus() -> (isize, [i32; 4], bool) {
        (0, [0; 4], false)
    }
    pub fn layers() -> Vec<Layer> {
        Vec::new()
    }
    pub fn monitors() -> Vec<Monitor> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: i32, y: i32, width: u32, height: u32) -> PhysicalRect {
        PhysicalRect { x, y, width, height }
    }

    fn window(x: i32, y: i32, width: u32, height: u32) -> Layer {
        Layer { rect: rect(x, y, width, height), maximized: false }
    }

    /// Hai màn hình 1920×1080 cạnh nhau, taskbar cao 40 ở màn hình chính, màn hình phụ taskbar tự ẩn.
    fn monitors() -> Vec<Monitor> {
        vec![
            Monitor { name: "A".into(), monitor: rect(0, 0, 1920, 1080), work_area: rect(0, 0, 1920, 1040) },
            Monitor { name: "B".into(), monitor: rect(1920, 0, 1920, 1080), work_area: rect(1920, 0, 1920, 1080) },
        ]
    }

    const VIDEO: Layer = Layer { rect: PhysicalRect { x: 0, y: 0, width: 1920, height: 1080 }, maximized: false };

    #[test]
    fn video_toan_man_hinh_chi_an_pet_o_man_hinh_do() {
        assert_eq!(fullscreen_monitors(&[VIDEO], &monitors()), ["A"]);
        let on_b = window(1920, 0, 1920, 1080);
        assert_eq!(fullscreen_monitors(&[on_b], &monitors()), ["B"]);
        // Game kéo dài qua cả hai màn hình.
        assert_eq!(fullscreen_monitors(&[window(0, 0, 3840, 1080)], &monitors()), ["A", "B"]);
    }

    #[test]
    fn cua_so_nho_hay_cua_so_o_man_hinh_khac_de_len_video_van_tinh_la_toan_man_hinh() {
        let chat = window(200, 200, 420, 300);
        let other = window(2100, 100, 1200, 800);
        assert_eq!(fullscreen_monitors(&[chat, other, VIDEO], &monitors()), ["A"]);
    }

    #[test]
    fn cua_so_phong_to_de_len_video_thi_khong_con_toan_man_hinh() {
        // Phóng to bình thường: khung DWM vừa bằng vùng làm việc.
        let maximized = Layer { rect: rect(0, 0, 1920, 1040), maximized: true };
        assert!(fullscreen_monitors(&[maximized, VIDEO], &monitors()).is_empty());
        // Cửa sổ không viền phủ hết vùng làm việc (không phủ chỗ taskbar) cũng che video bên dưới.
        assert!(fullscreen_monitors(&[window(0, 0, 1920, 1040), VIDEO], &monitors()).is_empty());
    }

    #[test]
    fn phong_to_con_thanh_tieu_de_phu_kin_man_hinh_khong_phai_toan_man_hinh() {
        // Màn hình B taskbar tự ẩn: cửa sổ phóng to phủ kín cả màn hình.
        let maximized = Layer { rect: rect(1920, 0, 1920, 1080), maximized: true };
        assert!(fullscreen_monitors(&[maximized], &monitors()).is_empty());
        // Bỏ viền rồi phóng to (WPF, WinForms) thì vẫn là toàn màn hình.
        assert_eq!(fullscreen_monitors(&[window(1920, 0, 1920, 1080)], &monitors()), ["B"]);
    }

    #[test]
    fn cua_so_chi_gan_kin_man_hinh_hay_lech_thi_khong_tinh() {
        assert!(fullscreen_monitors(&[window(0, 0, 1920, 1079)], &monitors()).is_empty());
        assert!(fullscreen_monitors(&[window(10, 0, 1920, 1080)], &monitors()).is_empty());
        assert!(fullscreen_monitors(&[], &monitors()).is_empty());
    }
}
