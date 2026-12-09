//! Hẹn giờ của `/hen` (kho ở `tinyworld_backend::alarms`): đổi giờ người dùng gõ ra mốc thời gian theo giờ máy, chữ
//! giờ hiện cho người dùng, và luồng nền mỗi giây lấy các hẹn đã tới giờ gửi vào vòng lặp chính.

use jiff::{Timestamp, Zoned};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Duration;
use tinyworld_backend::alarms::{self, Alarm, AlarmsStore, When};
use tinyworld_backend::i18n::Lang;

/// Hẹn trễ quá chừng này ms (app tắt lúc tới giờ) thì pet nói rõ giờ đã hẹn.
pub const LATE_MS: i64 = 60_000;

/// Mốc nhắc (ms Unix) cho `when`, tính từ `now`: giờ:phút đã qua (hay đúng bây giờ) trong hôm nay là ngày mai.
pub fn due_at(when: When, now: &Zoned) -> Option<i64> {
    match when {
        When::In(seconds) => Some(now.timestamp().as_millisecond() + i64::try_from(seconds).ok()? * 1000),
        When::At { hour, minute } => {
            let mut date = now.date();
            let at = |date: jiff::civil::Date| {
                date.at(hour as i8, minute as i8, 0, 0).to_zoned(now.time_zone().clone()).ok()
            };
            if at(date)?.timestamp() <= now.timestamp() {
                date = date.tomorrow().ok()?;
            }
            Some(at(date)?.timestamp().as_millisecond())
        }
    }
}

/// Giờ của mốc `at` theo giờ máy ("17:30"), sang ngày sau `now` thì thêm "mai".
pub fn clock_label(at: i64, now: &Zoned, lang: Lang) -> String {
    let Ok(stamp) = Timestamp::from_millisecond(at) else {
        return String::new();
    };
    let zoned = stamp.to_zoned(now.time_zone().clone());
    let clock = format!("{:02}:{:02}", zoned.hour(), zoned.minute());
    if zoned.date() > now.date() {
        lang.tf("assistant.replies.alarmTomorrow", &[("clock", &clock)])
    } else {
        clock
    }
}

/// Còn bao lâu tới giờ nhắc (`ms` mili giây): "còn 5 phút", "còn 1 giờ 20 phút", "sắp tới".
pub fn left_label(ms: i64, lang: Lang) -> String {
    let minutes = (ms.max(0) + 59_999) / 60_000;
    let (hours, minutes) = (minutes / 60, minutes % 60);
    match (hours, minutes) {
        (0, 0) => lang.t("assistant.replies.alarmLeftSoon"),
        (0, m) => lang.tf("assistant.replies.alarmLeftMinutes", &[("m", &m)]),
        (h, 0) => lang.tf("assistant.replies.alarmLeftHours", &[("h", &h)]),
        (h, m) => lang.tf("assistant.replies.alarmLeftBoth", &[("h", &h), ("m", &m)]),
    }
}

/// Câu pet nói lúc tới giờ hẹn `alarm` (đang là `now` ms Unix).
pub fn due_line(alarm: &Alarm, now: &Zoned, lang: Lang) -> String {
    let late = now.timestamp().as_millisecond() - alarm.at > LATE_MS;
    let text = alarm.text.trim();
    match (late, text.is_empty()) {
        (false, false) => lang.tf("assistant.replies.alarmDue", &[("text", &text)]),
        (false, true) => lang.t("assistant.replies.alarmDueBare"),
        (true, empty) => {
            let clock = Timestamp::from_millisecond(alarm.at)
                .map(|t| {
                    let z = t.to_zoned(now.time_zone().clone());
                    format!("{:02}:{:02}", z.hour(), z.minute())
                })
                .unwrap_or_default();
            if empty {
                lang.tf("assistant.replies.alarmDueLateBare", &[("clock", &clock)])
            } else {
                lang.tf("assistant.replies.alarmDueLate", &[("clock", &clock), ("text", &text)])
            }
        }
    }
}

/// Mỗi giây lấy các hẹn đã tới giờ ra khỏi kho, gửi `make(hẹn)` vào vòng lặp chính rồi đánh thức nó.
pub fn watch<M: Send + 'static>(store: Arc<AlarmsStore>, tx: Sender<M>, make: fn(Vec<Alarm>) -> M) {
    std::thread::spawn(move || loop {
        let due = store.take_due(alarms::now_ms());
        if !due.is_empty() {
            if tx.send(make(due)).is_err() {
                break;
            }
            crate::window::wake();
        }
        std::thread::sleep(Duration::from_secs(1));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Zoned {
        format!("{text}[Asia/Ho_Chi_Minh]").parse().unwrap()
    }

    fn clock(ms: i64, now: &Zoned) -> String {
        clock_label(ms, now, Lang::En)
    }

    #[test]
    fn clock_later_today_or_tomorrow() {
        let now = at("2026-12-09T10:15:00");
        let today = due_at(When::At { hour: 17, minute: 30 }, &now).unwrap();
        assert_eq!(clock(today, &now), "17:30");
        let tomorrow = due_at(When::At { hour: 7, minute: 0 }, &now).unwrap();
        assert!(clock(tomorrow, &now).starts_with("07:00") && clock(tomorrow, &now) != "07:00");
        // Đúng phút bây giờ: ngày mai, không nhắc ngay.
        let same = due_at(When::At { hour: 10, minute: 15 }, &now).unwrap();
        assert_eq!(same - now.timestamp().as_millisecond(), 24 * 3600 * 1000);
    }

    #[test]
    fn durations_add_to_now() {
        let now = at("2026-12-09T23:50:00");
        let due = due_at(When::In(15 * 60), &now).unwrap();
        assert_eq!(due - now.timestamp().as_millisecond(), 15 * 60 * 1000);
        assert_ne!(clock(due, &now), "00:05");
        assert!(clock(due, &now).starts_with("00:05"));
    }

    #[test]
    fn time_left() {
        assert_eq!(left_label(0, Lang::Vi), Lang::Vi.t("assistant.replies.alarmLeftSoon"));
        assert!(left_label(30_000, Lang::En).contains('1'));
        assert!(left_label(90 * 60_000, Lang::En).contains("1") && left_label(90 * 60_000, Lang::En).contains("30"));
        assert!(!left_label(120 * 60_000, Lang::En).contains("0 min"));
    }

    #[test]
    fn late_alarms_say_the_clock() {
        let now = at("2026-12-09T10:15:00");
        let ms = now.timestamp().as_millisecond();
        let alarm = |at: i64, text: &str| Alarm { id: "a".into(), at, text: text.into(), created: 0 };
        assert!(!due_line(&alarm(ms - 1000, "họp"), &now, Lang::En).contains("10:"));
        assert!(due_line(&alarm(ms - 3_600_000, "họp"), &now, Lang::En).contains("09:15"));
    }
}
