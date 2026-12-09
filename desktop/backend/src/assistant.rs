//! Bộ xử lý lệnh điều khiển máy kiểu Siri (không cần AI) và tìm toạ độ icon thật trên Desktop / Taskbar.
//!
//! Mọi lệnh phân tích bằng code thuần (`parse`), chạy ngay trong vài mili-giây cả khi mất mạng:
//! - Mở trang web hoặc tìm kiếm nhanh trên YouTube, Google, Google Maps, Facebook, GitHub...
//! - Mở ứng dụng cài trên máy (quét shortcut `.lnk` trong Start Menu & Desktop + công cụ có sẵn của Windows).
//! - Điều khiển hệ thống: tăng/giảm/tắt âm lượng, phát/dừng/chuyển bài nhạc, chụp màn hình, khoá máy, thu nhỏ hết
//!   cửa sổ, hỏi giờ/thời tiết, gọi pet đi câu cá hoặc đi ngủ.
//! - Tìm vị trí icon tương ứng trên màn hình (qua Windows UI Automation) để pet chạy hoặc bật nhảy tới gõ mở khi người
//!   dùng chọn chế độ `OpenMode::Walk`.

use crate::alarms::{self, AlarmCommand};
use crate::chat::shell_open;
use crate::geometry::{Geometry, Rect};
use crate::i18n::Lang;
use crate::matching::{self, Pick};
use crate::window_list::WindowInfo;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

/// Danh sách shortcut ứng dụng quét trên máy dùng chừng này rồi quét lại ở luồng nền.
const APP_CACHE_TTL: Duration = Duration::from_secs(120);
/// Chỉ quét sâu tối đa chừng này cấp thư mục trong Start Menu.
const MAX_SCAN_DEPTH: usize = 3;

/// Hành động mà bộ phân tích câu lệnh nhận ra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Intent {
    /// Mở một URL (trang web hoặc kết quả tìm kiếm), kèm tên hiển thị và danh sách gợi ý tìm icon.
    OpenUrl {
        label: String,
        url: String,
        hints: Vec<String>,
    },
    /// Mở một ứng dụng trên máy theo tên người dùng nói/gõ (`"vscode"`, `"zalo"`, `"máy tính"`...).
    OpenApp {
        query: String,
    },
    /// Lệnh điều khiển hệ thống hoặc điều khiển chính pet.
    System(SysAction),
    /// Ghi nhanh `text` vào ghi chú, nhóm tên `group` (`/ghichu #muasam trứng`, "ghi lại: ...").
    Note { text: String, group: Option<String> },
    /// Hẹn giờ, xem hay huỷ hẹn (`/hen 15p uống nước`, `/hen 17:30 họp`, `/hen`, `/hen huỷ …`).
    Alarm(AlarmCommand),
}

/// Lệnh điều khiển hệ thống Windows hoặc điều khiển pet trên overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SysAction {
    VolumeUp,
    VolumeDown,
    VolumeMute,
    /// Đặt âm lượng đúng chừng này % (`/vol 50`).
    VolumeSet(u8),
    /// Báo âm lượng đang là bao nhiêu (`/vol`).
    VolumeShow,
    MediaPlayPause,
    MediaNext,
    MediaPrev,
    Screenshot,
    LockScreen,
    ShowDesktop,
    TellTime,
    StartFishing,
    StopFishing,
    Sleep,
    WakeUp,
    OpenSettings,
    /// Mở cửa sổ Ghi chú (`/ghichu` không kèm chữ, "mở ghi chú").
    OpenNotes,
}

/// Một mục tiêu mở (URL hoặc file thực thi / shortcut) đã sẵn sàng để chạy ngay hoặc giao cho pet chạy tới icon mở.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchTarget {
    /// Tên hiển thị cho câu nói của pet, ví dụ `"YouTube"`, `"YouTube: nhạc lofi"`, `"Visual Studio Code"`.
    pub label: String,
    /// Đích truyền vào `ShellExecuteW` (URL `https://...`, `ms-settings:`, `calc.exe`, đường dẫn `.lnk`).
    pub target: String,
    /// Các từ khoá ưu tiên theo thứ tự để tìm icon trên Desktop / Taskbar.
    pub hints: Vec<String>,
}

/// Kết quả phân giải một câu người dùng nhập/nói.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolved {
    /// Không khớp mẫu lệnh điều khiển nào (câu hỏi tự do -> chuyển sang Gemini nếu đang chat).
    NotCommand,
    /// Gọi mở ứng dụng `query` nhưng không tìm thấy ứng dụng đó trên máy.
    AppNotFound(String),
    /// Mở trang web hoặc ứng dụng `LaunchTarget`.
    Launch(LaunchTarget),
    /// Gọi mở ứng dụng `query` mà không chắc là app nào (`matching::pick`): đưa `choices` (tên app) cho người dùng chọn.
    /// `close`: có app khớp hẳn, chỉ là vài app sát điểm nhau; không thì chỉ là app gần giống.
    Choose { query: String, choices: Vec<String>, close: bool },
    /// Lệnh hệ thống hoặc lệnh cho pet.
    System(SysAction),
    /// Ghi nhanh một ghi chú.
    Note { text: String, group: Option<String> },
    /// Hẹn giờ, xem hay huỷ hẹn.
    Alarm(AlarmCommand),
}

/// Vị trí icon tìm thấy trên màn hình (theo CSS pixel của overlay hiện tại).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IconSpot {
    pub x: f64,
    pub y: f64,
    /// `true`: icon nằm lơ lửng trên Desktop (pet chạy tới dưới chân rồi bật nhảy chạm tới); `false`: nằm dưới Taskbar.
    pub desktop: bool,
}

/// Kết quả trả về cho khung chat / giao diện sau khi thử chạy lệnh cục bộ, khớp `CommandOutcome` trong packages/core.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandOutcome {
    /// `true` nếu đây là lệnh điều khiển và đã được xử lý cục bộ (không cần gửi Gemini).
    pub handled: bool,
    /// Câu pet trả lời cho người dùng.
    pub reply: String,
    /// Khung chat không lưu câu này vào hàng Gần đây: hiểu việc nhưng không làm được (máy không có ứng dụng đó, chưa
    /// rõ app nào), hay việc chỉ dùng một lần (xem, huỷ hẹn của `/hen`).
    pub failed: bool,
    /// Chưa rõ mở app nào (`Resolved::Choose`): tên các app để người dùng bấm chọn.
    pub choices: Vec<String>,
    /// Nút bấm kèm câu trả lời (huỷ từng hẹn của `/hen`): bấm là giao luôn `command`.
    pub options: Vec<TaskOption>,
}

/// Một nút bấm kèm câu trả lời của pet, khớp `TaskOption` trong packages/core.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskOption {
    pub label: String,
    pub command: String,
    /// Hàng của danh sách hẹn `/hen`: giờ nhắc ("17:30", "07:00 mai") và còn bao lâu; không có thì là nút thường.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clock: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl CommandOutcome {
    /// Không phải việc giao (khung chat gợi ý lệnh gần giống).
    pub fn not_handled() -> Self {
        Self { handled: false, reply: String::new(), failed: false, choices: Vec::new(), options: Vec::new() }
    }

    /// Đã làm xong, pet trả lời `reply`.
    pub fn done(reply: String) -> Self {
        Self { handled: true, reply, failed: false, choices: Vec::new(), options: Vec::new() }
    }
}

/// Số lần mở một app qua pet (`task-usage.json`): app hay mở được cộng điểm khi chọn (`matching::usage_bonus`) và lên
/// đầu bảng gợi ý `/app`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Usage {
    count: u32,
    /// Lần mở gần nhất (giây Unix).
    last: i64,
}

/// Một shortcut ứng dụng tìm được trong Start Menu hoặc Desktop.
#[derive(Debug, Clone)]
struct AppEntry {
    name: String,
    folded: String,
    path: PathBuf,
}

/// Shortcut ứng dụng trên máy (Start Menu, Desktop). Quét ở luồng nền (`refresh`): lúc mở app và mỗi lần danh sách
/// cũ quá `APP_CACHE_TTL`, nên tìm ứng dụng không phải chờ đọc ổ đĩa (trừ lần đầu khi chưa quét xong).
#[derive(Default)]
pub struct AppIndex {
    cache: Mutex<Option<(Instant, Arc<Vec<AppEntry>>)>>,
    scanning: AtomicBool,
    /// Số lần mở theo tên app (đã bỏ dấu).
    usage: Mutex<HashMap<String, Usage>>,
    /// Chỗ lưu `usage`; `None` thì chỉ nhớ trong lúc chạy (test).
    usage_path: Option<PathBuf>,
}

impl AppIndex {
    /// Đọc số lần mở app đã lưu ở `path` (chưa có hay hỏng thì bắt đầu từ đầu).
    pub fn with_usage(path: PathBuf) -> Self {
        let usage = fs::read(&path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        Self { usage: Mutex::new(usage), usage_path: Some(path), ..Self::default() }
    }

    fn usage_of(&self, folded: &str) -> Usage {
        self.usage.lock().unwrap_or_else(|e| e.into_inner()).get(folded).copied().unwrap_or_default()
    }

    /// Ghi thêm một lần mở app `folded`; lưu file ở luồng riêng (không chặn vòng lặp của pet).
    fn record(&self, folded: &str) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(i64::MAX));
        let snapshot = {
            let mut usage = self.usage.lock().unwrap_or_else(|e| e.into_inner());
            let entry = usage.entry(folded.to_owned()).or_default();
            entry.count = entry.count.saturating_add(1);
            entry.last = now;
            usage.clone()
        };
        let Some(path) = self.usage_path.clone() else {
            return;
        };
        std::thread::spawn(move || {
            let saved = serde_json::to_vec(&snapshot)
                .map_err(|e| e.to_string())
                .and_then(|bytes| crate::storage::write_atomic(&path, &bytes).map_err(|e| e.message));
            if let Err(e) = saved {
                log!("Không lưu được số lần mở app: {e}");
            }
        });
    }
    /// Quét lại danh sách ứng dụng ở luồng nền; đang quét thì thôi.
    pub fn refresh(self: &Arc<Self>) {
        if self.scanning.swap(true, Ordering::AcqRel) {
            return;
        }
        let index = Arc::clone(self);
        std::thread::spawn(move || {
            let list = Arc::new(scan_shortcuts());
            *index.cache.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), list));
            index.scanning.store(false, Ordering::Release);
        });
    }

    /// Chưa quét lần nào thì quét ở luồng nền (lúc mở app, lúc bật Giao việc).
    pub fn warm(self: &Arc<Self>) {
        if self.cache.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
            self.refresh();
        }
    }

    /// App ứng với tên người dùng gõ `query`, theo cổng an toàn của `matching::pick`: chỉ `One` khi chắc chắn (và ghi
    /// thêm một lần mở), khớp yếu hay sát điểm thì `Several` để người dùng chọn.
    pub fn find(self: &Arc<Self>, query: &str) -> Pick<LaunchTarget> {
        let folded = fold_vi(query);
        if folded.is_empty() {
            return Pick::None;
        }
        let expanded = expand_app_alias(&folded);
        if let Some(builtin) = find_builtin_tool(&folded).or_else(|| find_builtin_tool(expanded)) {
            return Pick::One(builtin);
        }
        let entries = self.entries();
        let mut scored: Vec<(i64, i64, &AppEntry)> = entries
            .iter()
            .filter_map(|entry| {
                let tier = matching::tier(&folded, &entry.folded).max(matching::tier(expanded, &entry.folded))?;
                Some((tier, matching::usage_bonus(self.usage_of(&entry.folded).count), entry))
            })
            .collect();
        // Cùng điểm thì tên ngắn lên trước ("Zalo" trước "Zalo PC Installer").
        scored.sort_by_key(|(.., entry)| entry.folded.len());
        let target = |entry: &AppEntry| LaunchTarget {
            label: entry.name.clone(),
            target: entry.path.to_string_lossy().into_owned(),
            hints: vec![entry.name.clone(), expanded.to_owned(), query.to_owned()],
        };
        match matching::pick(scored) {
            Pick::One(entry) => {
                self.record(&entry.folded);
                Pick::One(target(entry))
            }
            Pick::Several { choices, close } => Pick::Several { choices: choices.into_iter().map(target).collect(), close },
            Pick::None => Pick::None,
        }
    }

    /// Đã quét xong ít nhất một lần.
    pub fn ready(&self) -> bool {
        self.cache.lock().unwrap_or_else(|e| e.into_inner()).is_some()
    }

    /// Danh sách đã quét; cũ quá thì vẫn dùng, quét lại ở nền cho lần sau. Chưa quét xong lần nào thì rỗng (quét ở
    /// nền): quét mất cả giây, không làm trên luồng vẽ.
    fn entries(self: &Arc<Self>) -> Arc<Vec<AppEntry>> {
        let cached = self.cache.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let Some((at, list)) = cached else {
            self.refresh();
            return Arc::new(Vec::new());
        };
        if at.elapsed() >= APP_CACHE_TTL {
            self.refresh();
        }
        list
    }
}

