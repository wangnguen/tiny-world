//! Tên event Rust gửi cho frontend, khớp `EVENTS` trong packages/core/src/protocol.ts, và `Host`: nơi các
//! luồng nền (thời tiết, giờ ngồi máy, cập nhật, danh sách cửa sổ) gửi event tới.

use crate::activity::Reminder;
use crate::update::{UpdateInfo, UpdateProgress};
use crate::voice::VoiceState;
use crate::weather::{Failure, Report};
use crate::window_list::WindowList;
use serde_json::Value;

/// Event một luồng nền gửi đi.
#[derive(Debug, Clone)]
pub enum Event {
    WeatherChanged(Option<Report>),
    WeatherFailed(Failure),
    ActivityChanged(bool),
    Reminder(Reminder),
    UpdateAvailable(UpdateInfo),
    UpdateProgress(UpdateProgress),
    VoiceProgress(UpdateProgress),
    VoiceStateChanged(VoiceState),
    WindowsChanged(WindowList),
}

impl Event {
    /// Tên event phía frontend.
    pub fn name(&self) -> &'static str {
        match self {
            Self::WeatherChanged(_) => WEATHER_CHANGED,
            Self::WeatherFailed(_) => WEATHER_FAILED,
            Self::ActivityChanged(_) => ACTIVITY_CHANGED,
            Self::Reminder(_) => REMINDER,
            Self::UpdateAvailable(_) => UPDATE_AVAILABLE,
            Self::UpdateProgress(_) => UPDATE_PROGRESS,
            Self::VoiceProgress(_) => VOICE_PROGRESS,
            Self::VoiceStateChanged(_) => VOICE_STATE_CHANGED,
            Self::WindowsChanged(_) => WINDOWS_CHANGED,
        }
    }

    /// Chỉ overlay cần (giờ ngồi máy, lời nhắc, cửa sổ); còn lại gửi mọi cửa sổ (Cài đặt cũng hiện).
    pub fn overlay_only(&self) -> bool {
        matches!(self, Self::ActivityChanged(_) | Self::Reminder(_) | Self::WindowsChanged(_))
    }

    /// Payload dạng JSON như frontend nhận.
    pub fn payload(&self) -> Value {
        let value = match self {
            Self::WeatherChanged(report) => serde_json::to_value(report),
            Self::WeatherFailed(failure) => serde_json::to_value(failure),
            Self::ActivityChanged(busy) => serde_json::to_value(busy),
            Self::Reminder(reminder) => serde_json::to_value(reminder),
            Self::UpdateAvailable(info) => serde_json::to_value(info),
            Self::UpdateProgress(progress) => serde_json::to_value(progress),
            Self::VoiceProgress(progress) => serde_json::to_value(progress),
            Self::VoiceStateChanged(state) => serde_json::to_value(state),
            Self::WindowsChanged(list) => serde_json::to_value(list),
        };
        value.unwrap_or(Value::Null)
    }
}

/// Nơi nhận event của các luồng nền: shell Tauri gửi tiếp cho webview, overlay native đưa vào vòng lặp chính.
pub trait Host: Send + Sync + 'static {
    fn emit(&self, event: Event);
}

