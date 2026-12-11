//! Thời tiết của ao câu: riêng của ao, không theo trời thật ở thành phố đã chọn. Mỗi giờ chia theo ngày đêm của ao
//! (`fishing::pond_light`) thành các quãng `BOUNDS`: đêm 0–10, ngày 10–25, đêm 25–40, ngày 40–50, đêm 50–60 phút. Mỗi
//! quãng một kiểu thời tiết (`DAY` hay `NIGHT`, các kiểu ngang nhau), bốc bằng hàm băm cố định của ngày giờ: máy nào, mở
//! lúc nào cũng ra cùng một lịch, và Cài đặt xem trước được.
//!
//! Mỗi kiểu thời tiết gây ra một đột biến màu cá (`fishing::weather_variant`). Sáu kiểu kỳ ảo (cầu vồng, sao băng, cực
//! quang, sương tím, bong bóng, mưa vàng) còn là đột biến của ao (`Weather::mutation`): nước đổi màu, ra cá kỳ ảo. Mỗi
//! lúc chỉ có một kiểu nên không có cảnh mặt trời cùng sao băng hay cầu vồng giữa đêm.

use super::mutation::Mutation;
use super::Sky;
use serde::{Deserialize, Serialize};

/// Mốc (phút trong giờ) của các quãng: đêm, ngày, đêm, ngày, đêm.
pub const BOUNDS: [u32; 6] = [0, 10, 25, 40, 50, 60];
/// Muối của hàm băm: đổi số này là đổi cả lịch.
const SALT: u64 = 0x7ea7_4e12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Weather {
    /// Nắng, chỉ ban ngày.
    Sunny,
    Cloudy,
    Rain,
    /// Đêm trời quang, chỉ ban đêm: cá ánh trăng.
    Clear,
    Snow,
    /// Giông: cá sấm sét.
    Storm,
    Fog,
    /// Nắng nóng, chỉ ban ngày.
    Heat,
    /// Gió mạnh.
    Wind,
    /// Cầu vồng bắc qua ao, chỉ ban ngày.
    Rainbow,
    /// Mưa sao băng, chỉ ban đêm.
    Meteor,
    /// Cực quang, chỉ ban đêm.
    Aurora,
    /// Sương tím phủ mặt ao.
    Mist,
    /// Bong bóng nổi lên khắp ao.
    Bubbles,
    /// Mưa vàng.
    Gold,
}

impl Weather {
    pub const ALL: [Self; 15] = [
        Self::Sunny,
        Self::Cloudy,
        Self::Rain,
        Self::Clear,
        Self::Snow,
        Self::Storm,
        Self::Fog,
        Self::Heat,
        Self::Wind,
        Self::Rainbow,
        Self::Meteor,
        Self::Aurora,
        Self::Mist,
        Self::Bubbles,
        Self::Gold,
    ];
    /// Thời tiết ban ngày, ban đêm của ao: mỗi lúc mười hai kiểu, ngang nhau.
    pub const DAY: [Self; 12] = [
        Self::Sunny,
        Self::Cloudy,
        Self::Rain,
        Self::Heat,
        Self::Snow,
        Self::Storm,
        Self::Fog,
        Self::Wind,
        Self::Rainbow,
        Self::Mist,
        Self::Bubbles,
        Self::Gold,
    ];
    pub const NIGHT: [Self; 12] = [
        Self::Cloudy,
        Self::Rain,
        Self::Clear,
        Self::Snow,
        Self::Storm,
        Self::Fog,
        Self::Wind,
        Self::Meteor,
        Self::Aurora,
        Self::Mist,
        Self::Bubbles,
        Self::Gold,
    ];

    /// Tên như trong file chữ ("storm").
    pub fn key(self) -> &'static str {
        match self {
            Self::Sunny => "sunny",
            Self::Cloudy => "cloudy",
            Self::Rain => "rain",
            Self::Clear => "clear",
            Self::Snow => "snow",
            Self::Storm => "storm",
            Self::Fog => "fog",
            Self::Heat => "heat",
            Self::Wind => "wind",
            Self::Rainbow => "rainbow",
            Self::Meteor => "meteor",
            Self::Aurora => "aurora",
            Self::Mist => "mist",
            Self::Bubbles => "bubbles",
            Self::Gold => "gold",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|w| w.key() == key)
    }

    /// Đột biến của ao mà kiểu kỳ ảo này gây ra; thời tiết thường thì không có.
    pub fn mutation(self) -> Option<Mutation> {
        match self {
            Self::Rainbow => Some(Mutation::Rainbow),
            Self::Meteor => Some(Mutation::Meteor),
            Self::Aurora => Some(Mutation::Aurora),
            Self::Mist => Some(Mutation::Mist),
            Self::Bubbles => Some(Mutation::Bubbles),
            Self::Gold => Some(Mutation::Gold),
            _ => None,
        }
    }

    /// Trời cho hiệu ứng thời tiết quanh pet đang câu (`Ambience::place`): nắng nóng, cầu vồng, mưa vàng là trời nắng;
    /// gió mạnh, bong bóng là trời nhiều mây; sao băng, cực quang là trời quang; sương tím là sương mù.
    pub fn sky(self) -> Sky {
        match self {
            Self::Sunny | Self::Heat | Self::Rainbow | Self::Gold => Sky::Sunny,
            Self::Cloudy | Self::Wind | Self::Bubbles => Sky::Cloudy,
            Self::Rain => Sky::Rain,
            Self::Clear | Self::Meteor | Self::Aurora => Sky::Clear,
            Self::Snow => Sky::Snow,
            Self::Storm => Sky::Storm,
            Self::Fog | Self::Mist => Sky::Fog,
        }
    }
}

