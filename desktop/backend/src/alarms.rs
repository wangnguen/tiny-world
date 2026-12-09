//! Hẹn giờ (`/hen` trong tab Giao việc, nút ⏰ cạnh pet): tới giờ thì pet nhắc một câu. Lưu ở `alarms.json` trong thư
//! mục dữ liệu nên tắt app rồi mở lại vẫn còn; hẹn đã qua lúc app tắt thì nhắc ngay khi mở lại.
//!
//! Giờ gõ theo kiểu 24h (`17:30`, `7:05`) hoặc khoảng thời gian (`15p`, `1h30`, `2 tiếng`, `90 phút`). Giờ đã qua trong
//! hôm nay là giờ đó ngày mai. Overlay đổi `When` ra mốc thời gian theo giờ máy (`native/src/app.rs`).

use crate::error::{AppError, AppResult};
use crate::storage::write_atomic;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Giữ tối đa chừng này hẹn; lời nhắc dài tối đa chừng này ký tự.
pub const MAX_ALARMS: usize = 50;
const MAX_TEXT: usize = 200;
/// Hẹn xa nhất chừng này giây (một tuần).
pub const MAX_SECONDS: u64 = 7 * 24 * 3600;

/// Lúc nhắc người dùng gõ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// Sau chừng này giây.
    In(u64),
    /// Lúc giờ:phút (24h), hôm nay hay ngày mai nếu đã qua.
    At { hour: u8, minute: u8 },
}

/// Việc `/hen` muốn làm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlarmCommand {
    /// Hẹn mới; `text` rỗng là chỉ nhắc "tới giờ rồi".
    Add { when: When, text: String },
    /// Liệt kê các hẹn đang chờ (`/hen` không kèm chữ).
    List,
    /// Huỷ một hẹn theo mã, hay huỷ hết (`None`).
    Cancel(Option<String>),
    /// Gõ sai giờ: pet chỉ cách gõ.
    Help,
}

/// Một hẹn đang chờ, khớp `Alarm` trong packages/core.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Alarm {
    pub id: String,
    /// Lúc nhắc (ms Unix).
    pub at: i64,
    #[serde(default)]
    pub text: String,
    pub created: i64,
}

/// Chữ sau `/hen`: giờ trước, lời nhắc sau. "huỷ …" là huỷ hẹn.
pub fn parse_command(arg: &str) -> AlarmCommand {
    let arg = arg.trim();
    if arg.is_empty() {
        return AlarmCommand::List;
    }
    let (head, rest) = arg.split_once(char::is_whitespace).map_or((arg, ""), |(h, r)| (h, r.trim()));
    if matches!(crate::assistant::fold_vi(head).as_str(), "huy" | "xoa" | "bo" | "cancel" | "delete") {
        let target = rest.trim_start_matches('#').trim();
        let all = matches!(crate::assistant::fold_vi(target).as_str(), "" | "het" | "tat ca" | "all");
        return AlarmCommand::Cancel((!all).then(|| target.to_owned()));
    }
    match parse_when(arg) {
        Some((when, text)) => AlarmCommand::Add { when, text: clip(text.trim(), MAX_TEXT) },
        None => AlarmCommand::Help,
    }
}

/// Tách giờ hẹn ở đầu `arg`, trả về phần chữ còn lại. Nhận `17:30` (24h), `15p`, `1h30`, `1h30p`, `2g`, `45s`, `15`
/// (phút), hay số rồi đơn vị cách nhau (`15 phút`, `2 tiếng`).
pub fn parse_when(arg: &str) -> Option<(When, &str)> {
    let arg = arg.trim();
    let (first, rest) = arg.split_once(char::is_whitespace).map_or((arg, ""), |(f, r)| (f, r.trim_start()));
    if let Some((h, m)) = first.split_once(':') {
        let hour = h.parse::<u8>().ok().filter(|&h| h < 24)?;
        let minute = (m.len() == 2).then(|| m.parse::<u8>().ok()).flatten().filter(|&m| m < 60)?;
        return Some((When::At { hour, minute }, rest));
    }
    // Số trần rồi đơn vị ở chữ kế tiếp: "15 phút uống nước".
    if first.chars().all(|c| c.is_ascii_digit()) {
        let number: u64 = first.parse().ok()?;
        let (unit, after) = rest.split_once(char::is_whitespace).map_or((rest, ""), |(u, a)| (u, a.trim_start()));
        if let Some(scale) = unit_seconds(&crate::assistant::fold_vi(unit).replace(' ', "")) {
            return in_seconds(number * scale, after);
        }
        return in_seconds(number * 60, rest);
    }
    in_seconds(duration_seconds(first)?, rest)
}

