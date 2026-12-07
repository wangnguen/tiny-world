//! Bộ xử lý lệnh điều khiển máy kiểu Siri (không cần AI) và tìm toạ độ icon thật trên Desktop / Taskbar.
//!
//! Mọi lệnh phân tích bằng code thuần (`parse`), chạy ngay trong vài mili-giây cả khi mất mạng:
//! - Mở trang web hoặc tìm kiếm nhanh trên YouTube, Google, Google Maps, Facebook, GitHub...
//! - Mở ứng dụng cài trên máy (quét shortcut `.lnk` trong Start Menu & Desktop + công cụ có sẵn của Windows).
//! - Điều khiển hệ thống: tăng/giảm/tắt âm lượng, phát/dừng/chuyển bài nhạc, chụp màn hình, khoá máy, thu nhỏ hết
//!   cửa sổ, hỏi giờ/thời tiết, gọi pet đi câu cá hoặc đi ngủ.
//! - Tìm vị trí icon tương ứng trên màn hình (qua Windows UI Automation) để pet chạy hoặc bật nhảy tới gõ mở khi người
//!   dùng chọn chế độ `OpenMode::Walk`.

use crate::chat::shell_open;
use crate::geometry::{Geometry, Rect};
use crate::i18n::Lang;
use crate::window_list::WindowInfo;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Danh sách shortcut ứng dụng quét trên máy được giữ lại chừng này trước khi quét lại.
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
}

/// Lệnh điều khiển hệ thống Windows hoặc điều khiển pet trên overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SysAction {
    VolumeUp,
    VolumeDown,
    VolumeMute,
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
    /// Lệnh hệ thống hoặc lệnh cho pet.
    System(SysAction),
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
}

/// Một shortcut ứng dụng tìm được trong Start Menu hoặc Desktop.
#[derive(Debug, Clone)]
struct AppEntry {
    name: String,
    folded: String,
    path: PathBuf,
}

#[derive(Default)]
pub struct AppIndex {
    cache: Mutex<Option<(Instant, Vec<AppEntry>)>>,
}

impl AppIndex {
    pub fn find(&self, query: &str) -> Option<LaunchTarget> {
        self.find_matching(query, false)
    }

    pub fn find_matching(&self, query: &str, fuzzy_voice: bool) -> Option<LaunchTarget> {
        let folded = fold_vi(query);
        if folded.is_empty() {
            return None;
        }
        if let Some(builtin) = find_builtin_tool(&folded) {
            return Some(builtin);
        }
        let expanded = expand_app_alias(&folded);
        if expanded != folded {
            if let Some(builtin) = find_builtin_tool(expanded) {
                return Some(builtin);
            }
        }
        let entries = self.entries();
        let best = entries
            .iter()
            .filter_map(|entry| {
                let score = score_app(&entry.folded, &folded).max(score_app(&entry.folded, expanded));
                (score > 0).then_some((score, entry))
            })
            .max_by_key(|(score, entry)| (*score, -(entry.folded.len() as isize)));
        if let Some((_, entry)) = best {
            return Some(LaunchTarget {
                label: entry.name.clone(),
                target: entry.path.to_string_lossy().into_owned(),
                hints: vec![entry.name.clone(), expanded.to_owned(), query.to_owned()],
            });
        }

        if fuzzy_voice {
            let q_phon = phonetic_key(expanded);
            if q_phon.len() >= 4 {
                // Khớp phát âm công cụ có sẵn của Windows trước.
                for tool_alias in ["may tinh", "notepad", "file explorer", "task manager", "control panel", "cai dat windows", "snipping tool"] {
                    if phonetic_similarity(&q_phon, &phonetic_key(tool_alias)) >= 78 {
                        if let Some(builtin) = find_builtin_tool(tool_alias) {
                            return Some(builtin);
                        }
                    }
                }
                // Khớp phát âm Việt-Anh với toàn bộ ứng dụng cài trên máy (ví dụ "rai hút có lai in" -> "Riot Client", "cáp cắt" -> "CapCut").
                let fuzzy_best = entries
                    .iter()
                    .filter_map(|entry| {
                        // Bỏ bớt hậu tố phiên bản kiểu "(64-bit)" hoặc "2024.2" khi so khớp phát âm.
                        let clean_entry = strip_version_noise(&entry.folded);
                        let e_phon = phonetic_key(&clean_entry);
                        let sim = phonetic_similarity(&q_phon, &e_phon)
                            .max(phonetic_similarity(&phonetic_key(&folded), &e_phon));
                        (sim >= 74).then_some((sim, entry))
                    })
                    .max_by_key(|(sim, entry)| (*sim, -(entry.folded.len() as isize)));
                if let Some((_, entry)) = fuzzy_best {
                    return Some(LaunchTarget {
                        label: entry.name.clone(),
                        target: entry.path.to_string_lossy().into_owned(),
                        hints: vec![entry.name.clone(), query.to_owned()],
                    });
                }
            }
        }
        None
    }

