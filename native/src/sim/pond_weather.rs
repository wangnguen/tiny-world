//! Trời của ao câu: riêng của ao như đột biến (`mutation`), không theo trời thật ở thành phố đã chọn. Mỗi giờ chia
//! theo ngày đêm của ao (`fishing::pond_light`) thành các quãng `BOUNDS`: đêm 0–10, ngày 10–25, đêm 25–40, ngày 40–50,
//! đêm 50–60 phút. Mỗi quãng một kiểu trời, bốc bằng hàm băm cố định của ngày giờ: máy nào, mở lúc nào cũng ra cùng một
//! lịch, và Cài đặt xem trước được. `CHANCE` phần số quãng có trời ra biến thể cá (`NIGHT`, `DAY`, các kiểu ngang
//! nhau), còn lại trời yên (nắng, nhiều mây, mưa).

use super::Sky;
use serde::Serialize;

/// Mốc (phút trong giờ) của các quãng: đêm, ngày, đêm, ngày, đêm.
pub const BOUNDS: [u32; 6] = [0, 10, 25, 40, 50, 60];
/// Mỗi quãng có trời ra biến thể với xác suất này.
pub const CHANCE: f64 = 0.5;
/// Muối của hàm băm: đổi số này là đổi cả lịch.
const SALT: u64 = 0x7ea7_4e12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Weather {
    Sunny,
    Cloudy,
    Rain,
    /// Đêm trời quang: cá ánh trăng.
    Clear,
    Snow,
    /// Giông: cá sấm sét.
    Storm,
    Fog,
    /// Nắng nóng, chỉ ban ngày.
    Heat,
    /// Gió mạnh.
    Wind,
}

impl Weather {
    pub const ALL: [Self; 9] =
        [Self::Sunny, Self::Cloudy, Self::Rain, Self::Clear, Self::Snow, Self::Storm, Self::Fog, Self::Heat, Self::Wind];
    /// Trời ra biến thể cá ban đêm, ban ngày: mỗi lúc năm kiểu, ngang nhau.
    pub const NIGHT: [Self; 5] = [Self::Clear, Self::Snow, Self::Storm, Self::Fog, Self::Wind];
    pub const DAY: [Self; 5] = [Self::Heat, Self::Snow, Self::Storm, Self::Fog, Self::Wind];
    /// Trời yên ban đêm, ban ngày.
    const CALM_NIGHT: [Self; 2] = [Self::Cloudy, Self::Rain];
    const CALM_DAY: [Self; 3] = [Self::Sunny, Self::Cloudy, Self::Rain];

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
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|w| w.key() == key)
    }

    /// Trời để xét điều kiện ra cá (`Cond::sky` trong bảng cá): nắng nóng là trời nắng, gió mạnh là trời nhiều mây.
    pub fn sky(self) -> Sky {
        match self {
            Self::Sunny | Self::Heat => Sky::Sunny,
            Self::Cloudy | Self::Wind => Sky::Cloudy,
            Self::Rain => Sky::Rain,
            Self::Clear => Sky::Clear,
            Self::Snow => Sky::Snow,
            Self::Storm => Sky::Storm,
            Self::Fog => Sky::Fog,
        }
    }

    /// Trời yên, không ra biến thể cá nào.
    pub fn calm(self) -> bool {
        Self::CALM_DAY.contains(&self)
    }
}

/// Một quãng trời: kiểu, phút bắt đầu và hết (tính trong giờ).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stretch {
    pub weather: Weather,
    pub start: u32,
    pub end: u32,
}

/// Các quãng trời trong giờ `hour` ngày `year-month-day` (giờ địa phương), theo thứ tự thời gian.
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
        let night = i % 2 == 0;
        let kinds: &[Weather] = match (next() < CHANCE, night) {
            (true, true) => &Weather::NIGHT,
            (true, false) => &Weather::DAY,
            (false, true) => &Weather::CALM_NIGHT,
            (false, false) => &Weather::CALM_DAY,
        };
        let weather = kinds[((next() * kinds.len() as f64) as usize).min(kinds.len() - 1)];
        Stretch { weather, start: BOUNDS[i], end: BOUNDS[i + 1] }
    })
}

/// Trời của ao lúc `hour:minute` ngày `year-month-day`.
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
                        // Trời quang chỉ có ban đêm (ánh trăng), nắng, nắng nóng chỉ có ban ngày.
                        let night = pond_light(f64::from(s.start) + 1.0) < NIGHT_LIGHT;
                        assert_eq!(night, i % 2 == 0, "{s:?}");
                        if night {
                            assert!(!matches!(s.weather, Weather::Sunny | Weather::Heat), "{s:?}");
                        } else {
                            assert_ne!(s.weather, Weather::Clear, "{s:?}");
                        }
                    }
                }
            }
        }
        let share = |w: Weather| seen.get(&w).copied().unwrap_or(0) as f64 / total as f64;
        let stormy: f64 = Weather::ALL.iter().filter(|w| !w.calm()).map(|w| share(*w)).sum();
        assert!((stormy - CHANCE).abs() < 0.02, "{stormy}");
        // Tuyết, giông, sương, gió ra cả ngày lẫn đêm nên ngang nhau, mỗi kiểu chừng một phần năm.
        for w in [Weather::Snow, Weather::Storm, Weather::Fog, Weather::Wind] {
            assert!((share(w) - CHANCE / 5.0).abs() < 0.015, "{w:?} {}", share(w));
        }
        assert_eq!(seen.len(), Weather::ALL.len());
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