/// Thứ giao việc mở được, cho bảng gợi ý của `/app`, `/web` (khớp `TaskTargets` trong packages/core).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskTargets {
    /// Công cụ có sẵn của Windows rồi ứng dụng quét được trên máy (theo ABC), không trùng tên.
    pub apps: Vec<String>,
    /// Trang web quen.
    pub sites: Vec<String>,
    /// `false`: chưa quét xong ứng dụng trên máy (`apps` mới có công cụ của Windows), hỏi lại sau.
    pub ready: bool,
}

/// `apps`: app hay mở qua pet trước (nhiều lần trước, cùng điểm thì mở gần đây trước), rồi công cụ của Windows, rồi các
/// app còn lại theo ABC.
pub fn task_targets(index: &Arc<AppIndex>) -> TaskTargets {
    let entries = index.entries();
    let mut used: Vec<(Usage, &AppEntry)> = entries
        .iter()
        .map(|entry| (index.usage_of(&entry.folded), entry))
        .filter(|(usage, _)| usage.count > 0)
        .collect();
    used.sort_by_key(|(usage, _)| (std::cmp::Reverse(matching::usage_bonus(usage.count)), std::cmp::Reverse(usage.last)));
    let mut scanned: Vec<String> = entries.iter().map(|entry| entry.name.clone()).collect();
    scanned.sort_by_key(|name| name.to_lowercase());
    let mut apps: Vec<String> = used.iter().map(|(_, entry)| entry.name.clone()).collect();
    for &(_, label, ..) in BUILTIN_TOOLS {
        if !apps.iter().any(|known| known.eq_ignore_ascii_case(label)) {
            apps.push(label.to_owned());
        }
    }
    for name in scanned {
        if !apps.iter().any(|known| known.eq_ignore_ascii_case(&name)) {
            apps.push(name);
        }
    }
    TaskTargets { apps, sites: KNOWN_SITES.iter().map(|&(_, label, ..)| label.to_owned()).collect(), ready: index.ready() }
}

/// Bỏ dấu tiếng Việt, chuyển chữ thường, gộp khoảng trắng và bỏ dấu câu hai đầu để so khớp lệnh dễ dàng.
pub fn fold_vi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_space = true;
    for ch in input.chars() {
        let mapped = map_vi_char(ch);
        if mapped.is_whitespace() || matches!(mapped, ',' | ';' | '!' | '?' | '"' | '\'' | '“' | '”' | '‘' | '’') {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            for lower in mapped.to_lowercase() {
                out.push(lower);
            }
            prev_space = false;
        }
    }
    out.trim().trim_end_matches('.').trim().to_owned()
}

fn map_vi_char(ch: char) -> char {
    match ch {
        'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ' | 'ẩ' | 'ẫ' | 'ậ'
        | 'À' | 'Á' | 'Ả' | 'Ã' | 'Ạ' | 'Ă' | 'Ằ' | 'Ắ' | 'Ẳ' | 'Ẵ' | 'Ặ' | 'Â' | 'Ầ' | 'Ấ' | 'Ẩ' | 'Ẫ' | 'Ậ' => 'a',
        'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' | 'È' | 'É' | 'Ẻ' | 'Ẽ' | 'Ẹ' | 'Ê'
        | 'Ề' | 'Ế' | 'Ể' | 'Ễ' | 'Ệ' => 'e',
        'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' | 'Ì' | 'Í' | 'Ỉ' | 'Ĩ' | 'Ị' => 'i',
        'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ' | 'ở' | 'ỡ' | 'ợ'
        | 'Ò' | 'Ó' | 'Ỏ' | 'Õ' | 'Ọ' | 'Ô' | 'Ồ' | 'Ố' | 'Ổ' | 'Ỗ' | 'Ộ' | 'Ơ' | 'Ờ' | 'Ớ' | 'Ở' | 'Ỡ' | 'Ợ' => 'o',
        'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' | 'Ù' | 'Ú' | 'Ủ' | 'Ũ' | 'Ụ' | 'Ư'
        | 'Ừ' | 'Ứ' | 'Ử' | 'Ữ' | 'Ự' => 'u',
        'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' | 'Ỳ' | 'Ý' | 'Ỷ' | 'Ỹ' | 'Ỵ' => 'y',
        'đ' | 'Đ' => 'd',
        other => other,
    }
}

/// Một từ đã tách khỏi câu gốc, giữ nguyên vị trí byte `[start..end)` trong chuỗi `raw` để trích từ khoá tìm kiếm
/// không mất dấu tiếng Việt hay chữ hoa kể cả khi gộp các cụm phát âm (`"i tê bê"` -> `"youtube"`).
#[derive(Debug, Clone)]
struct SpanToken {
    start: usize,
    end: usize,
    folded: String,
}

fn tokenize_spans(raw: &str) -> Vec<SpanToken> {
    let trim_punct = |c: char| {
        matches!(
            c,
            ',' | ';' | '!' | '?' | '"' | '\'' | '“' | '”' | '‘' | '’' | '(' | ')' | '[' | ']'
        )
    };
    let mut out = Vec::new();
    let mut idx = 0usize;
    while idx < raw.len() {
        let Some(ch) = raw[idx..].chars().next() else { break };
        if ch.is_whitespace() || trim_punct(ch) {
            idx += ch.len_utf8();
            continue;
        }
        let start = idx;
        while idx < raw.len() {
            let Some(c) = raw[idx..].chars().next() else { break };
            if c.is_whitespace() || matches!(c, ',' | ';' | '!' | '"' | '“' | '”') {
                break;
            }
            idx += c.len_utf8();
        }
        let mut slice = &raw[start..idx];
        while let Some(last) = slice.chars().next_back() {
            if trim_punct(last) || last == '.' {
                slice = &slice[..slice.len() - last.len_utf8()];
            } else {
                break;
            }
        }
        if slice.is_empty() {
            continue;
        }
        let folded = fold_vi(slice);
        if !folded.is_empty() {
            let real_end = start + slice.len();
            out.push(SpanToken { start, end: real_end, folded });
        }
    }
    merge_spoken_aliases(out)
}

/// Chuẩn hoá cách phát âm tiếng Việt / tiếng Anh và các lỗi phiên âm phổ biến của Whisper Offline về tên chuẩn.
fn merge_spoken_aliases(tokens: Vec<SpanToken>) -> Vec<SpanToken> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0usize;
    while i < tokens.len() {
        let rem = tokens.len() - i;
        // Cụm 5 từ phiên âm tiếng Việt của "Riot Client": "rai hút có lai in", "rai ốt cờ lai ần"...
        if rem >= 5
            && matches!(tokens[i].folded.as_str(), "rai" | "ray" | "riot")
            && matches!(tokens[i + 1].folded.as_str(), "ot" | "ut" | "hut")
            && matches!(tokens[i + 2].folded.as_str(), "co" | "ca" | "cac" | "ko" | "ka")
            && matches!(tokens[i + 3].folded.as_str(), "lai" | "lay" | "klai")
            && matches!(tokens[i + 4].folded.as_str(), "an" | "gan" | "in" | "den" | "en")
        {
            out.push(SpanToken { start: tokens[i].start, end: tokens[i + 4].end, folded: "riot client".into() });
            i += 5;
            continue;
        }
        // Cụm 4 từ: "chat g p t" hoặc "rai ớt lại gần" ("Riot Client" do PhoWhisper phiên âm tiếng Việt)
        if rem >= 4
            && tokens[i].folded == "chat"
            && matches!(tokens[i + 1].folded.as_str(), "g" | "gi" | "di")
            && matches!(tokens[i + 2].folded.as_str(), "p" | "pi" | "bi")
            && matches!(tokens[i + 3].folded.as_str(), "t" | "ti")
        {
            out.push(SpanToken { start: tokens[i].start, end: tokens[i + 3].end, folded: "chatgpt".into() });
            i += 4;
            continue;
        }
        if rem >= 4
            && matches!(tokens[i].folded.as_str(), "rai" | "ray" | "riot")
            && matches!(tokens[i + 1].folded.as_str(), "ot" | "ut" | "hut")
            && matches!(tokens[i + 2].folded.as_str(), "lai" | "lay" | "klai")
            && matches!(tokens[i + 3].folded.as_str(), "an" | "gan" | "in" | "den" | "en")
        {
            out.push(SpanToken { start: tokens[i].start, end: tokens[i + 3].end, folded: "riot client".into() });
            i += 4;
            continue;
        }
        // Cụm 3 từ: đọc đánh vần "y t b" -> "i tê bê" / "y tế bê" / "y ti bi" / "ai ti bi" / "đi ti bi"
        if rem >= 3 {
            let (a, b, c) = (
                tokens[i].folded.as_str(),
                tokens[i + 1].folded.as_str(),
                tokens[i + 2].folded.as_str(),
            );
            if matches!(a, "i" | "y" | "ai" | "di" | "uy")
                && matches!(b, "te" | "ti" | "t")
                && matches!(c, "be" | "bi" | "b")
            {
                out.push(SpanToken { start: tokens[i].start, end: tokens[i + 2].end, folded: "youtube".into() });
                i += 3;
                continue;
            }
            if matches!(a, "v" | "vi") && matches!(b, "s" | "es" | "et") && matches!(c, "code" | "cot") {
                out.push(SpanToken { start: tokens[i].start, end: tokens[i + 2].end, folded: "vscode".into() });
                i += 3;
                continue;
            }
        }
        // Cụm 2 từ: "du túp", "diu túp", "iu túp", "you tube", "gu gồ", "phây búc", "da lô"...
        if rem >= 2 {
            let (a, b) = (tokens[i].folded.as_str(), tokens[i + 1].folded.as_str());
            let merged = if matches!(a, "you" | "u" | "yu" | "du" | "diu" | "iu" | "giu" | "ju")
                && matches!(b, "tube" | "tup" | "tub" | "tu" | "to" | "top")
            {
                Some("youtube")
            } else if matches!(a, "youtube" | "ytb" | "yt") && matches!(b, "com" | "vn") {
                Some("youtube")
            } else if matches!(a, "gu" | "goo") && matches!(b, "go" | "gol" | "gle") {
                Some("google")
            } else if matches!(a, "phay" | "phai" | "fay" | "face" | "phe" | "fe")
                && matches!(b, "buc" | "buk" | "book" | "but" | "bo" | "bu")
            {
                Some("facebook")
            } else if matches!(a, "rai" | "ray") && matches!(b, "ot" | "ut" | "hut") {
                Some("riot")
            } else if a == "riot" && matches!(b, "client" | "game" | "games") {
                Some("riot client")
            } else if matches!(a, "cap" | "kap") && matches!(b, "cut" | "cat") {
                Some("capcut")
            } else if matches!(a, "dit" | "dis") && matches!(b, "cot" | "cord") {
                Some("discord")
            } else if matches!(a, "so" | "s") && matches!(b, "tim" | "team") {
                Some("steam")
            } else if matches!(a, "da" | "gia" | "za") && b == "lo" {
                Some("zalo")
            } else if matches!(a, "tic" | "tik") && matches!(b, "toc" | "tok") {
                Some("tiktok")
            } else if a == "git" && b == "hub" {
                Some("github")
            } else if a == "chat" && b == "gpt" {
                Some("chatgpt")
            } else {
                None
            };
            if let Some(canon) = merged {
                out.push(SpanToken { start: tokens[i].start, end: tokens[i + 1].end, folded: canon.into() });
                i += 2;
                continue;
            }
        }
        // Từ đơn viết tắt hoặc phiên âm dính liền
        let single = match tokens[i].folded.as_str() {
            "ytb" | "yt" | "itb" | "ytbe" | "yutube" | "jutube" | "utube" | "youtub" | "youtube.com"
            | "www.youtube.com" | "m.youtube.com" | "ytb.com" => "youtube",
            "gg" | "gugol" | "google.com" | "www.google.com" => "google",
            "fb" | "face" | "facebook.com" | "www.facebook.com" => "facebook",
            "mess" | "messenger.com" => "messenger",
            "github.com" => "github",
            "gmail.com" => "gmail",
            "chatgpt.com" => "chatgpt",
            "tiktok.com" => "tiktok",
            other => other,
        };
        out.push(SpanToken {
            start: tokens[i].start,
            end: tokens[i].end,
            folded: single.to_owned(),
        });
        i += 1;
    }
    out
}