fn in_seconds(seconds: u64, rest: &str) -> Option<(When, &str)> {
    (1..=MAX_SECONDS).contains(&seconds).then_some((When::In(seconds), rest))
}

/// Khoảng thời gian viết liền: `1h30`, `1h30p`, `2g15`, `15p`, `90m`, `45s`. Số cuối không có đơn vị là phút khi đứng
/// sau giờ (`1h30`).
fn duration_seconds(token: &str) -> Option<u64> {
    let folded = crate::assistant::fold_vi(token);
    let mut total = 0u64;
    let mut number = String::new();
    let mut unit = String::new();
    let mut last_scale = None;
    let mut flush = |number: &mut String, unit: &mut String, last_scale: &mut Option<u64>| -> Option<()> {
        if number.is_empty() {
            return unit.is_empty().then_some(());
        }
        let n: u64 = number.parse().ok()?;
        let scale = if unit.is_empty() {
            // "1h30": số sau giờ là phút; "2p30" thì là giây.
            match *last_scale {
                Some(3600) => 60,
                Some(60) => 1,
                _ => return None,
            }
        } else {
            unit_seconds(unit)?
        };
        total += n.checked_mul(scale)?;
        *last_scale = Some(scale);
        number.clear();
        unit.clear();
        Some(())
    };
    for c in folded.chars() {
        if c.is_ascii_digit() {
            if !unit.is_empty() {
                flush(&mut number, &mut unit, &mut last_scale)?;
            }
            number.push(c);
        } else if c.is_ascii_alphabetic() {
            if number.is_empty() {
                return None;
            }
            unit.push(c);
        } else {
            return None;
        }
    }
    flush(&mut number, &mut unit, &mut last_scale)?;
    (last_scale.is_some() && total > 0).then_some(total)
}

/// Số giây của một đơn vị (đã bỏ dấu).
fn unit_seconds(unit: &str) -> Option<u64> {
    match unit {
        "h" | "g" | "gio" | "tieng" | "hr" | "hrs" | "hour" | "hours" => Some(3600),
        "p" | "ph" | "phut" | "m" | "min" | "mins" | "minute" | "minutes" => Some(60),
        "s" | "giay" | "sec" | "secs" | "second" | "seconds" => Some(1),
        _ => None,
    }
}

/// Hai hẹn là một nếu cùng phút, cùng lời nhắc (không kể hoa thường, dấu cách thừa).
fn same_key(at: i64, text: &str) -> (i64, String) {
    (at.div_euclid(60_000), text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase())
}