    /// Tạo danh sách từ vựng gọn gồm các trang web phổ biến và tên ứng dụng thật sự đang cài trên máy để mớm vào
    /// ngữ cảnh `<|startofprev|>` của Whisper Small, giúp model viết đúng chính tả tên tiếng Anh như `Riot Client`, `CapCut`...
    pub fn voice_glossary(&self) -> String {
        let mut items: Vec<String> = vec![
            "YouTube".into(),
            "Facebook".into(),
            "Google".into(),
            "ChatGPT".into(),
            "Zalo".into(),
            "Discord".into(),
            "TikTok".into(),
            "GitHub".into(),
        ];
        for entry in self.entries() {
            let name = entry.name.trim();
            let word_count = name.split_whitespace().count();
            if !(1..=3).contains(&word_count) || name.len() > 26 {
                continue;
            }
            if name.contains('(')
                || entry.folded.contains("documentation")
                || entry.folded.contains("manual")
                || entry.folded.contains("release notes")
                || entry.folded.contains("faq")
                || entry.folded.contains("install")
                || entry.folded.contains("update")
                || entry.folded.contains("command prompt")
                || entry.folded.contains("website")
            {
                continue;
            }
            if !items.iter().any(|x| x.eq_ignore_ascii_case(name)) {
                items.push(name.to_owned());
            }
            if items.len() >= 42 {
                break;
            }
        }
        items.join(", ")
    }

    fn entries(&self) -> Vec<AppEntry> {
        let mut guard = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, list)) = &*guard {
            if at.elapsed() < APP_CACHE_TTL {
                return list.clone();
            }
        }
        let list = scan_shortcuts();
        *guard = Some((Instant::now(), list.clone()));
        list
    }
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