fn join_tokens(tokens: &[SpanToken]) -> String {
    let mut s = String::new();
    for (idx, t) in tokens.iter().enumerate() {
        if idx > 0 {
            s.push(' ');
        }
        s.push_str(&t.folded);
    }
    s
}

fn raw_span<'a>(raw: &'a str, tokens: &[SpanToken]) -> &'a str {
    match (tokens.first(), tokens.last()) {
        (Some(first), Some(last)) if first.start <= last.end && last.end <= raw.len() => raw[first.start..last.end].trim(),
        _ => "",
    }
}

fn starts_with_words(tokens: &[SpanToken], words: &[&str]) -> bool {
    tokens.len() >= words.len() && tokens[..words.len()].iter().zip(words).all(|(t, w)| t.folded == *w)
}

fn ends_with_words(tokens: &[SpanToken], words: &[&str]) -> bool {
    tokens.len() >= words.len()
        && tokens[tokens.len() - words.len()..]
            .iter()
            .zip(words)
            .all(|(t, w)| t.folded == *w)
}

/// Cắt các cụm gọi pet / từ lịch sự ở đầu và cuối câu (lặp nhiều vòng để hiểu câu nói tự nhiên như
/// `"Ê Boggo ơi làm ơn mở giúp tôi YouTube lên đi nhé"`).
fn strip_outer_polite(mut tokens: &[SpanToken]) -> &[SpanToken] {
    const LEADING: &[&[&str]] = &[
        &["ban", "co", "the"],
        &["cau", "co", "the"],
        &["hey", "boggo"],
        &["e", "boggo"],
        &["boggo", "oi"],
        &["hey", "pet"],
        &["e", "pet"],
        &["oi", "pet"],
        &["pet", "oi"],
        &["ban", "oi"],
        &["cau", "oi"],
        &["em", "oi"],
        &["anh", "oi"],
        &["may", "oi"],
        &["lam", "on"],
        &["vui", "long"],
        &["co", "the"],
        &["giup", "toi"],
        &["giup", "minh"],
        &["giup", "tui"],
        &["giup", "em"],
        &["gium", "toi"],
        &["gium", "minh"],
        &["gium", "tui"],
        &["dum", "toi"],
        &["dum", "minh"],
        &["ho", "toi"],
        &["ho", "minh"],
        &["cho", "toi"],
        &["cho", "minh"],
        &["cho", "tui"],
        &["toi", "muon"],
        &["minh", "muon"],
        &["tui", "muon"],
        &["em", "muon"],
        &["anh", "muon"],
        &["can", "you"],
        &["could", "you"],
        &["would", "you"],
        &["alo"],
        &["hey"],
        &["hi"],
        &["hello"],
        &["ok"],
        &["okay"],
        &["e"],
        &["oi"],
        &["nay"],
        &["ne"],
        &["da"],
        &["vang"],
        &["pet"],
        &["boggo"],
        &["hay"],
        &["thu"],
        &["nho"],
        &["xin"],
        &["muon"],
        &["giup"],
        &["gium"],
        &["dum"],
        &["ban"],
        &["cau"],
        &["may"],
        &["please"],
    ];
    loop {
        let mut matched = false;
        for pat in LEADING {
            if tokens.len() > pat.len() && starts_with_words(tokens, pat) {
                tokens = &tokens[pat.len()..];
                matched = true;
                break;
            }
        }
        if !matched {
            break;
        }
    }

    const TRAILING: &[&[&str]] = &[
        &["duoc", "khong"],
        &["duoc", "hong"],
        &["dc", "ko"],
        &["cho", "toi"],
        &["cho", "minh"],
        &["cho", "tui"],
        &["cho", "em"],
        &["giup", "toi"],
        &["giup", "minh"],
        &["giup", "tui"],
        &["giup", "em"],
        &["gium", "toi"],
        &["gium", "minh"],
        &["gium", "tui"],
        &["dum", "toi"],
        &["dum", "minh"],
        &["ho", "toi"],
        &["ho", "minh"],
        &["xem", "nao"],
        &["ban", "oi"],
        &["cau", "oi"],
        &["pet", "oi"],
        &["boggo", "oi"],
        &["cam", "on"],
        &["thank", "you"],
        &["giup"],
        &["gium"],
        &["dum"],
        &["nhe"],
        &["nha"],
        &["nhen"],
        &["nghen"],
        &["voi"],
        &["nao"],
        &["coi"],
        &["a"],
        &["please"],
        &["thanks"],
    ];
    loop {
        let mut matched = false;
        for pat in TRAILING {
            if tokens.len() > pat.len() && ends_with_words(tokens, pat) {
                tokens = &tokens[..tokens.len() - pat.len()];
                matched = true;
                break;
            }
        }
        if !matched {
            break;
        }
    }
    tokens
}

/// Cắt các đại từ / bổ ngữ xen giữa động từ `"mở"` và tên trang/ứng dụng
/// (ví dụ `"mở giúp tôi cái trang YouTube"` -> `"YouTube"`).
fn strip_mid_helpers(mut tokens: &[SpanToken]) -> &[SpanToken] {
    const MID: &[&[&str]] = &[
        &["giup", "toi"],
        &["giup", "minh"],
        &["giup", "tui"],
        &["gium", "toi"],
        &["gium", "minh"],
        &["gium", "tui"],
        &["dum", "toi"],
        &["dum", "minh"],
        &["ho", "toi"],
        &["ho", "minh"],
        &["cho", "toi"],
        &["cho", "minh"],
        &["cho", "tui"],
        &["trang", "web"],
        &["ung", "dung"],
        &["phan", "mem"],
        &["giup"],
        &["gium"],
        &["dum"],
        &["thu"],
        &["ngay"],
        &["luon"],
        &["lien"],
        &["len"],
        &["ra"],
        &["cai"],
        &["trang"],
        &["web"],
        &["kenh"],
        &["app"],
    ];
    loop {
        let mut matched = false;
        for pat in MID {
            if tokens.len() > pat.len() && starts_with_words(tokens, pat) {
                tokens = &tokens[pat.len()..];
                matched = true;
                break;
            }
        }
        if !matched {
            break;
        }
    }
    tokens
}

fn strip_trailing_particles(mut tokens: &[SpanToken]) -> &[SpanToken] {
    while tokens.len() > 1 {
        let Some(last) = tokens.last().map(|t| t.folded.as_str()) else { break };
        // Giữ lại "đi" nếu đi ngay sau "ổ"/"ủ"/"đĩa"/"drive" vì người dùng đang phát âm chữ cái tiếng Anh "D" ("ổ đi" = ổ D).
        if last == "di"
            && matches!(
                tokens.get(tokens.len() - 2).map(|t| t.folded.as_str()),
                Some("o" | "u" | "dia" | "drive")
            )
        {
            break;
        }
        if matches!(last, "di" | "len" | "ra" | "ngay" | "luon" | "lien" | "cai" | "thu") {
            tokens = &tokens[..tokens.len() - 1];
        } else {
            break;
        }
    }
    tokens
}

/// Tách động từ mở ở đầu câu. Trả `(phần còn lại, is_strict_verb)`:
/// - `is_strict_verb = true`: động từ mở rõ ràng (`"mở"`, `"bật"`, `"vào"`, `"vô"`, `"chạy"`, `"open"`...) -> áp dụng cho cả web và app.
/// - `is_strict_verb = false`: âm gần giống `"mở"` do Whisper nghe lệch 1 âm (`"mời"`, `"ở"`, `"bở"`, `"nở"`) -> chỉ nhận cho trang web hoặc công cụ quen thuộc.
fn strip_open_verb(tokens: &[SpanToken]) -> Option<(&[SpanToken], bool)> {
    const STRICT: &[&[&str]] = &[
        &["khoi", "dong"],
        &["truy", "cap"],
        &["go", "to"],
        &["mo"],
        &["bat"],
        &["vao"],
        &["vo"],
        &["chay"],
        &["xem"],
        &["len"],
        &["open"],
        &["launch"],
        &["start"],
    ];
    for pat in STRICT {
        if tokens.len() > pat.len() && starts_with_words(tokens, pat) {
            return Some((strip_mid_helpers(&tokens[pat.len()..]), true));
        }
    }
    const FUZZY_VOICE: &[&str] = &[
        "ma", "moi", "mua", "mau", "mang", "me", "mi", "mu", "mon", "mong", "o", "bo", "no", "ho", "lo", "do", "to",
        "co", "go", "ro", "so", "cho", "ba", "va", "na", "la",
    ];
    if tokens.len() > 1 && FUZZY_VOICE.contains(&tokens[0].folded.as_str()) {
        return Some((strip_mid_helpers(&tokens[1..]), false));
    }
    None
}

/// Một lệnh "/" trong `packages/core/src/tasks.json` (khung chat đọc cùng file để hiện bảng lệnh). Gõ tên tiếng
/// Việt, tiếng Anh hay tên gọi khác đều được, bất kể đang dùng ngôn ngữ nào.
#[derive(Debug, Deserialize)]
struct SlashCommand {
    id: String,
    names: BTreeMap<String, String>,
    #[serde(default)]
    aliases: Vec<String>,
}

impl SlashCommand {
    fn called(&self, name: &str) -> bool {
        self.id == name || self.names.values().any(|n| n == name) || self.aliases.iter().any(|a| a == name)
    }
}

#[derive(Debug, Deserialize)]
struct SlashCatalog {
    commands: Vec<SlashCommand>,
}

static SLASH: LazyLock<SlashCatalog> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../packages/core/src/tasks.json")).expect("tasks.json hỏng")
});

/// Lệnh "/" (`/yt nhạc lofi`, `/vol +`, `/app zalo`...): tên lệnh hay tên gọi khác, gõ có dấu hay không đều được.
/// Tên không phải lệnh thì là tên trang web quen hay ứng dụng (`/telegram`, `/zalo`: mở như `/app`). Thiếu đối số thì
/// `None` (khung chat gợi ý lệnh gần giống).
fn parse_slash(rest: &str) -> Option<Intent> {
    let rest = rest.trim();
    let (name, arg) = rest.split_once(char::is_whitespace).map_or((rest, ""), |(name, arg)| (name, arg.trim()));
    let folded = fold_vi(arg);
    let site = |key: &str| {
        known_website(key).map(|(label, url, hint)| Intent::OpenUrl {
            label: label.to_owned(),
            url: url.to_owned(),
            hints: browser_hints(hint),
        })
    };
    let Some(command) = SLASH.commands.iter().find(|c| c.called(&fold_vi(name).replace(' ', ""))) else {
        let query = fold_vi(rest);
        return (!query.is_empty()).then(|| site(&query).unwrap_or(Intent::OpenApp { query }));
    };
    let system = |action| Some(Intent::System(action));
    match command.id.as_str() {
        "yt" if arg.is_empty() => site("youtube"),
        "yt" => Some(youtube_search(arg)),
        "gg" if arg.is_empty() => site("google"),
        "gg" => Some(google_search(arg)),
        "map" if arg.is_empty() => site("maps"),
        "map" => Some(Intent::OpenUrl {
            label: format!("Google Maps: {arg}"),
            url: format!("https://www.google.com/maps/search/{}", url_encode(arg)),
            hints: browser_hints("maps"),
        }),
        "web" if arg.is_empty() => None,
        "web" => parse_explicit_domain(arg)
            .map(|(host, url)| Intent::OpenUrl { label: host, url, hints: browser_hints("chrome") })
            .or_else(|| site(&folded))
            .or_else(|| site(&format!("{folded} web")))
            .or_else(|| Some(google_search(arg))),
        "app" => (!folded.is_empty()).then_some(Intent::OpenApp { query: folded }),
        "vscode" => Some(Intent::OpenApp { query: "visual studio code".to_owned() }),
        // Dấu `+`, `-` bị `fold_vi` bỏ (dấu câu hai đầu) nên xét trước.
        "vol" => match (arg.trim_end_matches('%'), folded.as_str()) {
            ("+", _) | (_, "len" | "tang" | "to" | "up") => system(SysAction::VolumeUp),
            ("-", _) | (_, "xuong" | "giam" | "nho" | "down") => system(SysAction::VolumeDown),
            (_, "tat" | "bat" | "mute" | "im") => system(SysAction::VolumeMute),
            ("", _) => system(SysAction::VolumeShow),
            (level, _) => level.parse::<u8>().ok().filter(|&n| n <= 100).and_then(|n| system(SysAction::VolumeSet(n))),
        },
        "music" => match (arg, folded.as_str()) {
            (">", _) | (_, "tiep" | "bai tiep" | "next") => system(SysAction::MediaNext),
            ("<", _) | (_, "truoc" | "bai truoc" | "lai" | "prev") => system(SysAction::MediaPrev),
            (_, "" | "phat" | "dung" | "tam dung" | "play" | "pause") => system(SysAction::MediaPlayPause),
            _ => None,
        },
        "screenshot" => system(SysAction::Screenshot),
        "lock" => system(SysAction::LockScreen),
        "desktop" => system(SysAction::ShowDesktop),
        "time" => system(SysAction::TellTime),
        "fish" => match folded.as_str() {
            "thoi" | "nghi" | "dung" | "stop" => system(SysAction::StopFishing),
            _ => system(SysAction::StartFishing),
        },
        "sleep" => system(SysAction::Sleep),
        "wake" => system(SysAction::WakeUp),
        "settings" => system(SysAction::OpenSettings),
        "note" if arg.is_empty() => system(SysAction::OpenNotes),
        "note" => Some(note_intent(arg)),
        "remind" => Some(Intent::Alarm(alarms::parse_command(arg))),
        _ => None,
    }
}

