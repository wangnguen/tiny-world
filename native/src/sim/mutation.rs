//! Đột biến của ao câu: sáu kiểu thời tiết kỳ ảo của ao (`pond_weather`: cầu vồng, sao băng, cực quang, sương tím,
//! bong bóng, mưa vàng). Không có lịch riêng: ao đang có thời tiết kỳ ảo nào thì có đột biến đó (`Weather::mutation`).
//! Lúc có đột biến, nước ao đổi màu, trời có hiệu ứng riêng và ra cá kỳ ảo (`Cond::mutation` trong bảng cá).

use super::pond_weather::Weather;
use serde::{Deserialize, Serialize};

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
    /// Mưa vàng.
    Gold,
}

impl Mutation {
    pub const ALL: [Self; 6] = [Self::Mist, Self::Rainbow, Self::Meteor, Self::Aurora, Self::Bubbles, Self::Gold];

    /// Tên như trong bảng cá và file chữ ("mist").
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

    /// Thời tiết kỳ ảo của ao gây ra đột biến này.
    pub fn weather(self) -> Weather {
        match self {
            Self::Mist => Weather::Mist,
            Self::Rainbow => Weather::Rainbow,
            Self::Meteor => Weather::Meteor,
            Self::Aurora => Weather::Aurora,
            Self::Bubbles => Weather::Bubbles,
            Self::Gold => Weather::Gold,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_doc_lai_duoc() {
        for m in Mutation::ALL {
            assert_eq!(Mutation::from_key(m.key()), Some(m));
            let json = serde_json::to_string(&m).unwrap();
            assert_eq!(json, format!("\"{}\"", m.key()));
            // Thời tiết kỳ ảo cùng tên, gây ra đúng đột biến đó.
            assert_eq!(m.weather().key(), m.key());
            assert_eq!(m.weather().mutation(), Some(m));
        }
        assert_eq!(Mutation::from_key("tornado"), None);
    }
}