/// Phân tích câu người dùng nói/nhập thành `Intent`. Trả `None` nếu là câu trò chuyện / câu hỏi thông thường.
pub fn parse(raw: &str) -> Option<Intent> {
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

fn parse_system_fuzzy_voice(folded: &str) -> Option<SysAction> {
    let key = phonetic_key(folded);
    if key.len() < 5 {
        return None;
    }
    const VOICE_TEMPLATES: &[(&str, SysAction)] = &[
        ("tat tieng may tinh", SysAction::VolumeMute),
        ("tat tieng", SysAction::VolumeMute),
        ("tat am thanh", SysAction::VolumeMute),
        ("tang am luong", SysAction::VolumeUp),
        ("tang am luong may tinh", SysAction::VolumeUp),
        ("giam am luong", SysAction::VolumeDown),
        ("giam am luong may tinh", SysAction::VolumeDown),
        ("chup man hinh", SysAction::Screenshot),
        ("chup anh man hinh", SysAction::Screenshot),
        ("khoa man hinh", SysAction::LockScreen),
        ("thu nho het cua so", SysAction::ShowDesktop),
    ];
    VOICE_TEMPLATES
        .iter()
        .filter_map(|(pat, action)| {
            let sim = phonetic_similarity(&key, &phonetic_key(pat));
            (sim >= 78).then_some((sim, *action))
        })
        .max_by_key(|(sim, _)| *sim)
        .map(|(_, action)| action)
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

fn known_website(folded: &str) -> Option<(&'static str, &'static str, &'static str)> {
    match folded {
        "youtube" | "ytb" | "yt" | "you tube" => Some(("YouTube", "https://www.youtube.com", "youtube")),
        "google" | "gg" => Some(("Google", "https://www.google.com", "chrome")),
        "facebook" | "fb" | "face" => Some(("Facebook", "https://www.facebook.com", "facebook")),
        "messenger" | "mess" => Some(("Messenger", "https://www.messenger.com", "messenger")),
        "github" | "git hub" => Some(("GitHub", "https://github.com", "github")),
        "gmail" | "mail" | "hom thu" | "email" => Some(("Gmail", "https://mail.google.com", "gmail")),
        "google maps" | "maps" | "ban do" => Some(("Google Maps", "https://www.google.com/maps", "maps")),
        "chatgpt" | "chat gpt" => Some(("ChatGPT", "https://chatgpt.com", "chatgpt")),
        "gemini" | "google gemini" => Some(("Gemini", "https://gemini.google.com", "chrome")),
        "tiktok" | "tik tok" => Some(("TikTok", "https://www.tiktok.com", "tiktok")),
        "netflix" => Some(("Netflix", "https://www.netflix.com", "netflix")),
        "reddit" => Some(("Reddit", "https://www.reddit.com", "chrome")),
        "google dich" | "dich" | "google translate" | "translate" => {
            Some(("Google Translate", "https://translate.google.com", "chrome"))
        }
        "zalo web" => Some(("Zalo Web", "https://chat.zalo.me", "zalo")),
        "youtube music" | "yt music" => Some(("YouTube Music", "https://music.youtube.com", "youtube")),
        _ => None,
    }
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

fn find_builtin_tool(folded: &str) -> Option<LaunchTarget> {
    if let Some(drive_or_dir) = find_drive_or_folder(folded) {
        return Some(drive_or_dir);
    }
    let (label, target, hints): (&str, &str, &[&str]) = match folded {
        "may tinh" | "may tinh bo tui" | "calculator" | "calc" => ("Calculator", "calc.exe", &["calculator", "may tinh"]),
        "notepad" | "ghi chu" | "so tay" => ("Notepad", "notepad.exe", &["notepad"]),
        "paint" | "ve" | "ms paint" => ("Paint", "mspaint.exe", &["paint"]),
        "this pc" | "my computer" => ("This PC", "shell:MyComputerFolder", &["this pc", "file explorer", "explorer"]),
        "explorer" | "file explorer" | "thu muc" => {
            ("File Explorer", "explorer.exe", &["file explorer", "explorer", "this pc"])
        }
        "task manager" | "quan ly tac vu" => ("Task Manager", "taskmgr.exe", &["task manager"]),
        "cmd" | "command prompt" => ("Command Prompt", "cmd.exe", &["command prompt", "cmd", "terminal"]),
        "powershell" | "terminal" | "windows terminal" => {
            ("Terminal", "powershell.exe", &["terminal", "windows terminal", "powershell"])
        }
        "control panel" | "bang dieu khien" => ("Control Panel", "control.exe", &["control panel"]),
        "cai dat windows" | "cai dat may" | "windows settings" | "system settings" => {
            ("Windows Settings", "ms-settings:", &["settings", "cai dat"])
        }
        "snipping tool" | "cong cu cat" => ("Snipping Tool", "ms-screenclip:", &["snipping tool"]),
        _ => return None,
    };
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

fn strip_version_noise(folded: &str) -> String {
    folded
        .split_whitespace()
        .filter(|w| {
            !w.starts_with('(')
                && !w.ends_with(')')
                && !matches!(*w, "64bit" | "64-bit" | "32-bit" | "x64" | "ce" | "community" | "edition")
                && !w.chars().all(|c| c.is_ascii_digit() || c == '.')
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Chuyển cả tên tiếng Anh (`"Riot Client"`, `"Discord"`, `"CapCut"`) lẫn cách đọc phiên âm tiếng Việt
/// (`"rai hút có lai in"`, `"đít cót"`, `"cáp cắt"`) về cùng một khung âm thanh để so khớp gần đúng.
pub fn phonetic_key(folded: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    let raw_words: Vec<&str> = folded.split_whitespace().collect();
    let mut i = 0usize;
    while i < raw_words.len() {
        let w = raw_words[i];
        // Gộp âm đệm tiếng Việt cho phụ âm kép tiếng Anh: "có lai" / "cờ lai" / "các lay" -> "klai", "sờ tim" -> "stim", "bờ lốc" -> "blok".
        if i + 1 < raw_words.len() {
            let next = raw_words[i + 1];
            let bridge_c = match w {
                "co" | "ca" | "cac" | "ko" | "ka" if next.starts_with('l') || next.starts_with('r') => Some("k"),
                "so" | "sa" if next.starts_with('t') || next.starts_with('p') || next.starts_with('k') => Some("s"),
                "bo" | "ba" if next.starts_with('l') || next.starts_with('r') => Some("b"),
                "po" | "pa" if next.starts_with('l') || next.starts_with('r') => Some("p"),
                _ => None,
            };
            if let Some(prefix) = bridge_c {
                words.push(phonetic_word(&format!("{prefix}{next}")));
                i += 2;
                continue;
            }
        }
        words.push(phonetic_word(w));
        i += 1;
    }
    words.concat()
}

fn phonetic_word(word: &str) -> String {
    let preset = match word {
        "riot" => return "raiot".into(),
        "client" => return "klaian".into(),
        "chrome" => return "krom".into(),
        "discord" => return "ditkot".into(),
        "facebook" => return "feibut".into(),
        "youtube" => return "yutut".into(),
        "google" => return "gugo".into(),
        "capcut" => return "katkat".into(),
        "roblox" => return "roblot".into(),
        "steam" => return "stim".into(),
        "league" => return "lit".into(),
        "legends" => return "legen".into(),
        "brave" => return "brei".into(),
        "postman" => return "potman".into(),
        "word" => return "wot".into(),
        "excel" => return "eksel".into(),
        "powerpoint" => return "pauapoin".into(),
        "photoshop" => return "fotosot".into(),
        _ => word,
    };
    let mut s = preset.replace("ph", "f");
    for (from, to) in [
        ("kh", "k"),
        ("gh", "g"),
        ("th", "t"),
        ("nh", "n"),
        ("ng", "n"),
        ("ch", "c"),
        ("tr", "c"),
        ("qu", "kw"),
        ("ck", "k"),
        ("sh", "s"),
        ("ay", "ai"),
        ("ao", "au"),
        ("ou", "au"),
        ("ei", "e"),
        ("ey", "e"),
        ("ie", "i"),
        ("ia", "i"),
        ("uo", "u"),
        ("ua", "u"),
        ("oo", "u"),
    ] {
        s = s.replace(from, to);
    }
    let mut chars: Vec<char> = s
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| match c {
            'c' | 'q' => 'k',
            'y' => 'i',
            'w' => 'v',
            other => other,
        })
        .collect();
    // Bỏ âm 'h' lướt ở đầu âm tiết phụ (ví dụ "rai hut" ~ "rai ot").
    if chars.starts_with(&['h']) && chars.len() >= 3 {
        chars.remove(0);
    }
    // Chuẩn hoá phụ âm cuối tiếng Việt/Anh (p/t/k nghe rất giống nhau qua micro; m/n tương tự).
    if let Some(last) = chars.last_mut() {
        match *last {
            'p' | 'k' | 'd' | 'x' => *last = 't',
            'm' => *last = 'n',
            _ => {}
        }
    }
    chars.into_iter().collect()
}

fn phonetic_similarity(a: &str, b: &str) -> u32 {
    if a.is_empty() || b.is_empty() {
        return 0;
    }
    if a == b {
        return 100;
    }
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    let max_len = ac.len().max(bc.len());
    let min_len = ac.len().min(bc.len());
    if min_len * 100 / max_len < 55 {
        return 0;
    }
    let mut prev: Vec<usize> = (0..=bc.len()).collect();
    let mut curr = vec![0usize; bc.len() + 1];
    for (i, &ca) in ac.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &cb) in bc.iter().enumerate() {
            let cost = usize::from(ca != cb);
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    let dist = prev[bc.len()];
    100u32.saturating_sub(((dist * 100) / max_len) as u32)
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
    if query.len() >= 3 && entry_folded.contains(query) {
        return 40;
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
    out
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
        if folded.is_empty()
            || folded.contains("uninstall")
            || folded.contains("go cai dat")
            || folded.contains("readme")
            || folded.contains("help")
        {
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

fn web_app_fallback(query: &str) -> Option<LaunchTarget> {
    let (label, url, hint) = match query {
        "zalo" => ("Zalo Web", "https://chat.zalo.me", "zalo"),
        "discord" => ("Discord", "https://discord.com/app", "discord"),
        "spotify" => ("Spotify", "https://open.spotify.com", "spotify"),
        "telegram" | "tele" => ("Telegram Web", "https://web.telegram.org", "telegram"),
        _ => return None,
    };
    Some(LaunchTarget {
        label: label.to_owned(),
        target: url.to_owned(),
        hints: browser_hints(hint),
    })
}

/// Phân giải câu nói/nhập thành hành động cụ thể (`Resolved`).
pub fn resolve(raw: &str, index: &AppIndex) -> Resolved {
    resolve_input(raw, index, false)
}

/// Phân giải câu lệnh với cờ `from_voice`: khi đến từ micro, nếu Whisper nghe lệch âm đầu `"mở"` thành `"mà"`, `"mời"`...
/// trước tên một ứng dụng có thật trên máy (ví dụ `"Mà VS Code cho tôi"`, `"Mà Zalo"`), vẫn mở đúng ứng dụng đó; còn nếu
/// không khớp ứng dụng nào có sẵn thì giữ `NotCommand` để câu trò chuyện tự nhiên vẫn chuyển sang Gemini.
pub fn resolve_input(raw: &str, index: &AppIndex, from_voice: bool) -> Resolved {
    match parse(raw) {
        Some(Intent::OpenUrl { label, url, hints }) => return Resolved::Launch(LaunchTarget { label, target: url, hints }),
        Some(Intent::OpenApp { query }) => {
            return match index.find_matching(&query, from_voice).or_else(|| web_app_fallback(&query)) {
                Some(target) => Resolved::Launch(target),
                None => Resolved::AppNotFound(query),
            };
        }
        Some(Intent::System(sys)) => return Resolved::System(sys),
        None => {}
    }

    if from_voice {
        let all_tokens = tokenize_spans(raw);
        let full_folded = join_tokens(&all_tokens);
        if !all_tokens.is_empty() && !looks_like_question(&full_folded) {
            let tokens = strip_outer_polite(&all_tokens);
            let stripped_folded = join_tokens(tokens);
            if let Some(sys) = parse_system_fuzzy_voice(&stripped_folded) {
                return Resolved::System(sys);
            }
            if let Some((rest, _)) = strip_open_verb(tokens) {
                let clean = strip_trailing_particles(rest);
                if !clean.is_empty() && clean.len() <= 5 {
                    let query = join_tokens(clean);
                    if let Some(target) = index.find_matching(&query, true).or_else(|| web_app_fallback(&query)) {
                        return Resolved::Launch(target);
                    }
                }
            }
        }
    }

    Resolved::NotCommand
}

/// Mở ngay một `LaunchTarget` bằng Windows Shell.
pub fn execute_launch(target: &LaunchTarget) -> bool {
    shell_open(&target.target)
}

/// Thực hiện các lệnh hệ thống của Windows (âm lượng, nhạc, chụp màn hình, khoá máy, thu nhỏ cửa sổ).
/// Các lệnh thuộc về Pet (`TellTime`, `StartFishing`, `Sleep`...) do overlay tự xử lý.
#[cfg(windows)]
pub fn execute_system_os(action: SysAction) -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_MEDIA_NEXT_TRACK,
        VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, SendMessageW, WM_COMMAND};

    let tap_key = |vk: u16| -> bool {
        let down = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: 0, time: 0, dwExtraInfo: 0 },
            },
        };
        let up = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: KEYEVENTF_KEYUP, time: 0, dwExtraInfo: 0 },
            },
        };
        unsafe { SendInput(2, [down, up].as_ptr(), size_of::<INPUT>() as i32) == 2 }
    };

    match action {
        SysAction::VolumeUp => {
            // Bấm 2 nấc (mỗi nấc 2% trên Windows -> ~4-6%) cho dễ cảm nhận.
            let _ = tap_key(VK_VOLUME_UP);
            tap_key(VK_VOLUME_UP)
        }
        SysAction::VolumeDown => {
            let _ = tap_key(VK_VOLUME_DOWN);
            tap_key(VK_VOLUME_DOWN)
        }
        SysAction::VolumeMute => tap_key(VK_VOLUME_MUTE),
        SysAction::MediaPlayPause => tap_key(VK_MEDIA_PLAY_PAUSE),
        SysAction::MediaNext => tap_key(VK_MEDIA_NEXT_TRACK),
        SysAction::MediaPrev => tap_key(VK_MEDIA_PREV_TRACK),
        SysAction::Screenshot => shell_open("ms-screenclip:"),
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

/// Câu trả lời của pet cho lệnh hệ thống `action` theo ngôn ngữ `lang`.
pub fn system_reply(action: SysAction, lang: Lang) -> String {
    let key = match action {
        SysAction::VolumeUp => "assistant.replies.volumeUp",
        SysAction::VolumeDown => "assistant.replies.volumeDown",
        SysAction::VolumeMute => "assistant.replies.volumeMute",
        SysAction::MediaPlayPause => "assistant.replies.mediaPlayPause",
        SysAction::MediaNext => "assistant.replies.mediaNext",
        SysAction::MediaPrev => "assistant.replies.mediaPrev",
        SysAction::Screenshot => "assistant.replies.screenshot",
        SysAction::LockScreen => "assistant.replies.lockScreen",
        SysAction::ShowDesktop => "assistant.replies.showDesktop",
        SysAction::TellTime => "assistant.replies.tellTime",
        SysAction::StartFishing => "assistant.replies.startFishing",
        SysAction::StopFishing => "assistant.replies.stopFishing",
        SysAction::Sleep => "assistant.replies.sleep",
        SysAction::WakeUp => "assistant.replies.wakeUp",
        SysAction::OpenSettings => "assistant.replies.openSettings",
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
        if let Some(listview) = find_desktop_listview() {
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

        let index = AppIndex::default();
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
    fn hieu_cac_bien_the_giong_noi_va_phien_am_whisper_cho_ytb_youtube() {
        let yt = Some(Intent::OpenUrl {
            label: "YouTube".into(),
            url: "https://www.youtube.com".into(),
            hints: browser_hints("youtube"),
        });
        for spoken in [
            "Mở y tế bê.",
            "mở i tê bê",
            "mở y ti bi cho tôi",
            "mở ITB",
            "Mở Y T B đi",
            "mở du túp",
            "mở diu túp lên cho tôi nhé",
            "Ê Boggo ơi làm ơn mở giúp tôi trang YouTube được không?",
            "Bạn mở cho tôi YouTube nhé",
            "Tôi muốn mở YouTube",
            "Mà YouTube cho tôi",
            "Mua YouTube cho tôi",
            "Cho YouTube lên đi",
            "Mời YouTube.",
            "Ở YouTube.",
            "YouTube.",
        ] {
            assert_eq!(parse(spoken), yt, "spoken={spoken}");
        }

        assert_eq!(
            parse("mở i tê bê tìm Nhạc Lofi Chill cho tôi nhé"),
            Some(Intent::OpenUrl {
                label: "YouTube: Nhạc Lofi Chill".into(),
                url: "https://www.youtube.com/results?search_query=Nh%E1%BA%A1c+Lofi+Chill".into(),
                hints: browser_hints("youtube"),
            })
        );
        assert_eq!(
            parse("Mà YouTube tìm Sơn Tùng cho tôi"),
            Some(Intent::OpenUrl {
                label: "YouTube: Sơn Tùng".into(),
                url: "https://www.youtube.com/results?search_query=S%C6%A1n+T%C3%B9ng".into(),
                hints: browser_hints("youtube"),
            })
        );
        let index = AppIndex::default();
        assert_eq!(
            resolve_input("Mà máy tính cho tôi", &index, true),
            Resolved::Launch(LaunchTarget {
                label: "Calculator".into(),
                target: "calc.exe".into(),
                hints: vec!["calculator".into(), "may tinh".into()],
            })
        );
        // Những câu thực tế bị Whisper nhỏ nghe lệch trong tinyworld.log của người dùng:
        assert_eq!(
            parse("Nó phê bút đi"),
            Some(Intent::OpenUrl {
                label: "Facebook".into(),
                url: "https://www.facebook.com".into(),
                hints: browser_hints("facebook"),
            })
        );
        assert_eq!(
            parse("Má phay bố"),
            Some(Intent::OpenUrl {
                label: "Facebook".into(),
                url: "https://www.facebook.com".into(),
                hints: browser_hints("facebook"),
            })
        );
        assert_eq!(
            resolve_input("Tập biển này tính cho tôi", &index, true),
            Resolved::System(SysAction::VolumeMute)
        );
        assert!(
            phonetic_similarity(
                &phonetic_key("rai hut co lai in"),
                &phonetic_key("riot client")
            ) >= 75,
            "sim={}",
            phonetic_similarity(&phonetic_key("rai hut co lai in"), &phonetic_key("riot client"))
        );
        assert!(
            phonetic_similarity(
                &phonetic_key("rai ot lai gan"),
                &phonetic_key("riot client")
            ) >= 75,
            "sim={}",
            phonetic_similarity(&phonetic_key("rai ot lai gan"), &phonetic_key("riot client"))
        );
        assert_eq!(
            parse("mở rai ớt lại gần cho tôi."),
            Some(Intent::OpenApp { query: "riot client".into() })
        );
        // Các câu mở ổ đĩa C:, D:, E: thực tế trong tinyworld.log và PhoWhisper:
        for d_cmd in [
            "mở ổ D",
            "mở ổ đĩa D cho tôi",
            "mở d:",
            "mở ổ đê.",
            "mà ủ đê cho tôi.",
            "mà ổ điến đi cho tôi.",
            "mở ổ đi",
        ] {
            assert_eq!(
                resolve_input(d_cmd, &index, true),
                Resolved::Launch(drive_target('D')),
                "d_cmd={d_cmd}"
            );
        }
        for e_cmd in ["mở ổ E", "mở e:", "mở ồhe.", "open drive e"] {
            assert_eq!(
                resolve_input(e_cmd, &index, true),
                Resolved::Launch(drive_target('E')),
                "e_cmd={e_cmd}"
            );
        }
        assert_eq!(resolve_input("Mà hôm nay trời đẹp ghê", &index, true), Resolved::NotCommand);
    }
}