/// Ghi chú từ chữ sau `/ghichu`: `#nhóm` ở đầu là tên nhóm, phần còn lại giữ nguyên như người dùng gõ.
fn note_intent(arg: &str) -> Intent {
    let arg = arg.trim();
    match arg.strip_prefix('#').map(|rest| rest.split_once(char::is_whitespace).unwrap_or((rest, ""))) {
        Some((group, text)) if !group.is_empty() && !text.trim().is_empty() => {
            Intent::Note { text: text.trim().to_owned(), group: Some(group.to_owned()) }
        }
        _ => Intent::Note { text: arg.to_owned(), group: None },
    }
}

/// Câu tự nhiên về ghi chú: "ghi lại: …", "ghi chú: …", "note: …" (có dấu hai chấm) là ghi nhanh; "mở ghi chú",
/// "xem ghi chú", "open notes" là mở cửa sổ Ghi chú. Xét trước "mở …" (mở ứng dụng).
fn parse_note(raw: &str) -> Option<Intent> {
    if let Some((head, body)) = raw.split_once(':') {
        let head = fold_vi(head);
        if matches!(head.as_str(), "ghi lai" | "ghi chu" | "ghi nho" | "note" | "take a note" | "jot down") && !body.trim().is_empty() {
            return Some(note_intent(body));
        }
    }
    let folded = fold_vi(raw);
    matches!(
        folded.as_str(),
        "mo ghi chu" | "xem ghi chu" | "ghi chu" | "so ghi chu" | "mo so ghi chu" | "open notes" | "show notes" | "my notes"
    )
    .then_some(Intent::System(SysAction::OpenNotes))
}

/// Phân tích câu người dùng gõ thành `Intent`: lệnh "/" hoặc câu tự nhiên ("mở ytb", "tăng âm lượng"). Trả `None` nếu
/// là câu trò chuyện, câu hỏi thông thường.
pub fn parse(raw: &str) -> Option<Intent> {
    if let Some(rest) = raw.trim_start().strip_prefix('/') {
        return parse_slash(rest);
    }
    if let Some(note) = parse_note(raw) {
        return Some(note);
    }
    let all_tokens = tokenize_spans(raw);
    if all_tokens.is_empty() {
        return None;
    }
    let full_folded = join_tokens(&all_tokens);
    if looks_like_question(&full_folded) {
        return None;
    }

    if let Some(sys) = parse_system(&full_folded) {
        return Some(Intent::System(sys));
    }

    let tokens = strip_outer_polite(&all_tokens);
    if tokens.is_empty() {
        return None;
    }
    let folded = join_tokens(tokens);

    if let Some(sys) = parse_system(&folded) {
        return Some(Intent::System(sys));
    }

    if let Some(web) = parse_web_or_search(raw, tokens) {
        return Some(web);
    }

    // Mẫu mở ứng dụng trên máy: chỉ kích hoạt với động từ mở rõ ràng.
    if let Some((rest, true)) = strip_open_verb(tokens) {
        // "xem" / "vào" / "vô" / "lên" thiên về web hơn là mở app cài máy, trừ khi có chữ "app"/"ứng dụng" hoặc các động từ mở app chuẩn.
        let first = tokens[0].folded.as_str();
        let app_verb = matches!(first, "mo" | "bat" | "chay" | "khoi" | "open" | "launch" | "start");
        let clean = strip_trailing_particles(rest);
        if app_verb && !clean.is_empty() && clean.len() <= 5 {
            let query = join_tokens(clean);
            // Nếu tên trùng công cụ có sẵn của Windows thì mở luôn; hoặc trả OpenApp cho AppIndex tìm.
            return Some(Intent::OpenApp { query });
        }
    }

    // Nếu Whisper bị hụt âm "mở" đầu câu mà người dùng đọc đúng tên công cụ hệ thống ("mời máy tính", "ở notepad").
    if let Some((rest, false)) = strip_open_verb(tokens) {
        let clean = strip_trailing_particles(rest);
        let query = join_tokens(clean);
        if find_builtin_tool(&query).is_some() {
            return Some(Intent::OpenApp { query });
        }
    }

    None
}

fn looks_like_question(folded: &str) -> bool {
    let question_words = ["la gi", "nhu the nao", "bao nhieu", "tai sao", "vi sao", "o dau", "khi nao", "can gi", "khong nhi", "how to", "what is", "why "];
    question_words.iter().any(|q| folded.contains(q))
}

fn parse_system(folded: &str) -> Option<SysAction> {
    let exact_or_prefix = |patterns: &[&str]| patterns.iter().any(|p| folded == *p || folded.starts_with(&format!("{p} ")));

    if exact_or_prefix(&[
        "tang am luong",
        "tang tieng",
        "to tieng len",
        "bat to len",
        "mo to len",
        "cho to tieng",
        "volume up",
        "turn up volume",
        "turn up the volume",
        "louder",
    ]) {
        return Some(SysAction::VolumeUp);
    }
    if exact_or_prefix(&[
        "giam am luong",
        "nho tieng",
        "nho tieng lai",
        "bat nho xuong",
        "mo nho thoi",
        "cho nho tieng",
        "volume down",
        "turn down volume",
        "turn down the volume",
        "quieter",
    ]) {
        return Some(SysAction::VolumeDown);
    }
    if exact_or_prefix(&[
        "tat tieng",
        "tat am",
        "tat am thanh",
        "cam tieng",
        "bat tieng",
        "mo lai tieng",
        "mute",
        "unmute",
        "toggle mute",
    ]) {
        return Some(SysAction::VolumeMute);
    }
    if matches!(
        folded,
        "dung nhac"
            | "tam dung nhac"
            | "tiep tuc nhac"
            | "phat nhac"
            | "bat nhac"
            | "tat nhac"
            | "pause music"
            | "play music"
            | "resume music"
            | "stop music"
            | "play pause"
    ) {
        return Some(SysAction::MediaPlayPause);
    }
    if exact_or_prefix(&["bai tiep", "bai tiep theo", "qua bai", "chuyen bai", "bai ke tiep", "next song", "next track", "skip song"]) {
        return Some(SysAction::MediaNext);
    }
    if exact_or_prefix(&["bai truoc", "lui bai", "quay lai bai truoc", "previous song", "previous track", "prev track"]) {
        return Some(SysAction::MediaPrev);
    }
    if exact_or_prefix(&["chup man hinh", "chup anh man hinh", "cap man hinh", "screenshot", "take screenshot", "take a screenshot"]) {
        return Some(SysAction::Screenshot);
    }
    if exact_or_prefix(&["khoa man hinh", "khoa may", "khoa may tinh", "lock screen", "lock pc", "lock computer"]) {
        return Some(SysAction::LockScreen);
    }
    if exact_or_prefix(&[
        "thu nho het cua so",
        "an het cua so",
        "ve man hinh chinh",
        "ra man hinh chinh",
        "hien man hinh chinh",
        "hien desktop",
        "show desktop",
        "minimize all",
        "minimize all windows",
    ]) {
        return Some(SysAction::ShowDesktop);
    }
    if exact_or_prefix(&[
        "may gio roi",
        "bay gio la may gio",
        "xem gio",
        "hom nay ngay may",
        "am lich hom nay",
        "thoi tiet hom nay",
        "thoi tiet sao roi",
        "troi hom nay the nao",
        "what time is it",
        "current time",
    ]) {
        return Some(SysAction::TellTime);
    }
    if exact_or_prefix(&["di cau ca", "ra ao cau ca", "ra cau ca", "cau ca di", "cau ca", "go fishing", "start fishing"]) {
        return Some(SysAction::StartFishing);
    }
    if exact_or_prefix(&["thoi cau ca", "dung cau ca", "nghi cau ca", "nghi cau", "stop fishing"]) {
        return Some(SysAction::StopFishing);
    }
    if matches!(folded, "di ngu" | "di ngu di" | "ngu di" | "ngu thoi" | "go to sleep" | "sleep now") {
        return Some(SysAction::Sleep);
    }
    if matches!(folded, "thuc day" | "thuc day di" | "day di" | "wake up") {
        return Some(SysAction::WakeUp);
    }
    if matches!(
        folded,
        "mo cai dat" | "mo cai dat pet" | "cai dat pet" | "mo cai dat tinyworld" | "open pet settings" | "tinyworld settings"
    ) {
        return Some(SysAction::OpenSettings);
    }

    // Khớp theo cặp từ khoá cho câu ngắn tự nhiên (ví dụ "tắt âm lượng máy tính", "cho tiếng to lên", "hạ nhỏ âm thanh").
    let words: Vec<&str> = folded.split_whitespace().collect();
    if words.len() <= 6 {
        let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
        if has(&["tieng", "am", "loa", "volume"]) {
            if has(&["tat", "cam", "ngat"]) {
                return Some(SysAction::VolumeMute);
            }
            if has(&["tang", "to", "lon"]) {
                return Some(SysAction::VolumeUp);
            }
            if has(&["giam", "nho", "ha", "be"]) {
                return Some(SysAction::VolumeDown);
            }
        }
    }
    None
}

fn browser_hints(first: &str) -> Vec<String> {
    let mut out = vec![first.to_owned()];
    for b in ["chrome", "google chrome", "edge", "microsoft edge", "brave", "firefox", "coc coc", "opera", "browser"] {
        if b != first {
            out.push(b.to_owned());
        }
    }
    out
}

fn strip_trailing_platform_tokens<'a>(mut tokens: &'a [SpanToken], suffixes: &[&[&str]]) -> &'a [SpanToken] {
    for pat in suffixes {
        if tokens.len() > pat.len() && ends_with_words(tokens, pat) {
            tokens = &tokens[..tokens.len() - pat.len()];
            break;
        }
    }
    tokens
}