fn clip(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

/// Kho hẹn giờ: đọc lúc mở app, ghi file mỗi lần đổi.
pub struct AlarmsStore {
    path: Option<PathBuf>,
    alarms: Mutex<Vec<Alarm>>,
}

impl AlarmsStore {
    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join("alarms.json");
        let mut alarms = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Vec<Alarm>>(&bytes).ok())
            .unwrap_or_default();
        alarms.retain(|a| !a.id.is_empty());
        alarms.truncate(MAX_ALARMS);
        alarms.sort_by_key(|a| a.at);
        // Hẹn trùng (cùng phút, cùng lời nhắc) lưu từ bản cũ: giữ một.
        let mut seen = std::collections::HashSet::new();
        alarms.retain(|a| seen.insert(same_key(a.at, &a.text)));
        Self { path: Some(path), alarms: Mutex::new(alarms) }
    }

    /// Kho chỉ nằm trong bộ nhớ (test).
    pub fn in_memory() -> Self {
        Self { path: None, alarms: Mutex::new(Vec::new()) }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Alarm>> {
        self.alarms.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn write(&self, alarms: &[Alarm]) -> AppResult<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let bytes = serde_json::to_vec_pretty(alarms).map_err(|e| AppError::internal(e.to_string()))?;
        write_atomic(path, &bytes)
    }

    /// Các hẹn đang chờ, sớm trước.
    pub fn list(&self) -> Vec<Alarm> {
        self.lock().clone()
    }

    /// Hẹn mới lúc `at` (ms Unix). Đã có hẹn cùng phút, cùng lời nhắc (không kể hoa thường, dấu cách thừa) thì không
    /// thêm, trả về hẹn đó và `false`. Đầy kho thì báo lỗi.
    pub fn add(&self, at: i64, text: &str) -> AppResult<(Alarm, bool)> {
        let mut alarms = self.lock();
        let text = clip(text.trim(), MAX_TEXT);
        let key = same_key(at, &text);
        if let Some(same) = alarms.iter().find(|a| same_key(a.at, &a.text) == key) {
            return Ok((same.clone(), false));
        }
        if alarms.len() >= MAX_ALARMS {
            return Err(AppError::bad_request(crate::i18n::tf("errors.alarmsFull", &[("max", &MAX_ALARMS)])));
        }
        let created = now_ms();
        let id = (0..)
            .map(|n| format!("{:x}", (created / 1000) % 0x10_0000 + n))
            .find(|id| !alarms.iter().any(|a| &a.id == id))
            .unwrap_or_default();
        let alarm = Alarm { id, at, text, created };
        let mut next = alarms.clone();
        next.push(alarm.clone());
        next.sort_by_key(|a| a.at);
        self.write(&next)?;
        *alarms = next;
        Ok((alarm, true))
    }

    /// Huỷ hẹn mã `id` (`None`: huỷ hết). Trả về các hẹn đã huỷ.
    pub fn cancel(&self, id: Option<&str>) -> AppResult<Vec<Alarm>> {
        let mut alarms = self.lock();
        let (gone, kept): (Vec<Alarm>, Vec<Alarm>) =
            alarms.iter().cloned().partition(|a| id.is_none_or(|id| a.id.eq_ignore_ascii_case(id)));
        if !gone.is_empty() {
            self.write(&kept)?;
            *alarms = kept;
        }
        Ok(gone)
    }

    /// Lấy ra các hẹn đã tới giờ `now` (ms Unix), bỏ khỏi kho.
    pub fn take_due(&self, now: i64) -> Vec<Alarm> {
        let mut alarms = self.lock();
        if !alarms.first().is_some_and(|a| a.at <= now) {
            return Vec::new();
        }
        let (due, kept): (Vec<Alarm>, Vec<Alarm>) = alarms.iter().cloned().partition(|a| a.at <= now);
        if let Err(e) = self.write(&kept) {
            log!("Không lưu được alarms.json: {e}");
        }
        *alarms = kept;
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn when(arg: &str) -> Option<(When, &str)> {
        parse_when(arg)
    }

    #[test]
    fn clock_is_24_hour() {
        assert_eq!(when("17:30 họp"), Some((When::At { hour: 17, minute: 30 }, "họp")));
        assert_eq!(when("7:05"), Some((When::At { hour: 7, minute: 5 }, "")));
        assert_eq!(when("0:00 ngủ"), Some((When::At { hour: 0, minute: 0 }, "ngủ")));
        assert_eq!(when("24:00 x"), None);
        assert_eq!(when("17:60 x"), None);
        assert_eq!(when("17:5 x"), None);
        assert_eq!(when("5pm x"), None);
    }

    #[test]
    fn durations() {
        assert_eq!(when("15p uống nước"), Some((When::In(15 * 60), "uống nước")));
        assert_eq!(when("15ph x"), Some((When::In(15 * 60), "x")));
        assert_eq!(when("1h30 nghỉ"), Some((When::In(90 * 60), "nghỉ")));
        assert_eq!(when("1h30p"), Some((When::In(90 * 60), "")));
        assert_eq!(when("2g"), Some((When::In(2 * 3600), "")));
        assert_eq!(when("45s"), Some((When::In(45), "")));
        assert_eq!(when("2p30"), Some((When::In(150), "")));
        assert_eq!(when("15 phút uống nước"), Some((When::In(15 * 60), "uống nước")));
        assert_eq!(when("2 tiếng nghỉ"), Some((When::In(2 * 3600), "nghỉ")));
        assert_eq!(when("10 gọi mẹ"), Some((When::In(10 * 60), "gọi mẹ")));
        assert_eq!(when("0p"), None);
        assert_eq!(when("p15"), None);
        assert_eq!(when("15x"), None);
        assert_eq!(when("họp"), None);
        assert_eq!(when("200h"), None);
    }

    #[test]
    fn commands() {
        assert_eq!(parse_command(""), AlarmCommand::List);
        assert_eq!(parse_command("huỷ 1a2b"), AlarmCommand::Cancel(Some("1a2b".into())));
        assert_eq!(parse_command("huy #1a2b"), AlarmCommand::Cancel(Some("1a2b".into())));
        assert_eq!(parse_command("huỷ hết"), AlarmCommand::Cancel(None));
        assert_eq!(parse_command("cancel"), AlarmCommand::Cancel(None));
        assert_eq!(parse_command("họp lúc 5h"), AlarmCommand::Help);
        assert_eq!(
            parse_command("15p  uống nước "),
            AlarmCommand::Add { when: When::In(900), text: "uống nước".into() }
        );
    }

    #[test]
    fn store_takes_due_alarms_in_order() {
        let store = AlarmsStore::in_memory();
        let (late, _) = store.add(181_000, "b").unwrap();
        let (early, _) = store.add(61_000, "a").unwrap();
        assert_ne!(late.id, early.id);
        assert_eq!(store.list().iter().map(|a| a.text.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert!(store.take_due(500).is_empty());
        assert_eq!(store.take_due(62_000), vec![early]);
        assert_eq!(store.cancel(Some(&late.id.to_uppercase())).unwrap(), vec![late]);
        assert!(store.list().is_empty());
    }

    #[test]
    fn same_minute_same_text_is_one_alarm() {
        let store = AlarmsStore::in_memory();
        let (first, new) = store.add(120_000, "Đi  chơi").unwrap();
        assert!(new);
        let (again, new) = store.add(150_000, "đi chơi ").unwrap();
        assert!(!new, "cùng phút, cùng lời nhắc");
        assert_eq!(again, first);
        assert!(store.add(150_000, "đi học").unwrap().1, "cùng phút, khác việc thì vẫn hẹn");
        assert!(store.add(180_000, "đi chơi").unwrap().1, "khác phút thì vẫn hẹn");
        assert_eq!(store.list().len(), 3);
    }

    #[test]
    fn duplicates_saved_by_old_versions_collapse_on_load() {
        let dir = std::env::temp_dir().join(format!("tinyworld-alarms-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let alarm = |id: &str, at: i64, text: &str| Alarm { id: id.into(), at, text: text.into(), created: 0 };
        let saved = vec![alarm("a", 60_000, "đi chơi"), alarm("b", 90_000, "Đi chơi"), alarm("c", 60_000, "đi học")];
        std::fs::write(dir.join("alarms.json"), serde_json::to_vec(&saved).unwrap()).unwrap();
        let ids: Vec<String> = AlarmsStore::load(&dir).list().into_iter().map(|a| a.id).collect();
        assert_eq!(ids, ["a", "c"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancel_all() {
        let store = AlarmsStore::in_memory();
        store.add(1, "a").unwrap();
        store.add(2, "b").unwrap();
        assert_eq!(store.cancel(None).unwrap().len(), 2);
        assert!(store.cancel(Some("x")).unwrap().is_empty());
    }
}
