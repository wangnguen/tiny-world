//! Điều khiển máy cho việc giao (assistant.rs), chạy ở luồng nền vì phải chờ COM, WinRT: âm lượng (Core Audio, trả về
//! số % thật), nhạc, video đang phát (bộ điều khiển media của Windows, như phím media trên bàn phím: Spotify, YouTube
//! trên trình duyệt...).

use crate::assistant::{self, SysAction};
use crate::i18n::Lang;

/// Mỗi lần tăng, giảm âm lượng chừng này phần trăm (làm tròn về bội số của nó).
const VOLUME_STEP: f32 = 10.0;
/// Chuyển bài xong chờ chừng này ms rồi mới đọc tên bài mới (app đang phát cập nhật chậm một chút).
#[cfg(windows)]
const TRACK_SETTLE_MS: u64 = 700;

/// Việc này phải chạy ở luồng nền (`run`), không làm trên luồng vẽ.
pub fn in_background(action: SysAction) -> bool {
    matches!(
        action,
        SysAction::VolumeUp
            | SysAction::VolumeDown
            | SysAction::VolumeMute
            | SysAction::VolumeSet(_)
            | SysAction::VolumeShow
            | SysAction::MediaPlayPause
            | SysAction::MediaNext
            | SysAction::MediaPrev
    )
}

/// Làm việc `action` (một trong các việc của `in_background`), trả về câu pet nói.
pub fn run(action: SysAction, lang: Lang) -> String {
    #[cfg(windows)]
    unsafe {
        // Luồng của tokio đã có COM thì lỗi `RPC_E_CHANGED_MODE` nhưng vẫn dùng được.
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    match action {
        SysAction::VolumeUp => volume(lang, Volume::Step(VOLUME_STEP)),
        SysAction::VolumeDown => volume(lang, Volume::Step(-VOLUME_STEP)),
        SysAction::VolumeSet(level) => volume(lang, Volume::Set(f32::from(level.min(100)))),
        SysAction::VolumeShow => volume(lang, Volume::Show),
        SysAction::VolumeMute => volume(lang, Volume::ToggleMute),
        SysAction::MediaPlayPause | SysAction::MediaNext | SysAction::MediaPrev => media(action, lang),
        _ => assistant::system_reply(action, lang),
    }
}

#[derive(Debug, Clone, Copy)]
enum Volume {
    /// Thêm, bớt chừng này %, làm tròn về bội số của `VOLUME_STEP`; tăng thì bật tiếng lại.
    Step(f32),
    /// Đặt đúng chừng này % và bật tiếng lại.
    Set(f32),
    Show,
    ToggleMute,
}

/// Âm lượng mới (%) sau `change` từ `level` (%).
fn next_level(level: f32, change: Volume) -> f32 {
    match change {
        Volume::Step(step) => (((level + step) / VOLUME_STEP).round() * VOLUME_STEP).clamp(0.0, 100.0),
        Volume::Set(value) => value.clamp(0.0, 100.0),
        Volume::Show | Volume::ToggleMute => level,
    }
}

#[cfg(windows)]
fn volume(lang: Lang, change: Volume) -> String {
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

    let result = unsafe {
        (|| -> windows::core::Result<(f32, bool)> {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let speaker: IAudioEndpointVolume =
                devices.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
            let level = speaker.GetMasterVolumeLevelScalar()? * 100.0;
            let muted = speaker.GetMute()?.as_bool();
            let next = next_level(level, change);
            if (next - level).abs() > 0.01 {
                speaker.SetMasterVolumeLevelScalar(next / 100.0, std::ptr::null())?;
            }
            let mute = match change {
                Volume::ToggleMute => !muted,
                Volume::Step(step) if step > 0.0 => false,
                Volume::Set(_) => false,
                _ => muted,
            };
            if mute != muted {
                speaker.SetMute(mute, std::ptr::null())?;
            }
            Ok((next, mute))
        })()
    };
    match result {
        Ok((level, muted)) => {
            let level = level.round() as u32;
            let key = if muted { "assistant.replies.volumeMuted" } else { "assistant.replies.volumeLevel" };
            lang.tf(key, &[("level", &level)])
        }
        Err(e) => {
            log!("Không chỉnh được âm lượng: {e}");
            lang.t("assistant.replies.volumeFailed")
        }
    }
}

#[cfg(not(windows))]
fn volume(lang: Lang, _change: Volume) -> String {
    lang.t("assistant.replies.volumeFailed")
}

/// Phát, dừng, chuyển bài cho app đang phát (Windows chọn, như phím media). Trả về tên bài (không có thì tên app),
/// hoặc báo không có gì đang phát, app không cho chuyển bài.
#[cfg(windows)]
fn media(action: SysAction, lang: Lang) -> String {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as Sessions;

    let Ok(session) = Sessions::RequestAsync().and_then(|request| request.join()).and_then(|s| s.GetCurrentSession())
    else {
        return lang.t("assistant.replies.mediaNone");
    };
    let app = session
        .SourceAppUserModelId()
        .map(|id| app_name(&id.to_string()))
        .ok()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| lang.t("assistant.replies.mediaPlayer"));
    let request = match action {
        SysAction::MediaNext => session.TrySkipNextAsync(),
        SysAction::MediaPrev => session.TrySkipPreviousAsync(),
        _ => session.TryTogglePlayPauseAsync(),
    };
    if !request.and_then(|request| request.join()).unwrap_or(false) {
        return lang.tf("assistant.replies.mediaRefused", &[("app", &app)]);
    }
    if action != SysAction::MediaPlayPause {
        std::thread::sleep(std::time::Duration::from_millis(TRACK_SETTLE_MS));
    }
    let title = session
        .TryGetMediaPropertiesAsync()
        .and_then(|request| request.join())
        .and_then(|properties| properties.Title())
        .map(|title| title.to_string())
        .unwrap_or_default();
    let title = if title.trim().is_empty() { app } else { title };
    let key = match action {
        SysAction::MediaNext => "assistant.replies.mediaNext",
        SysAction::MediaPrev => "assistant.replies.mediaPrev",
        _ => "assistant.replies.mediaPlayPause",
    };
    lang.tf(key, &[("title", &title)])
}