fn parse_web_or_search(raw: &str, tokens: &[SpanToken]) -> Option<Intent> {
    if tokens.is_empty() {
        return None;
    }

    // 1. Mở hoặc tìm kiếm trực tiếp trên YouTube khi có động từ mở ("mở youtube", "mở cho tôi ytb tìm...", "mời youtube", "ở youtube"):
    if let Some((rest, is_strict)) = strip_open_verb(tokens) {
        let clean = strip_trailing_particles(rest);
        let clean_f = join_tokens(clean);
        if let Some((label, url, hint)) = known_website(&clean_f) {
            return Some(Intent::OpenUrl {
                label: label.to_owned(),
                url: url.to_owned(),
                hints: browser_hints(hint),
            });
        }
        // "mở youtube tìm <q>" hoặc "mở youtube <q>" (chấp nhận cả khi Whisper nghe lệch chữ "mở" thành "mà"/"mời" vì đã neo đúng chữ "youtube")
        if !rest.is_empty() && rest[0].folded == "youtube" && rest.len() > 1 {
            let mut q_tokens = &rest[1..];
            for search_verb in [
                &["tim", "kiem"][..],
                &["and", "search"][..],
                &["search", "for"][..],
                &["tim"][..],
                &["search"][..],
                &["phat"][..],
                &["nghe"][..],
                &["xem"][..],
                &["bat"][..],
                &["mo"][..],
            ] {
                if q_tokens.len() > search_verb.len() && starts_with_words(q_tokens, search_verb) {
                    q_tokens = &q_tokens[search_verb.len()..];
                    break;
                }
            }
            let q_tokens = strip_trailing_platform_tokens(q_tokens, &[&["tren", "youtube"], &["o", "youtube"], &["on", "youtube"]]);
            let q = raw_span(raw, q_tokens);
            if !q.is_empty() {
                return Some(youtube_search(q));
            }
        }
        if !rest.is_empty() && rest[0].folded == "google" && rest.len() > 1 {
            let mut q_tokens = &rest[1..];
            for search_verb in [&["tim", "kiem"][..], &["search", "for"][..], &["tim"][..], &["search"][..], &["tra"][..]] {
                if q_tokens.len() > search_verb.len() && starts_with_words(q_tokens, search_verb) {
                    q_tokens = &q_tokens[search_verb.len()..];
                    break;
                }
            }
            let q_tokens = strip_trailing_platform_tokens(q_tokens, &[&["tren", "google"], &["o", "google"], &["on", "google"]]);
            let q = raw_span(raw, q_tokens);
            if !q.is_empty() {
                return Some(google_search(q));
            }
        }
        // Tên miền trực tiếp, ví dụ "mở vnexpress.net" hoặc "open https://rust-lang.org"
        if is_strict && clean.len() == 1 {
            let raw_target = raw_span(raw, clean);
            if let Some((label, url)) = parse_explicit_domain(raw_target) {
                return Some(Intent::OpenUrl {
                    label,
                    url,
                    hints: browser_hints("chrome"),
                });
            }
        }
    }

    // 2. Các mẫu tìm kiếm trực tiếp trên YouTube không bắt đầu bằng "mở":
    // "search ytb <q>", "tìm youtube <q>", "mở nhạc <q>", "bật nhạc <q>", "tìm <q> trên youtube"
    const YT_SEARCH_PREFIXES: &[&[&str]] = &[
        &["search", "youtube", "for"],
        &["search", "on", "youtube"],
        &["search", "youtube"],
        &["tim", "kiem", "tren", "youtube"],
        &["tim", "tren", "youtube"],
        &["tim", "youtube"],
        &["youtube", "search"],
        &["play", "on", "youtube"],
        &["mo", "nhac"],
        &["bat", "nhac"],
        &["nghe", "nhac"],
        &["phat", "nhac"],
    ];
    for pat in YT_SEARCH_PREFIXES {
        if tokens.len() > pat.len() && starts_with_words(tokens, pat) {
            let q_tokens = strip_trailing_platform_tokens(
                &tokens[pat.len()..],
                &[&["tren", "youtube"], &["o", "youtube"], &["on", "youtube"]],
            );
            let q = raw_span(raw, q_tokens);
            if !q.is_empty() {
                return Some(youtube_search(q));
            }
        }
    }

    // Mẫu "<động từ> <nội dung> trên youtube"
    for verb in [
        &["tim", "kiem"][..],
        &["tim"][..],
        &["search"][..],
        &["mo"][..],
        &["bat"][..],
        &["phat"][..],
        &["nghe"][..],
        &["xem"][..],
        &["play"][..],
    ] {
        if tokens.len() > verb.len() + 2 && starts_with_words(tokens, verb) {
            for suffix in [&["tren", "youtube"][..], &["o", "youtube"][..], &["on", "youtube"][..]] {
                if tokens.len() > verb.len() + suffix.len() && ends_with_words(tokens, suffix) {
                    let mid = &tokens[verb.len()..tokens.len() - suffix.len()];
                    let q = raw_span(raw, mid);
                    if !q.is_empty() {
                        return Some(youtube_search(q));
                    }
                }
            }
        }
    }

    // 3. Tìm kiếm trên Google:
    const GOOGLE_PREFIXES: &[&[&str]] = &[
        &["search", "google", "for"],
        &["search", "on", "google"],
        &["search", "google"],
        &["tim", "kiem", "tren", "google"],
        &["tim", "tren", "google"],
        &["tim", "google"],
        &["tra", "google"],
        &["google", "search"],
        &["tim", "kiem"],
        &["tra", "cuu"],
        &["search", "for"],
    ];
    for pat in GOOGLE_PREFIXES {
        if tokens.len() > pat.len() && starts_with_words(tokens, pat) {
            let q_tokens = strip_trailing_platform_tokens(
                &tokens[pat.len()..],
                &[&["tren", "google"], &["o", "google"], &["on", "google"]],
            );
            let q = raw_span(raw, q_tokens);
            if !q.is_empty() {
                return Some(google_search(q));
            }
        }
    }
    for verb in [&["tim"][..], &["search"][..], &["tra"][..]] {
        if tokens.len() > verb.len() + 2 && starts_with_words(tokens, verb) {
            for suffix in [&["tren", "google"][..], &["o", "google"][..], &["on", "google"][..]] {
                if tokens.len() > verb.len() + suffix.len() && ends_with_words(tokens, suffix) {
                    let mid = &tokens[verb.len()..tokens.len() - suffix.len()];
                    let q = raw_span(raw, mid);
                    if !q.is_empty() {
                        return Some(google_search(q));
                    }
                }
            }
        }
    }

    // 4. Bản đồ Google Maps có địa điểm:
    const MAPS_PREFIXES: &[&[&str]] = &[
        &["tim", "duong", "toi"],
        &["tim", "duong", "den"],
        &["chi", "duong", "toi"],
        &["chi", "duong", "den"],
        &["mo", "ban", "do"],
        &["ban", "do", "toi"],
    ];
    for pat in MAPS_PREFIXES {
        if tokens.len() > pat.len() && starts_with_words(tokens, pat) {
            let place = raw_span(raw, &tokens[pat.len()..]);
            if !place.is_empty() {
                return Some(Intent::OpenUrl {
                    label: format!("Google Maps: {place}"),
                    url: format!("https://www.google.com/maps/search/{}", url_encode(place)),
                    hints: browser_hints("maps"),
                });
            }
        }
    }

    // 5. Câu lệnh ngắn chỉ đọc đúng tên trang web (khi micro lỡ cắt mất chữ "mở" ở đầu câu, ví dụ chỉ thu được "YouTube" hoặc "i tê bê"):
    let bare = strip_trailing_particles(tokens);
    let bare_f = join_tokens(bare);
    if matches!(
        bare_f.as_str(),
        "youtube" | "google" | "facebook" | "messenger" | "github" | "gmail" | "chatgpt" | "tiktok" | "netflix" | "zalo web" | "youtube music"
    ) {
        if let Some((label, url, hint)) = known_website(&bare_f) {
            return Some(Intent::OpenUrl {
                label: label.to_owned(),
                url: url.to_owned(),
                hints: browser_hints(hint),
            });
        }
    }

    None
}

fn youtube_search(query: &str) -> Intent {
    let q = query.trim();
    Intent::OpenUrl {
        label: format!("YouTube: {q}"),
        url: format!("https://www.youtube.com/results?search_query={}", url_encode(q)),
        hints: browser_hints("youtube"),
    }
}

fn google_search(query: &str) -> Intent {
    let q = query.trim();
    Intent::OpenUrl {
        label: format!("Google: {q}"),
        url: format!("https://www.google.com/search?q={}", url_encode(q)),
        hints: browser_hints("google"),
    }
}

/// Trang web quen: các tên gọi (đã bỏ dấu), tên hiện ra, địa chỉ, gợi ý tìm icon. `/web` liệt kê theo thứ tự này.
const KNOWN_SITES: &[(&[&str], &str, &str, &str)] = &[
    (&["youtube", "ytb", "yt", "you tube"], "YouTube", "https://www.youtube.com", "youtube"),
    (&["google", "gg"], "Google", "https://www.google.com", "chrome"),
    (&["facebook", "fb", "face"], "Facebook", "https://www.facebook.com", "facebook"),
    (&["messenger", "mess"], "Messenger", "https://www.messenger.com", "messenger"),
    (&["zalo web"], "Zalo Web", "https://chat.zalo.me", "zalo"),
    (&["gmail", "mail", "hom thu", "email"], "Gmail", "https://mail.google.com", "gmail"),
    (&["google maps", "maps", "ban do"], "Google Maps", "https://www.google.com/maps", "maps"),
    (&["google dich", "dich", "google translate", "translate"], "Google Translate", "https://translate.google.com", "chrome"),
    (&["chatgpt", "chat gpt", "gpt"], "ChatGPT", "https://chatgpt.com", "chatgpt"),
    (&["claude", "claude ai"], "Claude", "https://claude.ai", "claude"),
    (&["gemini", "google gemini"], "Gemini", "https://gemini.google.com", "chrome"),
    // Không gọi "telegram" để "mở telegram" vẫn là mở app trên máy (máy không có thì báo không có).
    (&["telegram web", "tele web"], "Telegram Web", "https://web.telegram.org", "telegram"),
    (&["github", "git hub"], "GitHub", "https://github.com", "github"),
    (&["tiktok", "tik tok"], "TikTok", "https://www.tiktok.com", "tiktok"),
    (&["youtube music", "yt music"], "YouTube Music", "https://music.youtube.com", "youtube"),
    (&["netflix"], "Netflix", "https://www.netflix.com", "netflix"),
    (&["reddit"], "Reddit", "https://www.reddit.com", "chrome"),
];

fn known_website(folded: &str) -> Option<(&'static str, &'static str, &'static str)> {
    KNOWN_SITES.iter().find(|(names, label, ..)| names.contains(&folded) || fold_vi(label) == folded).map(|&(_, label, url, hint)| (label, url, hint))
}

fn parse_explicit_domain(token: &str) -> Option<(String, String)> {
    let t = token.trim();
    if t.contains(char::is_whitespace) || t.chars().any(|c| c.is_control() || c == '"') {
        return None;
    }
    if t.starts_with("https://") || t.starts_with("http://") {
        let host = t.split("//").nth(1)?.split('/').next()?.to_owned();
        return (!host.is_empty()).then(|| (host, t.to_owned()));
    }
    let common_tlds = [".com", ".vn", ".net", ".org", ".io", ".dev", ".edu", ".gov", ".app", ".ai", ".me", ".tv"];
    if common_tlds.iter().any(|tld| t.to_ascii_lowercase().ends_with(tld) || t.to_ascii_lowercase().contains(&format!("{tld}/")))
        && t.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'/' | b'_' | b'?' | b'=' | b'&'))
    {
        let host = t.split('/').next()?.to_owned();
        return Some((host, format!("https://{t}")));
    }
    None
}