/// Một quãng thời tiết: kiểu, phút bắt đầu và hết (tính trong giờ).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stretch {
    pub weather: Weather,
    pub start: u32,
    pub end: u32,
}

/// Các quãng thời tiết trong giờ `hour` ngày `year-month-day` (giờ địa phương), theo thứ tự thời gian.
pub fn stretches(year: i32, month: u32, day: u32, hour: u32) -> [Stretch; 5] {
    std::array::from_fn(|i| {
        let seed = (((i64::from(year) * 13 + i64::from(month)) * 32 + i64::from(day)) * 24 + i64::from(hour)) * 8 + i as i64;
        let mut state = seed as u64 ^ SALT;
        let mut next = || {
            state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
        };
        let kinds: &[Weather] = if i % 2 == 0 { &Weather::NIGHT } else { &Weather::DAY };
        let weather = kinds[((next() * kinds.len() as f64) as usize).min(kinds.len() - 1)];
        Stretch { weather, start: BOUNDS[i], end: BOUNDS[i + 1] }
    })
}

/// Thời tiết của ao lúc `hour:minute` ngày `year-month-day`.
pub fn at(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> Weather {
    let list = stretches(year, month, day, hour);
    list.iter().find(|s| minute < s.end).unwrap_or(&list[4]).weather
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::fishing::{pond_light, NIGHT_LIGHT};
    use std::collections::HashMap;

    #[test]
    fn lich_co_dinh_va_cac_kieu_ngang_nhau() {
        assert_eq!(stretches(2026, 12, 6, 20), stretches(2026, 12, 6, 20));
        let mut seen: HashMap<Weather, usize> = HashMap::new();
        let mut total = 0;
        for day in 1..=28 {
            for month in 1..=12 {
                for hour in 0..24 {
                    for (i, s) in stretches(2026, month, day, hour).iter().enumerate() {
                        total += 1;
                        *seen.entry(s.weather).or_default() += 1;
                        // Trời quang, sao băng, cực quang chỉ có ban đêm; nắng, nắng nóng, cầu vồng chỉ có ban ngày.
                        let night = pond_light(f64::from(s.start) + 1.0) < NIGHT_LIGHT;
                        assert_eq!(night, i % 2 == 0, "{s:?}");
                        let list: &[Weather] = if night { &Weather::NIGHT } else { &Weather::DAY };
                        assert!(list.contains(&s.weather), "{s:?}");
                    }
                }
            }
        }
        let share = |w: Weather| seen.get(&w).copied().unwrap_or(0) as f64 / total as f64;
        // Kiểu có cả ngày lẫn đêm thì mỗi quãng một phần mười hai.
        for w in [Weather::Cloudy, Weather::Storm, Weather::Mist, Weather::Gold] {
            assert!((share(w) - 1.0 / 12.0).abs() < 0.01, "{w:?} {}", share(w));
        }
        // Kiểu chỉ ban ngày (2 trên 5 quãng) hay chỉ ban đêm (3 trên 5 quãng).
        assert!((share(Weather::Rainbow) - 0.4 / 12.0).abs() < 0.008, "{}", share(Weather::Rainbow));
        assert!((share(Weather::Meteor) - 0.6 / 12.0).abs() < 0.008, "{}", share(Weather::Meteor));
        assert_eq!(seen.len(), Weather::ALL.len());
    }

    #[test]
    fn ten_doc_lai_duoc() {
        for w in Weather::ALL {
            assert_eq!(Weather::from_key(w.key()), Some(w));
            assert_eq!(serde_json::to_string(&w).unwrap(), format!("\"{}\"", w.key()));
        }
    }

    #[test]
    fn dung_quang_theo_phut() {
        let list = stretches(2026, 3, 4, 9);
        assert_eq!(at(2026, 3, 4, 9, 0), list[0].weather);
        assert_eq!(at(2026, 3, 4, 9, 24), list[1].weather);
        assert_eq!(at(2026, 3, 4, 9, 25), list[2].weather);
        assert_eq!(at(2026, 3, 4, 9, 59), list[4].weather);
    }
}
