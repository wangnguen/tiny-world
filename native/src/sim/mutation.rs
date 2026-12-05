//! Đột biến của ao câu: thời tiết riêng của ao, không theo trời thật. Mỗi giờ (theo đồng hồ ở thành phố đã chọn) có
//! một lần thử: trúng thì trong giờ đó có một đột biến kéo dài vài chục phút, mở ra vài loài cá kỳ ảo (`Cond::mutation`
//! trong fish.json). Lịch tính thẳng từ ngày giờ bằng một hàm băm cố định, không lưu gì: máy nào, mở lúc nào cũng ra
//! cùng một lịch, và Cài đặt xem trước được các đột biến sắp tới.

use serde::{Deserialize, Serialize};

/// Mỗi giờ có đột biến với xác suất này.
pub const CHANCE: f64 = 0.3;
/// Một đột biến kéo dài từ chừng này tới chừng này phút, nằm gọn trong giờ của nó.
pub const MINUTES: (u32, u32) = (20, 40);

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

/// Đột biến trong một giờ: kiểu, phút bắt đầu (tính trong giờ), dài bao nhiêu phút.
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

/// Đột biến của giờ `hour` ngày `year-month-day` (giờ địa phương), nếu có.
pub fn spell(year: i32, month: u32, day: u32, hour: u32) -> Option<Spell> {
    let seed = ((i64::from(year) * 13 + i64::from(month)) * 32 + i64::from(day)) * 24 + i64::from(hour);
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
    let kinds: Vec<Mutation> = Mutation::ALL.into_iter().filter(|m| m.fits(hour)).collect();
    let mutation = kinds[((next() * kinds.len() as f64) as usize).min(kinds.len() - 1)];
    let minutes = MINUTES.0 + (next() * f64::from(MINUTES.1 - MINUTES.0 + 1)) as u32;
    let start = (next() * f64::from(60 - minutes + 1)) as u32;
    Some(Spell { mutation, start, minutes: minutes.min(60 - start) })
}

/// Đột biến đang diễn ra lúc `hour:minute` ngày `year-month-day`.
pub fn at(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> Option<Mutation> {
    spell(year, month, day, hour).filter(|s| s.covers(minute)).map(|s| s.mutation)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lich_co_dinh_va_dung_ti_le() {
        // Cùng giờ thì cùng đột biến, chạy bao nhiêu lần cũng vậy.
        assert_eq!(spell(2026, 12, 6, 20), spell(2026, 12, 6, 20));
        let mut hits = 0;
        let mut kinds = std::collections::HashSet::new();
        let mut total = 0;
        for day in 1..=28 {
            for month in 1..=12 {
                for hour in 0..24 {
                    total += 1;
                    if let Some(s) = spell(2026, month, day, hour) {
                        hits += 1;
                        kinds.insert(s.mutation);
                        assert!(s.mutation.fits(hour), "{s:?} lúc {hour} giờ");
                        assert!(s.minutes >= MINUTES.0 && s.minutes <= MINUTES.1, "{s:?}");
                        assert!(s.start + s.minutes <= 60, "{s:?}");
                    }
                }
            }
        }
        let rate = f64::from(hits) / f64::from(total);
        assert!((rate - CHANCE).abs() < 0.03, "{rate}");
        assert_eq!(kinds.len(), Mutation::ALL.len());
    }

    #[test]
    fn dang_dien_ra_dung_trong_khoang() {
        let (day, hour, s) = (1..=28)
            .flat_map(|d| (0..24).map(move |h| (d, h)))
            .find_map(|(d, h)| spell(2026, 3, d, h).map(|s| (d, h, s)))
            .unwrap();
        assert_eq!(at(2026, 3, day, hour, s.start), Some(s.mutation));
        assert_eq!(at(2026, 3, day, hour, s.start + s.minutes - 1), Some(s.mutation));
        assert_eq!(at(2026, 3, day, hour, s.start + s.minutes), None);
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