/// Mã hoá chuỗi tìm kiếm thành query URL an toàn (`%XX`, khoảng trắng thành `+`).
pub fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.trim().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn find_drive_or_folder(folded: &str) -> Option<LaunchTarget> {
    let explorer_hints = || vec!["file explorer".to_owned(), "explorer".to_owned(), "this pc".to_owned()];

    // 1. Thư mục phổ biến của Windows:
    if let Some(profile) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        let special = match folded {
            "download" | "downloads" | "tai xuong" | "tai ve" | "muc tai xuong" | "thu muc tai xuong"
            | "thu muc download" | "thu muc downloads" | "file tai ve" => Some(("Downloads", profile.join("Downloads"))),
            "document" | "documents" | "tai lieu" | "thu muc tai lieu" => Some(("Documents", profile.join("Documents"))),
            "picture" | "pictures" | "thu muc anh" | "thu muc hinh anh" => Some(("Pictures", profile.join("Pictures"))),
            "video" | "videos" | "thu muc video" => Some(("Videos", profile.join("Videos"))),
            "music" | "thu muc nhac" => Some(("Music", profile.join("Music"))),
            _ => None,
        };
        if let Some((label, path)) = special {
            return Some(LaunchTarget {
                label: label.to_owned(),
                target: path.to_string_lossy().into_owned(),
                hints: explorer_hints(),
            });
        }
    }
    if matches!(folded, "thung rac" | "recycle bin") {
        return Some(LaunchTarget {
            label: "Recycle Bin".into(),
            target: "shell:RecycleBinFolder".into(),
            hints: vec!["recycle bin".into(), "thung rac".into(), "file explorer".into()],
        });
    }

    // 2. Các ổ đĩa C:, D:, E:, F:, G:... (cả gõ chữ lẫn phiên âm tiếng Việt từ PhoWhisper như "ổ đê", "ủ đê", "ổ điến", "ồhe"):
    let slurred_drive = match folded {
        "oc" | "oxe" => Some('C'),
        "od" | "ode" => Some('D'),
        "oe" | "ohe" | "ue" | "uhe" => Some('E'),
        "of" | "oep" => Some('F'),
        "og" => Some('G'),
        _ => None,
    };
    if let Some(letter) = slurred_drive {
        return Some(drive_target(letter));
    }

    // Gõ trực tiếp ký hiệu ổ đĩa như "c:", "d:", "e:\"
    let trimmed_slash = folded.trim_end_matches(['\\', '/']);
    if trimmed_slash.len() == 2 && trimmed_slash.ends_with(':') {
        let ch = trimmed_slash.as_bytes()[0] as char;
        if ch.is_ascii_alphabetic() {
            return Some(drive_target(ch.to_ascii_uppercase()));
        }
    }

    // Mẫu "<ổ / ủ / ổ đĩa / ổ cứng / đĩa / drive> <chữ cái>" hoặc "<chữ cái> drive"
    let mut rest = None;
    for prefix in ["o dia ", "u dia ", "o cung ", "dia cung ", "o ", "u ", "dia ", "drive "] {
        if let Some(after) = folded.strip_prefix(prefix) {
            rest = Some(after.trim());
            break;
        }
    }
    if rest.is_none() {
        if let Some(before) = folded.strip_suffix(" drive") {
            rest = Some(before.trim());
        }
    }

    let token = rest?.trim_end_matches([':', '\\', '/']).trim();
    let letter = match token {
        "c" | "xe" | "ce" | "se" | "xi" | "si" | "ci" => Some('C'),
        "d" | "de" | "di" | "dien" | "den" | "do" => Some('D'),
        "e" | "he" | "eh" | "ea" => Some('E'),
        "f" | "ep" | "ef" | "eph" | "pho" => Some('F'),
        "g" | "go" | "gi" | "zi" | "ji" => Some('G'),
        "h" | "hat" | "ho" | "ech" => Some('H'),
        s if s.len() == 1 && s.as_bytes()[0].is_ascii_alphabetic() => Some((s.as_bytes()[0] as char).to_ascii_uppercase()),
        _ => None,
    }?;
    Some(drive_target(letter))
}

fn drive_target(letter: char) -> LaunchTarget {
    LaunchTarget {
        label: format!("{letter}:\\"),
        target: format!("{letter}:\\"),
        hints: vec!["file explorer".into(), "explorer".into(), "this pc".into()],
    }
}

/// Công cụ có sẵn của Windows: các tên gọi (đã bỏ dấu), tên hiện ra, lệnh chạy, gợi ý tìm icon. `/app` liệt kê đầu tiên.
const BUILTIN_TOOLS: &[(&[&str], &str, &str, &[&str])] = &[
    (&["may tinh", "may tinh bo tui", "calculator", "calc"], "Calculator", "calc.exe", &["calculator", "may tinh"]),
    (&["notepad", "ghi chu", "so tay"], "Notepad", "notepad.exe", &["notepad"]),
    (&["paint", "ve", "ms paint"], "Paint", "mspaint.exe", &["paint"]),
    (&["this pc", "my computer"], "This PC", "shell:MyComputerFolder", &["this pc", "file explorer", "explorer"]),
    (&["explorer", "file explorer", "thu muc"], "File Explorer", "explorer.exe", &["file explorer", "explorer", "this pc"]),
    (&["task manager", "quan ly tac vu"], "Task Manager", "taskmgr.exe", &["task manager"]),
    (&["cmd", "command prompt"], "Command Prompt", "cmd.exe", &["command prompt", "cmd", "terminal"]),
    (&["powershell", "terminal", "windows terminal"], "Terminal", "powershell.exe", &["terminal", "windows terminal", "powershell"]),
    (&["control panel", "bang dieu khien"], "Control Panel", "control.exe", &["control panel"]),
    (&["cai dat windows", "cai dat may", "windows settings", "system settings"], "Windows Settings", "ms-settings:", &["settings", "cai dat"]),
    (&["snipping tool", "cong cu cat"], "Snipping Tool", "ms-screenclip:", &["snipping tool"]),
];

fn find_builtin_tool(folded: &str) -> Option<LaunchTarget> {
    if let Some(drive_or_dir) = find_drive_or_folder(folded) {
        return Some(drive_or_dir);
    }
    let &(_, label, target, hints) = BUILTIN_TOOLS.iter().find(|(names, label, ..)| names.contains(&folded) || fold_vi(label) == folded)?;
    Some(LaunchTarget {
        label: label.to_owned(),
        target: target.to_owned(),
        hints: hints.iter().map(|s| (*s).to_owned()).collect(),
    })
}

fn expand_app_alias(folded: &str) -> &str {
    match folded {
        "vscode" | "vs code" | "code" => "visual studio code",
        "chrome" | "gg chrome" | "trinh duyet" | "browser" => "google chrome",
        "edge" => "microsoft edge",
        "coccoc" | "coc coc" => "coc coc",
        "ppt" => "powerpoint",
        "ps" => "photoshop",
        "obs" => "obs studio",
        "tele" => "telegram",
        "riot" | "riot game" | "riot games" | "rai ot" => "riot client",
        "lol" | "lien minh" | "lien minh huyen thoai" => "league of legends",
        "tft" | "dtcl" => "dau truong chan ly",
        other => other,
    }
}

fn score_app(entry_folded: &str, query: &str) -> u32 {
    if query.is_empty() || entry_folded.is_empty() {
        return 0;
    }
    if entry_folded == query {
        return 100;
    }
    if entry_folded.starts_with(&format!("{query} ")) || entry_folded.ends_with(&format!(" {query}")) {
        return 85;
    }
    if entry_folded.split_whitespace().any(|w| w == query) {
        return 75;
    }
    if entry_folded.starts_with(query) && query.len() >= 3 {
        return 60;
    }
    // Đầu một chữ trong tên ("studio" trong "OBS Studio"), không lấy giữa chữ ("tel" trong "Intel"): khớp nhầm thì pet
    // mở sai app thay vì báo máy không có.
    if query.len() >= 3 && entry_folded.split_whitespace().any(|w| w.starts_with(query)) {
        return 40;
    }
    // Gõ dài thì giữa chữ cũng được ("office" trong "LibreOffice"; "tel" trong "Intel" thì không).
    if query.len() >= 5 && entry_folded.contains(query) {
        return 30;
    }
    0
}

fn scan_shortcuts() -> Vec<AppEntry> {
    let mut dirs = Vec::new();
    for var in ["USERPROFILE", "PUBLIC"] {
        if let Some(base) = std::env::var_os(var) {
            dirs.push(PathBuf::from(base).join("Desktop"));
        }
    }
    for var in ["APPDATA", "ProgramData"] {
        if let Some(base) = std::env::var_os(var) {
            dirs.push(PathBuf::from(base).join(r"Microsoft\Windows\Start Menu\Programs"));
        }
    }
    let mut out = Vec::new();
    for dir in dirs {
        collect_shortcuts(&dir, 0, &mut out);
    }
    // Ứng dụng không có shortcut (cài từ Microsoft Store...) mà Start, ô tìm kiếm của Windows vẫn thấy.
    for entry in scan_apps_folder() {
        if !out.iter().any(|existing| existing.folded == entry.folded) {
            out.push(entry);
        }
    }
    out
}

/// Tên bỏ qua: gỡ cài đặt, tài liệu, trợ giúp.
fn is_noise(folded: &str) -> bool {
    folded.is_empty()
        || folded.contains("uninstall")
        || folded.contains("go cai dat")
        || folded.contains("readme")
        || folded.contains("help")
}

/// Danh sách ứng dụng của Windows (`shell:AppsFolder`, cũng là danh sách của Start và ô tìm kiếm). Mở bằng
/// `shell:AppsFolder\<mã ứng dụng>`.
#[cfg(windows)]
fn scan_apps_folder() -> Vec<AppEntry> {
    use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{
        BHID_EnumItems, IEnumShellItems, IShellItem, SHGetKnownFolderItem, FOLDERID_AppsFolder, KF_FLAG_DEFAULT,
        SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
    };

    let text = |item: &IShellItem, kind: SIGDN| unsafe {
        let raw = item.GetDisplayName(kind).ok()?;
        let value = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const _));
        value
    };
    let mut out = Vec::new();
    unsafe {
        // Luồng đã có COM (kiểu khác) thì lỗi `RPC_E_CHANGED_MODE` nhưng vẫn dùng được.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let Ok(folder) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) else {
            return out;
        };
        let Ok(items) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else {
            return out;
        };
        loop {
            let mut batch = [None];
            let mut fetched = 0u32;
            if items.Next(&mut batch, Some(&mut fetched)).is_err() || fetched == 0 {
                break;
            }
            let Some(item) = batch[0].take() else {
                break;
            };
            let (Some(name), Some(id)) = (text(&item, SIGDN_NORMALDISPLAY), text(&item, SIGDN_PARENTRELATIVEPARSING))
            else {
                continue;
            };
            let folded = fold_vi(&name);
            if is_noise(&folded) || out.iter().any(|existing: &AppEntry| existing.folded == folded) {
                continue;
            }
            out.push(AppEntry { name: name.trim().to_owned(), folded, path: PathBuf::from(format!(r"shell:AppsFolder\{id}")) });
        }
    }
    out
}

#[cfg(not(windows))]
fn scan_apps_folder() -> Vec<AppEntry> {
    Vec::new()
}

fn collect_shortcuts(dir: &Path, depth: usize, out: &mut Vec<AppEntry>) {
    if depth > MAX_SCAN_DEPTH {
        return;
    }
    let Ok(read) = fs::read_dir(dir) else {
        return;
    };
    for item in read.flatten() {
        let path = item.path();
        if path.is_dir() {
            collect_shortcuts(&path, depth + 1, out);
            continue;
        }
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default();
        if !ext.eq_ignore_ascii_case("lnk") && !ext.eq_ignore_ascii_case("url") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let folded = fold_vi(stem);
        if is_noise(&folded) {
            continue;
        }
        if !out.iter().any(|existing| existing.folded == folded) {
            out.push(AppEntry {
                name: stem.trim().to_owned(),
                folded,
                path,
            });
        }
    }
}

/// Phân giải câu người dùng gõ thành hành động cụ thể (`Resolved`).
pub fn resolve(raw: &str, index: &Arc<AppIndex>) -> Resolved {
    match parse(raw) {
        Some(Intent::OpenUrl { label, url, hints }) => Resolved::Launch(LaunchTarget { label, target: url, hints }),
        Some(Intent::OpenApp { query }) => match index.find(&query) {
            Pick::One(target) => Resolved::Launch(target),
            Pick::Several { choices, close } => {
                Resolved::Choose { query, choices: choices.into_iter().map(|target| target.label).collect(), close }
            }
            Pick::None => Resolved::AppNotFound(query),
        },
        Some(Intent::System(sys)) => Resolved::System(sys),
        Some(Intent::Note { text, group }) => Resolved::Note { text, group },
        Some(Intent::Alarm(command)) => Resolved::Alarm(command),
        None => Resolved::NotCommand,
    }
}

/// Mở ngay một `LaunchTarget` bằng Windows Shell.
pub fn execute_launch(target: &LaunchTarget) -> bool {
    shell_open(&target.target)
}

/// Khoá máy, thu nhỏ mọi cửa sổ. Âm lượng, nhạc ở `system.rs`; chụp màn hình và các lệnh thuộc về pet (`TellTime`,
/// `StartFishing`, `Sleep`...) do overlay tự xử lý.
#[cfg(windows)]
pub fn execute_system_os(action: SysAction) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, SendMessageW, WM_COMMAND};

    match action {
        SysAction::LockScreen => {
            #[link(name = "user32")]
            extern "system" {
                fn LockWorkStation() -> i32;
            }
            unsafe { LockWorkStation() != 0 }
        }
        SysAction::ShowDesktop => unsafe {
            let class: Vec<u16> = "Shell_TrayWnd\0".encode_utf16().collect();
            let tray = FindWindowW(class.as_ptr(), std::ptr::null());
            if tray.is_null() {
                false
            } else {
                // MIN_ALL = 419 trên Shell_TrayWnd thu nhỏ toàn bộ cửa sổ để hiện Desktop.
                SendMessageW(tray, WM_COMMAND, 419, 0);
                true
            }
        },
        _ => true,
    }
}

