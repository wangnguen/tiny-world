//! Đột biến của ao câu: thời tiết riêng của ao, không theo trời thật. Mỗi giờ (theo đồng hồ ở thành phố đã chọn) chia
//! làm vài khung; mỗi khung có một lần thử: trúng thì trong khung đó có một đột biến ngắn, mở ra vài loài cá kỳ ảo
//! (`Cond::mutation` trong fish.json). Lịch tính thẳng từ ngày giờ bằng một hàm băm cố định, không lưu gì: máy nào, mở
//! lúc nào cũng ra cùng một lịch, và Cài đặt xem trước được các đột biến sắp tới.

use serde::{Deserialize, Serialize};

/// Mỗi giờ chia thành các khung chừng này phút.
pub const SLOT: u32 = 20;
/// Mỗi khung có đột biến với xác suất này.
pub const CHANCE: f64 = 0.5;
/// Một đột biến kéo dài từ chừng này tới chừng này phút, nằm gọn trong khung của nó.
pub const MINUTES: (u32, u32) = (5, 10);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mutation {
    /// Sương tím phủ mặt ao.
    Mist,
    /// Cầu vồng bắc qua ao, chỉ ban ngày.
    Rainbow,
    /// Mưa sao băng, chỉ ban đêm.
    Meteor,
    /// Cực quang, chỉ ban đêm.
    Aurora,
    /// Bong bóng nổi lên khắp ao.
    Bubbles,
    /// Mưa vàng: cá vàng kim dễ ra gấp `GOLD_BOOST` lần.
    Gold,
}

/// Lúc mưa vàng, biến thể vàng kim dễ ra gấp chừng này lần.
pub const GOLD_BOOST: f64 = 5.0;
/// Muối của hàm băm: đổi số này là đổi cả lịch.
const SALT: u64 = 0x5eed_f15e;

impl Mutation {
    pub const ALL: [Self; 6] = [Self::Mist, Self::Rainbow, Self::Meteor, Self::Aurora, Self::Bubbles, Self::Gold];

    /// Tên như trong fish.json và file chữ ("mist").
    pub fn key(self) -> &'static str {
        match self {
            Self::Mist => "mist",
            Self::Rainbow => "rainbow",
            Self::Meteor => "meteor",
            Self::Aurora => "aurora",
            Self::Bubbles => "bubbles",
            Self::Gold => "gold",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.key() == key)
    }

    /// Xảy ra được trong giờ `hour` (0–23): cầu vồng cần trời sáng (7–17 giờ), sao băng, cực quang cần trời tối (19–5 giờ).
    pub fn fits(self, hour: u32) -> bool {
        match self {
            Self::Rainbow => (7..17).contains(&hour),
            Self::Meteor | Self::Aurora => !(5..19).contains(&hour),
            _ => true,
        }
    }
}

/// Một đột biến: kiểu, phút bắt đầu (tính trong giờ), dài bao nhiêu phút.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spell {
    pub mutation: Mutation,
    pub start: u32,
    pub minutes: u32,
}

impl Spell {
    /// Đang diễn ra ở phút `minute` của giờ.
    pub fn covers(&self, minute: u32) -> bool {
        minute >= self.start && minute < self.start + self.minutes
    }
}

/// Các đột biến trong giờ `hour` ngày `year-month-day` (giờ địa phương), theo thứ tự thời gian; mỗi khung nhiều nhất
/// một đột biến.
pub fn spells(year: i32, month: u32, day: u32, hour: u32) -> Vec<Spell> {
    let kinds: Vec<Mutation> = Mutation::ALL.into_iter().filter(|m| m.fits(hour)).collect();
    (0..60 / SLOT)
        .filter_map(|slot| {
            let seed = (((i64::from(year) * 13 + i64::from(month)) * 32 + i64::from(day)) * 24 + i64::from(hour)) * 8
                + i64::from(slot);
            let mut state = seed as u64 ^ SALT;
            let mut next = || {
                state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
                let mut z = state;
                z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
                ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
            };
            if next() >= CHANCE {
                return None;
            }
            let mutation = kinds[((next() * kinds.len() as f64) as usize).min(kinds.len() - 1)];
            let minutes = MINUTES.0 + (next() * f64::from(MINUTES.1 - MINUTES.0 + 1)) as u32;
            let minutes = minutes.min(MINUTES.1);
            let start = slot * SLOT + (next() * f64::from(SLOT - minutes + 1)) as u32;
            Some(Spell { mutation, start, minutes })
        })
        .collect()
}

/// Đột biến đang diễn ra lúc `hour:minute` ngày `year-month-day`.
pub fn at(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> Option<Mutation> {
    spells(year, month, day, hour).into_iter().find(|s| s.covers(minute)).map(|s| s.mutation)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lich_co_dinh_va_dung_ti_le() {
        // Cùng giờ thì cùng đột biến, chạy bao nhiêu lần cũng vậy.
        assert_eq!(spells(2026, 12, 6, 20), spells(2026, 12, 6, 20));
        let mut hits = 0;
        let mut kinds = std::collections::HashSet::new();
        let mut slots = 0;
        for day in 1..=28 {
            for month in 1..=12 {
                for hour in 0..24 {
                    slots += 60 / SLOT;
                    let list = spells(2026, month, day, hour);
                    for (i, s) in list.iter().enumerate() {
                        hits += 1;
                        kinds.insert(s.mutation);
                        assert!(s.mutation.fits(hour), "{s:?} lúc {hour} giờ");
                        assert!(s.minutes >= MINUTES.0 && s.minutes <= MINUTES.1, "{s:?}");
                        assert!(s.start + s.minutes <= 60, "{s:?}");
                        // Mỗi đột biến nằm gọn trong khung của nó, không chồng lên nhau.
                        assert_eq!(s.start / SLOT, (s.start + s.minutes - 1) / SLOT, "{s:?}");
                        if i > 0 {
                            assert!(list[i - 1].start + list[i - 1].minutes <= s.start);
                        }
                    }
                }
            }
        }
        let rate = f64::from(hits) / f64::from(slots);
        assert!((rate - CHANCE).abs() < 0.03, "{rate}");
        assert_eq!(kinds.len(), Mutation::ALL.len());
    }

    #[test]
    fn dang_dien_ra_dung_trong_khoang() {
        let (day, hour, s) = (1..=28)
            .flat_map(|d| (0..24).map(move |h| (d, h)))
            .find_map(|(d, h)| spells(2026, 3, d, h).first().map(|s| (d, h, *s)))
            .unwrap();
        assert_eq!(at(2026, 3, day, hour, s.start), Some(s.mutation));
        assert_eq!(at(2026, 3, day, hour, s.start + s.minutes - 1), Some(s.mutation));
        let end = s.start + s.minutes;
        let next = spells(2026, 3, day, hour).into_iter().find(|o| o.covers(end)).map(|o| o.mutation);
        assert_eq!(at(2026, 3, day, hour, end), next);
    }

    #[test]
    fn ten_doc_lai_duoc() {
        for m in Mutation::ALL {
            assert_eq!(Mutation::from_key(m.key()), Some(m));
            let json = serde_json::to_string(&m).unwrap();
            assert_eq!(json, format!("\"{}\"", m.key()));
        }
        assert_eq!(Mutation::from_key("tornado"), None);
    }
}