#[cfg(not(windows))]
fn media(_action: SysAction, lang: Lang) -> String {
    lang.t("assistant.replies.mediaNone")
}

/// Tên app từ mã app của Windows: "Spotify.exe" thành "Spotify", "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"
/// thành "ZuneMusic", "Chrome" giữ nguyên.
fn app_name(id: &str) -> String {
    let last = id.rsplit(['\\', '!']).next().unwrap_or(id);
    let base = last.strip_suffix(".exe").or_else(|| last.strip_suffix(".EXE")).unwrap_or(last);
    let base = base.rsplit('.').next().unwrap_or(base);
    if base.is_empty() { id.to_owned() } else { base.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn am_luong_lam_tron_theo_buoc_va_kep_trong_khoang() {
        assert_eq!(next_level(37.0, Volume::Step(10.0)), 50.0);
        assert_eq!(next_level(34.0, Volume::Step(10.0)), 40.0);
        assert_eq!(next_level(40.0, Volume::Step(-10.0)), 30.0);
        assert_eq!(next_level(96.0, Volume::Step(10.0)), 100.0);
        assert_eq!(next_level(3.0, Volume::Step(-10.0)), 0.0);
        assert_eq!(next_level(30.0, Volume::Set(65.0)), 65.0);
        assert_eq!(next_level(42.0, Volume::Show), 42.0);
    }

    #[test]
    fn ten_app_dang_phat() {
        assert_eq!(app_name("Spotify.exe"), "Spotify");
        assert_eq!(app_name("Chrome"), "Chrome");
        assert_eq!(app_name("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"), "ZuneMusic");
        assert_eq!(app_name(r"C:\Program Files\VLC\vlc.exe"), "vlc");
    }
}