#[cfg(not(windows))]
pub fn execute_system_os(_action: SysAction) -> bool {
    false
}

/// Câu trả lời có sẵn của pet cho lệnh `action` theo ngôn ngữ `lang`. Âm lượng, nhạc trả lời theo kết quả thật
/// (`system::run`); ở đây chỉ là câu báo không làm được.
pub fn system_reply(action: SysAction, lang: Lang) -> String {
    let key = match action {
        SysAction::VolumeUp
        | SysAction::VolumeDown
        | SysAction::VolumeMute
        | SysAction::VolumeSet(_)
        | SysAction::VolumeShow => "assistant.replies.volumeFailed",
        SysAction::MediaPlayPause | SysAction::MediaNext | SysAction::MediaPrev => "assistant.replies.mediaNone",
        SysAction::Screenshot => "assistant.replies.screenshot",
        SysAction::LockScreen => "assistant.replies.lockScreen",
        SysAction::ShowDesktop => "assistant.replies.showDesktop",
        SysAction::TellTime => "assistant.replies.tellTime",
        SysAction::StartFishing => "assistant.replies.startFishing",
        SysAction::StopFishing => "assistant.replies.stopFishing",
        SysAction::Sleep => "assistant.replies.sleep",
        SysAction::WakeUp => "assistant.replies.wakeUp",
        SysAction::OpenSettings => "assistant.replies.openSettings",
        SysAction::OpenNotes => "assistant.replies.openNotes",
    };
    lang.t(key)
}

/// Tìm vị trí icon tương ứng trên màn hình hiện tại (ưu tiên icon Desktop không bị cửa sổ che, sau đó tới icon dưới
/// Taskbar, cuối cùng rơi về nút Start ở góc Taskbar để pet luôn có đích chạy tới).
pub fn locate_icon(hints: &[String], geometry: &Geometry, windows: &[WindowInfo]) -> IconSpot {
    let folded_hints: Vec<String> = hints.iter().map(|h| fold_vi(h)).filter(|h| !h.is_empty()).collect();
    if let Some(found) = query_screen_icons(&folded_hints, geometry, windows) {
        return found;
    }
    // Không tìm thấy icon riêng (hoặc Desktop bị cửa sổ che kín, app chưa ghim Taskbar): chạy tới vị trí nút Start.
    let area = &geometry.screen.work_area;
    IconSpot {
        x: (area.x + 48.0).min(area.x + area.width / 2.0),
        y: area.y + area.height,
        desktop: false,
    }
}

fn covered_by_window(windows: &[WindowInfo], x: f64, y: f64) -> bool {
    windows.iter().any(|w| {
        let Rect { x: rx, y: ry, width, height } = w.rect;
        x >= rx && x <= rx + width && y >= ry && y <= ry + height
    })
}

#[cfg(windows)]
fn query_screen_icons(hints: &[String], geometry: &Geometry, windows: &[WindowInfo]) -> Option<IconSpot> {
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, TreeScope_Children};

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let area = &geometry.screen.work_area;

        // 1. Tìm icon ngoài Desktop (SysListView32 nằm trong Progman hoặc WorkerW).
        // Desktop tắt "Hiện icon" (chuột phải Desktop > View) thì icon vẫn có trong danh sách nhưng không thấy: bỏ qua.
        let shown = |listview| windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(listview).as_bool();
        if let Some(listview) = find_desktop_listview().filter(|&listview| shown(listview)) {
            if let (Ok(root), Ok(cond)) = (uia.ElementFromHandle(listview), uia.CreateTrueCondition()) {
                if let Ok(items) = root.FindAll(TreeScope_Children, &cond) {
                    let count = items.Length().unwrap_or(0);
                    let mut best_desktop: Option<(u32, IconSpot)> = None;
                    for idx in 0..count {
                        let Ok(el) = items.GetElement(idx) else { continue };
                        let Ok(name) = el.CurrentName() else { continue };
                        let Ok(rect) = el.CurrentBoundingRectangle() else { continue };
                        if rect.right <= rect.left || rect.bottom <= rect.top {
                            continue;
                        }
                        let cx = f64::from(rect.left + rect.right) / 2.0;
                        let cy = f64::from(rect.top + rect.bottom) / 2.0;
                        let (lx, ly) = geometry.to_local(cx, cy);
                        if lx < area.x || lx > area.x + area.width || ly < area.y || ly > area.y + area.height {
                            continue;
                        }
                        if covered_by_window(windows, lx, ly) {
                            continue;
                        }
                        let score = best_hint_score(&fold_vi(&name.to_string()), hints);
                        if score > 0 && best_desktop.is_none_or(|(best, _)| score > best) {
                            best_desktop = Some((score, IconSpot { x: lx, y: ly, desktop: true }));
                        }
                    }
                    if let Some((score, spot)) = best_desktop {
                        // Khớp trực tiếp tên app/web trên Desktop thì nhảy lên gõ vào icon Desktop luôn!
                        if score >= 60 {
                            return Some(spot);
                        }
                        // Nếu chỉ khớp trình duyệt dự phòng, xem thêm Taskbar có khớp cao hơn không.
                        if let Some((tb_score, tb_spot)) = find_taskbar_icon(&uia, hints, geometry) {
                            return Some(if tb_score > score { tb_spot } else { spot });
                        }
                        return Some(spot);
                    }
                }
            }
        }

        // 2. Tìm nút ứng dụng trên Taskbar (hoặc nút Start nếu không có icon riêng).
        if let Some((_, spot)) = find_taskbar_icon(&uia, hints, geometry) {
            return Some(spot);
        }
        let start_hints = [String::from("start"), String::from("bat dau")];
        if let Some((_, spot)) = find_taskbar_icon(&uia, &start_hints, geometry) {
            return Some(spot);
        }
        None
    }
}

#[cfg(windows)]
unsafe fn find_desktop_listview() -> Option<windows::Win32::Foundation::HWND> {
    use windows::core::{w, BOOL};
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, FindWindowExW, FindWindowW};

    let child_listview = |parent: HWND| -> Option<HWND> {
        let defview = FindWindowExW(Some(parent), None, w!("SHELLDLL_DefView"), None).ok()?;
        if defview.is_invalid() {
            return None;
        }
        let lv = FindWindowExW(Some(defview), None, w!("SysListView32"), None).ok()?;
        (!lv.is_invalid()).then_some(lv)
    };

    if let Ok(progman) = FindWindowW(w!("Progman"), None) {
        if !progman.is_invalid() {
            if let Some(lv) = child_listview(progman) {
                return Some(lv);
            }
        }
    }

    let mut found: Option<HWND> = None;
    extern "system" fn enum_worker(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            let out = &mut *(lparam.0 as *mut Option<HWND>);
            if let Ok(defview) =
                windows::Win32::UI::WindowsAndMessaging::FindWindowExW(Some(hwnd), None, windows::core::w!("SHELLDLL_DefView"), None)
            {
                if !defview.is_invalid() {
                    if let Ok(lv) = windows::Win32::UI::WindowsAndMessaging::FindWindowExW(
                        Some(defview),
                        None,
                        windows::core::w!("SysListView32"),
                        None,
                    ) {
                        if !lv.is_invalid() {
                            *out = Some(lv);
                            return BOOL(0);
                        }
                    }
                }
            }
            BOOL(1)
        }
    }
    let _ = EnumWindows(Some(enum_worker), LPARAM(&mut found as *mut Option<HWND> as isize));
    found
}

#[cfg(windows)]
unsafe fn find_taskbar_icon(
    uia: &windows::Win32::UI::Accessibility::IUIAutomation,
    hints: &[String],
    geometry: &Geometry,
) -> Option<(u32, IconSpot)> {
    use windows::core::w;
    use windows::Win32::UI::Accessibility::{TreeScope_Descendants, UIA_ButtonControlTypeId};
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;

    let tray = FindWindowW(w!("Shell_TrayWnd"), None).ok()?;
    if tray.is_invalid() {
        return None;
    }
    let root = uia.ElementFromHandle(tray).ok()?;
    let cond = uia.CreateTrueCondition().ok()?;
    let buttons = root.FindAll(TreeScope_Descendants, &cond).ok()?;
    let count = buttons.Length().unwrap_or(0);
    let area = &geometry.screen.work_area;
    let mut best: Option<(u32, IconSpot)> = None;
    for idx in 0..count {
        let Ok(el) = buttons.GetElement(idx) else { continue };
        if el.CurrentControlType() != Ok(UIA_ButtonControlTypeId) {
            continue;
        }
        let Ok(name) = el.CurrentName() else { continue };
        let Ok(rect) = el.CurrentBoundingRectangle() else { continue };
        if rect.right <= rect.left || rect.bottom <= rect.top {
            continue;
        }
        let cx = f64::from(rect.left + rect.right) / 2.0;
        let (lx, _) = geometry.to_local(cx, f64::from(rect.top));
        if lx < area.x || lx > area.x + area.width {
            continue;
        }
        let score = best_hint_score(&fold_vi(&name.to_string()), hints);
        if score > 0 && best.is_none_or(|(b, _)| score > b) {
            best = Some((
                score,
                IconSpot {
                    x: lx.clamp(area.x + 24.0, (area.x + area.width - 24.0).max(area.x)),
                    y: area.y + area.height,
                    desktop: false,
                },
            ));
        }
    }
    best
}

#[cfg(not(windows))]
fn query_screen_icons(_hints: &[String], _geometry: &Geometry, _windows: &[WindowInfo]) -> Option<IconSpot> {
    None
}