/// `CursorInfo`, chỉ gửi khi con trỏ di chuyển hoặc phím Ctrl đổi trạng thái.
pub const CURSOR_MOVED: &str = "cursor-moved";
/// `WindowList`: cửa sổ vừa mở, đóng, di chuyển, đổi thứ tự chồng, taskbar tự ẩn trồi lên/thụt
/// xuống; tối đa 30 lần/giây.
pub const WINDOWS_CHANGED: &str = "windows-changed";
/// `ScreenChange`: overlay vừa sang màn hình khác, hoặc màn hình đổi độ phân giải, DPI, taskbar.
pub const SCREEN_CHANGED: &str = "screen-changed";
/// `bool`: overlay vừa hiện hoặc ẩn (tray, app fullscreen).
pub const OVERLAY_VISIBILITY: &str = "overlay-visibility";
/// `bool`: tray bật/tắt Tạm dừng.
pub const PAUSED: &str = "pet-paused";
/// `bool` (tray.rs), chỉ gửi cho overlay: tray bật Im lặng (pet không nói, ít đi lại) hoặc vừa hết Im lặng.
pub const QUIET: &str = "pet-quiet";
/// `Settings`: người dùng vừa đổi cài đặt.
pub const SETTINGS_CHANGED: &str = "settings-changed";
/// Không có payload: tray bấm Thoát, overlay lưu trạng thái rồi gọi command `quit`.
pub const QUIT_REQUESTED: &str = "quit-requested";
/// `Option<Report>` (weather.rs): vừa lấy được thời tiết mới, hoặc `null` khi bỏ thành phố.
pub const WEATHER_CHANGED: &str = "weather-changed";
/// `WeatherFailure` (weather.rs): không lấy được thời tiết, chỉ gửi ở lần lỗi đầu của mỗi đợt lỗi.
pub const WEATHER_FAILED: &str = "weather-failed";
/// `bool` (activity.rs): người dùng vừa bắt đầu (`true`) hoặc thôi gõ phím.
pub const ACTIVITY_CHANGED: &str = "activity-changed";
/// `Reminder` (activity.rs): pet nhắc nghỉ, nhắc khuya, kêu vì spam Ctrl+S.
pub const REMINDER: &str = "reminder";
/// `ChatTarget` (chat.rs), chỉ gửi cho cửa sổ chat: đang mở mà click chuột phải vào con khác thì chat với con đó.
pub const CHAT_TARGET: &str = "chat-target";
/// Chữ của câu trả lời đã có tới giờ (chat.rs), chỉ gửi cho cửa sổ chat trong lúc chờ `send_chat`.
pub const CHAT_PARTIAL: &str = "chat-partial";
/// Không có payload (chat.rs), chỉ gửi cho overlay: cửa sổ chat vừa đóng, pet đang chat lại đi lại như thường.
pub const CHAT_CLOSED: &str = "chat-closed";
/// `WeatherPreview` (preview.rs), chỉ gửi cho overlay: người dùng bấm xem thử thời tiết, nhiệt độ trong
/// Cài đặt (cả hai `null` là thôi xem thử).
pub const WEATHER_PREVIEW: &str = "weather-preview";
/// Không có payload, chỉ gửi cho overlay: người dùng bấm xem thử con ma trong Cài đặt.
pub const GHOST_PREVIEW: &str = "ghost-preview";
/// `PreviewState` (preview.rs), chỉ gửi cho cửa sổ Cài đặt: overlay vừa đổi thứ đang xem thử.
pub const PREVIEW_CHANGED: &str = "preview-changed";
/// `UpdateInfo` (update.rs): GitHub có bản mới hơn bản đang chạy (Cài đặt hiện thẻ cập nhật, pet nói).
pub const UPDATE_AVAILABLE: &str = "update-available";
/// `UpdateProgress` (update.rs): đang tải bộ cài bản mới.
pub const UPDATE_PROGRESS: &str = "update-progress";
/// Không có payload: vừa lưu hay xoá một pet nhập (user_pets.rs), Cài đặt đọc lại danh sách.
pub const USER_PETS_CHANGED: &str = "user-pets-changed";
/// `{ pet: string | null }`, chỉ gửi cho cửa sổ Nhập pet đang mở: mở lại để sửa pet nhập `pet` (`null`: về màn đầu).
pub const IMPORT_TARGET: &str = "import-target";
/// Sổ cá (native/src/fishbook.rs), chỉ gửi cho cửa sổ Cài đặt: pet vừa câu được thêm một con.
pub const FISHBOOK_CHANGED: &str = "fishbook-changed";
/// Giỏ cá, xu, đồ đã mua (native/src/tackle.rs), chỉ gửi cho cửa sổ Cài đặt.
pub const TACKLE_CHANGED: &str = "tackle-changed";
/// `UpdateProgress` (voice.rs): tiến độ tải gói nhận diện giọng nói Offline.
pub const VOICE_PROGRESS: &str = "voice-progress";
/// `VoiceState` (voice.rs): trạng thái gói giọng nói Offline hoặc micro vừa đổi.
pub const VOICE_STATE_CHANGED: &str = "voice-state-changed";
/// `{ text: string, reply: string, handled: boolean }`, gửi cho khung chat khi bấm Mic hoặc nói qua phím tắt.
pub const VOICE_TRANSCRIBED: &str = "voice-transcribed";