fn best_hint_score(item_folded: &str, hints: &[String]) -> u32 {
    hints
        .iter()
        .enumerate()
        .map(|(rank, hint)| {
            // Ưu tiên gợi ý đầu tiên (tên trang/app chính) cao hơn gợi ý trình duyệt dự phòng phía sau.
            let base = score_app(item_folded, hint);
            if base == 0 {
                0
            } else {
                base.saturating_sub((rank as u32).min(3) * 8)
            }
        })
        .max()
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bo_dau_tieng_viet_chuan() {
        assert_eq!(fold_vi("  Mở YouTube tìm Đen Vâu!! "), "mo youtube tim den vau");
        assert_eq!(fold_vi("Ê Boggo, bật VS Code giùm mình nhé."), "ê boggo bat vs code gium minh nhe".replace('ê', "e"));
    }

    #[test]
    fn bat_lenh_mo_youtube_va_tim_kiem_youtube() {
        assert_eq!(
            parse("mở ytb"),
            Some(Intent::OpenUrl {
                label: "YouTube".into(),
                url: "https://www.youtube.com".into(),
                hints: browser_hints("youtube"),
            })
        );
        assert_eq!(
            parse("Ê pet, mở YouTube tìm nhạc Lofi Chill nhé!"),
            Some(Intent::OpenUrl {
                label: "YouTube: nhạc Lofi Chill".into(),
                url: "https://www.youtube.com/results?search_query=nh%E1%BA%A1c+Lofi+Chill".into(),
                hints: browser_hints("youtube"),
            })
        );
        assert_eq!(
            parse("search ytb Sơn Tùng MTP"),
            Some(Intent::OpenUrl {
                label: "YouTube: Sơn Tùng MTP".into(),
                url: "https://www.youtube.com/results?search_query=S%C6%A1n+T%C3%B9ng+MTP".into(),
                hints: browser_hints("youtube"),
            })
        );
        assert_eq!(
            parse("tìm cách nấu phở bò trên youtube"),
            Some(Intent::OpenUrl {
                label: "YouTube: cách nấu phở bò".into(),
                url: "https://www.youtube.com/results?search_query=c%C3%A1ch+n%E1%BA%A5u+ph%E1%BB%9F+b%C3%B2".into(),
                hints: browser_hints("youtube"),
            })
        );
    }

    #[test]
    fn bat_lenh_tim_google_va_mo_trang_web() {
        assert_eq!(
            parse("tìm google thời tiết Đà Lạt"),
            Some(Intent::OpenUrl {
                label: "Google: thời tiết Đà Lạt".into(),
                url: "https://www.google.com/search?q=th%E1%BB%9Di+ti%E1%BA%BFt+%C4%90%C3%A0+L%E1%BA%A1t".into(),
                hints: browser_hints("google"),
            })
        );
        assert_eq!(
            parse("mở github"),
            Some(Intent::OpenUrl {
                label: "GitHub".into(),
                url: "https://github.com".into(),
                hints: browser_hints("github"),
            })
        );
        assert_eq!(
            parse("mở vnexpress.net"),
            Some(Intent::OpenUrl {
                label: "vnexpress.net".into(),
                url: "https://vnexpress.net".into(),
                hints: browser_hints("chrome"),
            })
        );
    }

    #[test]
    fn bat_lenh_mo_ung_dung_va_lenh_he_thong() {
        assert_eq!(parse("mở vscode"), Some(Intent::OpenApp { query: "vscode".into() }));
        assert_eq!(parse("bật máy tính lên"), Some(Intent::OpenApp { query: "may tinh".into() }));
        assert_eq!(parse("tăng âm lượng"), Some(Intent::System(SysAction::VolumeUp)));
        assert_eq!(parse("qua bài tiếp theo"), Some(Intent::System(SysAction::MediaNext)));
        assert_eq!(parse("thu nhỏ hết cửa sổ"), Some(Intent::System(SysAction::ShowDesktop)));
        assert_eq!(parse("đi câu cá đi"), Some(Intent::System(SysAction::StartFishing)));

        let index = Arc::new(AppIndex::default());
        assert_eq!(
            resolve("mở máy tính", &index),
            Resolved::Launch(LaunchTarget {
                label: "Calculator".into(),
                target: "calc.exe".into(),
                hints: vec!["calculator".into(), "may tinh".into()],
            })
        );
    }

    #[test]
    fn cau_hoi_kien_thuc_khong_bi_bat_nham_thanh_lenh() {
        assert_eq!(parse("Tỉ giá USD hôm nay?"), None);
        assert_eq!(parse("1 inch bằng bao nhiêu cm?"), None);
        assert_eq!(parse("Mở tài khoản ngân hàng cần gì?"), None);
        assert_eq!(parse("REST API là gì, nói ngắn thôi"), None);
        assert_eq!(parse("YouTube là gì?"), None);
    }

    #[test]
    fn hieu_cac_cach_go_tat_va_khong_dau_cho_youtube() {
        let yt = Some(Intent::OpenUrl {
            label: "YouTube".into(),
            url: "https://www.youtube.com".into(),
            hints: browser_hints("youtube"),
        });
        for typed in [
            "mở ytb",
            "mo youtube",
            "Mở YouTube đi",
            "Ê Boggo ơi làm ơn mở giúp tôi trang YouTube được không?",
            "Bạn mở cho tôi YouTube nhé",
            "Tôi muốn mở YouTube",
        ] {
            assert_eq!(parse(typed), yt, "typed={typed}");
        }
    }

    #[test]
    fn lenh_gach_cheo() {
        assert_eq!(parse("/yt nhạc lofi"), Some(youtube_search("nhạc lofi")));
        assert_eq!(parse("/youtube"), parse("mở youtube"));
        assert_eq!(parse("/gg thời tiết"), Some(google_search("thời tiết")));
        assert_eq!(parse("/app Zalo"), Some(Intent::OpenApp { query: "zalo".into() }));
        assert_eq!(parse("/app"), None, "thiếu tên ứng dụng");
        assert_eq!(parse("/vol +"), Some(Intent::System(SysAction::VolumeUp)));
        assert_eq!(parse("/âmlượng giảm"), Some(Intent::System(SysAction::VolumeDown)));
        assert_eq!(parse("/vol tắt"), Some(Intent::System(SysAction::VolumeMute)));
        assert_eq!(parse("/vol"), Some(Intent::System(SysAction::VolumeShow)));
        assert_eq!(parse("/vol 35"), Some(Intent::System(SysAction::VolumeSet(35))));
        assert_eq!(parse("/vol 80%"), Some(Intent::System(SysAction::VolumeSet(80))));
        assert_eq!(parse("/vol 180"), None);
        assert_eq!(parse("/vscode"), Some(Intent::OpenApp { query: "visual studio code".into() }));
        assert_eq!(parse("/code"), parse("/vscode"));
        assert_eq!(parse("/nhac"), Some(Intent::System(SysAction::MediaPlayPause)));
        assert_eq!(parse("/nhạc tiếp"), Some(Intent::System(SysAction::MediaNext)));
        assert_eq!(parse("/cauca thôi"), Some(Intent::System(SysAction::StopFishing)));
        assert_eq!(parse("/caidat"), Some(Intent::System(SysAction::OpenSettings)));
        // Tên tiếng Anh, tiếng Việt đều hiểu, bất kể ngôn ngữ đang dùng.
        assert_eq!(parse("/music next"), Some(Intent::System(SysAction::MediaNext)));
        assert_eq!(parse("/vol mute"), Some(Intent::System(SysAction::VolumeMute)));
        assert_eq!(parse("/fish stop"), Some(Intent::System(SysAction::StopFishing)));
        assert_eq!(parse("/shot"), Some(Intent::System(SysAction::Screenshot)));
        // Tên không phải lệnh: trang quen hay ứng dụng (máy không có app đó thì báo không có).
        assert_eq!(parse("/telegram"), Some(Intent::OpenApp { query: "telegram".into() }));
        assert_eq!(parse("/Visual Studio"), Some(Intent::OpenApp { query: "visual studio".into() }));
        assert_eq!(parse("/claude"), parse("mở claude"));
        assert_eq!(
            parse("/web vnexpress.net"),
            Some(Intent::OpenUrl {
                label: "vnexpress.net".into(),
                url: "https://vnexpress.net".into(),
                hints: browser_hints("chrome"),
            })
        );
        assert_eq!(parse("/web facebook"), parse("mở facebook"));
        assert_eq!(parse("/web trang lạ gì đó"), Some(google_search("trang lạ gì đó")));
        for (typed, url) in [
            ("/web chatgpt", "https://chatgpt.com"),
            ("/web claude", "https://claude.ai"),
            ("/web telegram", "https://web.telegram.org"),
        ] {
            assert!(matches!(parse(typed), Some(Intent::OpenUrl { url: u, .. }) if u == url), "{typed}");
        }
    }

    fn index_of(names: &[&str]) -> Arc<AppIndex> {
        let entries = names
            .iter()
            .map(|name| AppEntry { name: (*name).to_owned(), folded: fold_vi(name), path: PathBuf::from(format!("{name}.lnk")) })
            .collect();
        let index = AppIndex::default();
        *index.cache.lock().unwrap() = Some((Instant::now(), Arc::new(entries)));
        Arc::new(index)
    }

    fn picked(pick: Pick<LaunchTarget>) -> Pick<String> {
        match pick {
            Pick::One(target) => Pick::One(target.label),
            Pick::Several { choices, close } => Pick::Several { choices: choices.into_iter().map(|t| t.label).collect(), close },
            Pick::None => Pick::None,
        }
    }

    #[test]
    fn chi_tu_mo_app_khi_chac_chan() {
        let names = ["Visual Studio 2022", "Visual Studio Code", "Telegram", "Intel Graphics Command Center", "Zalo"];
        // Chưa mở app nào qua pet: hai app sát điểm thì hỏi lại.
        let fresh = index_of(&names);
        assert_eq!(
            picked(fresh.find("visual studio")),
            Pick::Several { choices: vec!["Visual Studio 2022".into(), "Visual Studio Code".into()], close: true }
        );
        assert!(matches!(resolve("/app visual studio", &fresh), Resolved::Choose { close: true, .. }));
        // Gõ tắt: chỉ gợi ý, không tự mở.
        assert_eq!(picked(fresh.find("vsco")), Pick::Several { choices: vec!["Visual Studio Code".into()], close: false });
        assert_eq!(picked(fresh.find("teleg rm")), Pick::None);
        assert_eq!(picked(fresh.find("khong co app nay")), Pick::None);

        let index = index_of(&names);
        assert_eq!(picked(index.find("zalo")), Pick::One("Zalo".into()));
        assert_eq!(picked(index.find("vscode")), Pick::One("Visual Studio Code".into()), "tên gọi khác");
        assert_eq!(picked(index.find("tel")), Pick::One("Telegram".into()), "Intel chỉ khớp giữa chữ");
    }

    #[test]
    fn app_hay_mo_duoc_uu_tien() {
        let index = index_of(&["Visual Studio 2022", "Visual Studio Code"]);
        assert_eq!(picked(index.find("visual studio code")), Pick::One("Visual Studio Code".into()));
        // Đã mở VS Code một lần: "visual studio" giờ mở luôn VS Code, và nó lên đầu bảng `/app`.
        assert_eq!(picked(index.find("visual studio")), Pick::One("Visual Studio Code".into()));
        assert_eq!(task_targets(&index).apps.first().map(String::as_str), Some("Visual Studio Code"));
    }

    #[test]
    fn tim_app_khong_khop_giua_chu() {
        assert_eq!(score_app("intel graphics command center", "tel"), 0);
        assert_eq!(score_app("telegram", "tel"), 60);
        assert!(score_app("obs studio", "stud") > 0);
        assert!(score_app("libreoffice", "office") > 0);
        assert_eq!(score_app("visual studio 2022", "visual studio code"), 0);
    }

    #[test]
    fn hieu_cau_tieng_anh() {
        assert_eq!(parse("open youtube"), parse("mở youtube"));
        assert_eq!(parse("search youtube for lofi music"), Some(youtube_search("lofi music")));
        assert_eq!(parse("open vscode"), Some(Intent::OpenApp { query: "vscode".into() }));
        assert_eq!(parse("volume up"), Some(Intent::System(SysAction::VolumeUp)));
        assert_eq!(parse("take a screenshot"), Some(Intent::System(SysAction::Screenshot)));
        assert_eq!(parse("what time is it"), Some(Intent::System(SysAction::TellTime)));
        assert_eq!(parse("What is REST?"), None);
    }

    #[test]
    fn moi_lenh_trong_tasks_json_deu_hieu() {
        for command in &SLASH.commands {
            let arg = match command.id.as_str() {
                "web" => " youtube",
                "app" => " máy tính",
                "vol" => " +",
                _ => "",
            };
            for name in std::iter::once(&command.id).chain(command.names.values()).chain(&command.aliases) {
                assert!(parse(&format!("/{name}{arg}")).is_some(), "/{name}{arg}");
            }
        }
    }

    #[test]
    fn ghi_chu_nhanh_va_mo_so_ghi_chu() {
        let note = |text: &str, group: Option<&str>| Some(Intent::Note { text: text.into(), group: group.map(Into::into) });
        let open = Some(Intent::System(SysAction::OpenNotes));
        assert_eq!(parse("/ghichu mua sữa"), note("mua sữa", None));
        assert_eq!(parse("/note #Việc gửi báo cáo  thứ 6"), note("gửi báo cáo  thứ 6", Some("Việc")));
        assert_eq!(parse("/gc #nhà"), note("#nhà", None), "chỉ có tên nhóm thì giữ nguyên làm nội dung");
        assert_eq!(parse("/ghichu"), open);
        assert_eq!(parse("ghi lại: gọi mẹ lúc 8h"), note("gọi mẹ lúc 8h", None));
        assert_eq!(parse("Ghi chú: #học ôn bài"), note("ôn bài", Some("học")));
        assert_eq!(parse("take a note: buy milk"), note("buy milk", None));
        assert_eq!(parse("mở ghi chú"), open);
        assert_eq!(parse("open notes"), open);
        assert_eq!(parse("ghi chú:"), None, "không có nội dung thì không ghi");
    }

    /// Chạy tay trên Windows: `cargo test -p tinyworld-backend liet_ke_ung_dung -- --ignored --nocapture`.
    #[test]
    #[ignore = "đọc ứng dụng thật trên máy"]
    fn liet_ke_ung_dung_tren_may() {
        let store = scan_apps_folder();
        let all = scan_shortcuts();
        println!("AppsFolder: {}, tổng: {}", store.len(), all.len());
        for entry in store.iter().take(15) {
            println!("  {} -> {}", entry.name, entry.path.display());
        }
        assert!(!store.is_empty());
        assert!(all.len() >= store.len());
    }

    #[test]
    fn mo_o_dia() {
        let index = Arc::new(AppIndex::default());
        for d_cmd in ["mở ổ D", "mở ổ đĩa D cho tôi", "mở d:"] {
            assert_eq!(resolve(d_cmd, &index), Resolved::Launch(drive_target('D')), "d_cmd={d_cmd}");
        }
        for e_cmd in ["mở ổ E", "mở e:", "open drive e"] {
            assert_eq!(resolve(e_cmd, &index), Resolved::Launch(drive_target('E')), "e_cmd={e_cmd}");
        }
        assert_eq!(resolve("hôm nay trời đẹp ghê", &index), Resolved::NotCommand);
    }
}
