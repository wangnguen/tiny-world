//! Góc câu cá: bảng cá (packages/core/src/fish/, dựng bằng scripts/fish.mjs), chọn cá theo giờ, trời, âm lịch, và
//! một buổi câu của một pet ở góc trái mặt đất: bóng cá bơi trong ao, thả câu, chờ, cá rỉa phao, cá cắn, giật lên,
//! khoe cá. Người dùng bấm vào pet lúc cá cắn thì chắc chắn được cá; không bấm thì pet tự giật, hay xổng hơn. Ở đây
//! chỉ có số liệu và luật; vẽ ở `crate::pond`, lưu sổ cá ở app.

use super::mutation::Mutation;
use super::pond_weather::Weather;
use super::rng::Rng;
use super::Sky;
use serde::Deserialize;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// Một buổi câu kéo dài chừng này giây (lượt đang dở thì câu nốt).
pub const SESSION_TIME: (f64, f64) = (180.0, 360.0);
/// Quăng câu, phao rơi xuống nước.
pub const CAST_TIME: f64 = 1.0;
/// Phao nằm yên chừng này giây rồi mới có cá bơi lại.
pub const WAIT_TIME: (f64, f64) = (4.0, 14.0);
/// Cá rỉa phao ngẫu nhiên 1–7 lần, cách nhau chừng này giây, rồi mới cắn thật.
pub const NIBBLES: (u32, u32) = (1, 7);
pub const NIBBLE_GAP: (f64, f64) = (0.7, 1.4);
/// Cá cắn câu: bấm vào pet trong chừng này giây thì chắc chắn được cá (con to thì vào kéo co).
pub const BITE_WINDOW: f64 = 2.0;
/// Không bấm thì bốc một số ngẫu nhiên 0–100: lớn hơn mốc này thì pet tự giật (con nhỏ: được cá; con to: pet tự kéo
/// co, `AUTO_TUG`), không thì cá xổng.
pub const AUTO_YANK: f64 = 50.0;
/// Cỡ bóng dưới nước, 1 (nhỏ nhất) tới 7 (to nhất), theo cỡ thật của từng con (cm): từ mỗi mốc này trở lên là lớn
/// thêm một cỡ. Mốc sau gấp đôi mốc trước, phủ đều cá từ 2 cm tới 300 cm. Rác có bóng cỡ `JUNK_SHADOW`.
/// 1: dưới 5 cm, 2: 5–10, 3: 10–20, 4: 20–40, 5: 40–80, 6: 80–150 (phải kéo co), 7: từ 150 cm.
pub const SHADOW_CUTS: [f64; 6] = [5.0, 10.0, 20.0, 40.0, 80.0, 150.0];
pub const JUNK_SHADOW: u8 = 2;
/// Bề dài bóng (px) ở mốc dưới của cỡ 1–7; trong một cỡ, con càng dài (cm) bóng càng dài tới mốc của cỡ kế tiếp.
pub const SHADOW_LENGTH: [f64; 7] = [7.0, 10.0, 14.0, 19.0, 25.0, 32.0, 41.0];
/// Cá nhỏ nhất, to nhất trong bảng (cm) và bề dài bóng (px) của con to nhất.
const SHADOW_MIN_CM: f64 = 2.0;
const SHADOW_MAX_CM: f64 = 300.0;
const SHADOW_MAX_LENGTH: f64 = 50.0;
/// Bóng từ cỡ này trở lên thì cắn câu xong phải kéo co mới lên.
pub const FIGHT_SHADOW: u8 = 6;
/// Kéo co: số lần bấm để kéo con bóng cỡ 6, cỡ 7 lên; cá huyền thoại thêm chừng này lần.
pub const FIGHT_CLICKS: [f64; 2] = [10.0, 15.0];
pub const FIGHT_LEGEND: f64 = 4.0;
/// Cá vùng vẫy cách nhau chừng này giây, mỗi lần chừng này giây; lúc cá vùng, mỗi lần bấm chỉ kéo được chừng này phần.
pub const THRASH_GAP: (f64, f64) = (1.4, 2.8);
pub const THRASH_TIME: (f64, f64) = (0.6, 1.0);
pub const THRASH_GRIP: f64 = 0.25;
/// Bấm đúng lúc cá đang vùng thì dây đứt với xác suất này.
pub const SNAP_CHANCE: f64 = 0.08;
/// Thôi bấm chừng này giây thì cá hồi sức, mỗi giây chừng này phần; thôi bấm hẳn `FIGHT_GIVE_UP` giây thì cá chạy.
pub const REST_AFTER: f64 = 1.0;
pub const REGAIN: f64 = 0.08;
pub const FIGHT_GIVE_UP: f64 = 3.0;
/// Pet tự kéo co (người dùng không bấm lúc cá to cắn): giật cách nhau chừng này giây, cá vùng cũng cứ giật.
pub const AUTO_TUG: (f64, f64) = (0.25, 0.5);
pub const AUTO_WAIT: f64 = 0.5;
/// Kéo co: phao (cá) bị kéo dần về phía bờ, hết sức thì đã đi được chừng này phần đường.
pub const FIGHT_DRAG: f64 = 0.7;
/// Giật cần: cá (nếu dính) bị kéo khỏi mặt nước, treo ở đầu dây lên tới ngọn cần.
pub const REEL_TIME: f64 = 0.6;
/// Khoe cá vừa câu được, hoặc tiếc con vừa xổng.
pub const SHOW_TIME: f64 = 3.5;
pub const MISS_TIME: f64 = 2.0;
/// Cầu, ao, cần câu hiện dần lên lúc bắt đầu và mờ dần lúc xong.
pub const FADE_TIME: f64 = 1.0;
/// Trong ao có tối đa chừng này bóng cá; bóng mới hiện cách nhau chừng này giây.
pub const MAX_SHADOWS: usize = 3;
pub const SPAWN_GAP: (f64, f64) = (3.0, 8.0);
/// Tốc độ bóng cá bơi lững lờ, bơi lại phao, bỏ chạy (px/s).
pub const SWIM_SPEED: (f64, f64) = (5.0, 12.0);
pub const APPROACH_SPEED: f64 = 14.0;
pub const FLEE_SPEED: f64 = 45.0;
/// Con bơi lại hiện ra cách phao chừng này px; lúc rỉa, cắn thì ở sát mặt nước (độ sâu này, 0 là mặt nước).
pub const APPROACH_FROM: (f64, f64) = (25.0, 40.0);
pub const HOOK_DEPTH: f64 = 0.06;
/// Bóng cá đang bơi tự quay đầu với xác suất này mỗi giây.
pub const TURN_RATE: f64 = 0.12;
/// Ao: cách mép trái màn hình (tính từ chỗ pet ngồi), rộng, sâu (px). Mặt nước cao hơn mặt đất `POND_DEPTH`.
pub const SPOT_MARGIN: f64 = 14.0;
pub const POND_GAP: f64 = 10.0;
pub const POND_WIDTH: f64 = 220.0;
pub const POND_DEPTH: f64 = 28.0;
/// Phao cách hai bờ ao ít nhất chừng này px.
pub const BOBBER_MARGIN: f64 = 22.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    Common,
    Rare,
    Epic,
    Legend,
    Junk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TimeOfDay {
    /// 5–7 giờ.
    Dawn,
    /// 7–17 giờ.
    Day,
    /// 17–19 giờ.
    Dusk,
    /// 19–5 giờ.
    Night,
}

impl TimeOfDay {
    pub fn at(hour: f64) -> Self {
        match hour {
            h if (5.0..7.0).contains(&h) => Self::Dawn,
            h if (7.0..17.0).contains(&h) => Self::Day,
            h if (17.0..19.0).contains(&h) => Self::Dusk,
            _ => Self::Night,
        }
    }
}

/// Ngày đêm ở góc câu cá chạy theo phút của giờ thật, lặp lại mỗi giờ: phút 00–10 đêm, 10–25 ngày, 25–40 đêm, 40–50
/// ngày, 50–60 đêm. Độ sáng của ao lúc phút `minute` (1 là ban ngày, 0 là ban đêm) theo đúng giờ của cá
/// (`pond_hour`): bình minh sáng dần, hoàng hôn tối dần, không nhảy đột ngột.
pub fn pond_light(minute: f64) -> f64 {
    match pond_hour(minute) {
        h if (5.0..7.0).contains(&h) => (h - 5.0) / 2.0,
        h if (7.0..17.0).contains(&h) => 1.0,
        h if (17.0..19.0).contains(&h) => 1.0 - (h - 17.0) / 2.0,
        _ => 0.0,
    }
}

/// Độ sáng dưới mức này thì ao tính là đêm (đèn lồng, đèn đá sáng lên, đom đóm nhiều hơn).
pub const NIGHT_LIGHT: f64 = 0.3;

/// Giờ trong ngày ứng với phút `minute` theo chu kỳ của `pond_light`, cho điều kiện ra cá (`TimeOfDay`): mỗi lượt
/// ngày mở đầu bằng bình minh (2 phút), kết thúc bằng hoàng hôn (4 phút lượt đầu, 2 phút lượt sau); còn lại là đêm.
pub fn pond_hour(minute: f64) -> f64 {
    let span = |m: f64, from: f64, to: f64, h0: f64, h1: f64| h0 + (m - from) / (to - from) * (h1 - h0);
    match minute.rem_euclid(60.0) {
        m if (10.0..12.0).contains(&m) => span(m, 10.0, 12.0, 5.0, 7.0),
        m if (12.0..21.0).contains(&m) => span(m, 12.0, 21.0, 7.0, 17.0),
        m if (21.0..25.0).contains(&m) => span(m, 21.0, 25.0, 17.0, 19.0),
        m if (25.0..40.0).contains(&m) => span(m, 25.0, 40.0, 19.0, 29.0) % 24.0,
        m if (40.0..42.0).contains(&m) => span(m, 40.0, 42.0, 5.0, 7.0),
        m if (42.0..48.0).contains(&m) => span(m, 42.0, 48.0, 7.0, 17.0),
        m if (48.0..50.0).contains(&m) => span(m, 48.0, 50.0, 17.0, 19.0),
        // 50–60 rồi 0–10: một đêm dài 20 phút.
        m => span((m + 10.0) % 60.0, 0.0, 20.0, 19.0, 29.0) % 24.0,
    }
}

/// Giờ (theo `pond_hour`), trời của ao, ngày âm lịch ở thành phố đã chọn, đột biến của ao: quyết định cá nào ra.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Env {
    /// Giờ trong ngày (0–24).
    pub hour: f64,
    /// Trời riêng của ao (crate::sim::pond_weather), không theo trời thật; `None`: chưa biết.
    pub weather: Option<Weather>,
    /// (tháng, ngày) âm lịch.
    pub lunar: (i32, i32),
    /// Đột biến đang diễn ra (crate::sim::mutation).
    pub mutation: Option<Mutation>,
    /// Kiểu hồ đang dùng (khoá của `pond::Style`, như "lotus"); `None`: chưa biết.
    pub pond: Option<&'static str>,
    /// Đang xem thử đột biến: cá bốc lúc này là cá câu thử (`Catch::practice`), câu được thì thả lại.
    pub practice: bool,
}

impl Default for Env {
    fn default() -> Self {
        Self { hour: 12.0, weather: None, lunar: (1, 15), mutation: None, pond: None, practice: false }
    }
}

impl Env {
    /// Trời của ao, cho điều kiện `Cond::sky` trong bảng cá.
    pub fn sky(&self) -> Option<Sky> {
        self.weather.map(Weather::sky)
    }

    fn odds(&self) -> Odds {
        Odds {
            time: TimeOfDay::at(self.hour),
            weather: self.weather,
            lunar: self.lunar,
            mutation: self.mutation,
            pond: self.pond,
            practice: self.practice,
        }
    }
}

/// Những gì của `Env` quyết định con nào ra (`roll`), giờ chỉ tính theo lúc trong ngày: đổi thì cá còn bơi lững lờ
/// dưới ao bốc lại (`Session::reroll`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Odds {
    time: TimeOfDay,
    weather: Option<Weather>,
    lunar: (i32, i32),
    mutation: Option<Mutation>,
    pond: Option<&'static str>,
    practice: bool,
}

/// Một điều kiện ra cá: mục nào có thì phải đúng hết.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Cond {
    #[serde(default)]
    pub time: Vec<TimeOfDay>,
    #[serde(default)]
    pub sky: Vec<Sky>,
    /// [[tháng, ngày] từ, [tháng, ngày] tới] âm lịch, tính cả hai đầu.
    pub lunar: Option<[[i32; 2]; 2]>,
    /// Đột biến của ao (một trong các kiểu này).
    #[serde(default)]
    pub mutation: Vec<Mutation>,
    /// Kiểu hồ đang dùng (một trong các kiểu này).
    #[serde(default)]
    pub pond: Vec<String>,
}

impl Cond {
    pub fn holds(&self, env: &Env) -> bool {
        let time = self.time.is_empty() || self.time.contains(&TimeOfDay::at(env.hour));
        let sky = self.sky.is_empty() || env.sky().is_some_and(|s| self.sky.contains(&s));
        let lunar = self.lunar.is_none_or(|[[m1, d1], [m2, d2]]| {
            let at = env.lunar.0 * 100 + env.lunar.1;
            let (from, to) = (m1 * 100 + d1, m2 * 100 + d2);
            if from <= to { at >= from && at <= to } else { at >= from || at <= to }
        });
        let mutation = self.mutation.is_empty() || env.mutation.is_some_and(|m| self.mutation.contains(&m));
        let pond = self.pond.is_empty() || env.pond.is_some_and(|p| self.pond.iter().any(|q| q == p));
        time && sky && lunar && mutation && pond
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Species {
    pub id: String,
    pub tier: Tier,
    /// Cỡ nhỏ nhất, lớn nhất (cm); rác không có.
    pub size: Option<[f64; 2]>,
    /// Chỉ ra khi đúng điều kiện này.
    pub only: Option<Cond>,
    /// Mỗi điều kiện đúng thì dễ ra gấp `Rates::boost` lần.
    #[serde(default)]
    pub more: Vec<Cond>,
    /// Hình pixel: mỗi chữ một ô, chấm là trong suốt; màu từng chữ ở `palette` ("#rrggbb").
    #[serde(default)]
    pub rows: Vec<String>,
    /// Hình mịn gấp đôi điểm ảnh, vẽ cùng cỡ với `rows` (mỗi ô nửa cỡ): cùng dáng, cạnh chéo mượt, chi tiết mịn hơn.
    /// Rác không có.
    #[serde(default)]
    pub fine: Vec<String>,
    #[serde(default)]
    pub palette: BTreeMap<String, String>,
}

/// Màu độ hiếm hiện sau con cá (lúc kéo lên, trong sổ, trong giỏ): thường trắng, hiếm xanh lá, sử thi xanh dương,
/// huyền thoại tím, cá kỳ ảo (chỉ ra lúc ao có đột biến) bảy sắc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rarity {
    White,
    Green,
    Blue,
    Purple,
    Rainbow,
}

impl Species {
    pub fn rarity(&self) -> Rarity {
        if self.only.as_ref().is_some_and(|c| !c.mutation.is_empty()) {
            return Rarity::Rainbow;
        }
        match self.tier {
            Tier::Common | Tier::Junk => Rarity::White,
            Tier::Rare => Rarity::Green,
            Tier::Epic => Rarity::Blue,
            Tier::Legend => Rarity::Purple,
        }
    }

    /// Bảng màu để vẽ con `variant`: biến thể thì đổi màu theo dải màu của nó (`recolor`).
    pub fn colors(&self, variant: Option<Variant>) -> Cow<'_, BTreeMap<String, String>> {
        let Some(v) = variant else {
            return Cow::Borrowed(&self.palette);
        };
        let rates = &TABLE.rates;
        match rates.ramps.get(v.key()) {
            Some(ramp) => Cow::Owned(recolor(&self.palette, ramp, rates.eyes.get(v.key()).map(String::as_str))),
            None => Cow::Borrowed(&self.palette),
        }
    }
}

fn rgb(hex: &str) -> [f64; 3] {
    let at = |i: usize| f64::from(u8::from_str_radix(hex.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0));
    [at(1), at(3), at(5)]
}

fn hex(c: [f64; 3]) -> String {
    let [r, g, b] = c.map(|x| x.clamp(0.0, 255.0).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn mix(a: &str, b: &str, t: f64) -> String {
    let (a, b) = (rgb(a), rgb(b));
    hex([0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t))
}

fn luma(c: &str) -> f64 {
    let [r, g, b] = rgb(c);
    (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0
}

/// Đổi mọi màu theo độ sáng sang dải `ramp` [tối, giữa, sáng], giữ lòng trắng mắt (`W`) và mắt (`E`, trừ khi có
/// `eye`). Giống hệt `variant` trong scripts/fish/draw.mjs và `variantPalette` trong packages/core/src/fish.ts.
pub fn recolor(palette: &BTreeMap<String, String>, ramp: &[String; 3], eye: Option<&str>) -> BTreeMap<String, String> {
    let lumas: Vec<f64> = palette.iter().filter(|(k, _)| *k != "E" && *k != "W").map(|(_, c)| luma(c)).collect();
    let lo = lumas.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = lumas.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let [dark, mid, light] = ramp;
    (palette.iter())
        .map(|(k, c)| {
            let out = match k.as_str() {
                "W" => c.clone(),
                "E" => eye.map_or_else(|| c.clone(), str::to_owned),
                _ => {
                    let t = if hi > lo { (luma(c) - lo) / (hi - lo) } else { 0.5 };
                    if t < 0.5 { mix(dark, mid, t * 2.0) } else { mix(mid, light, (t - 0.5) * 2.0) }
                }
            };
            (k.clone(), out)
        })
        .collect()
}

#[derive(Debug, Clone, Deserialize)]
pub struct TierWeights {
    pub common: f64,
    pub rare: f64,
    pub epic: f64,
    pub legend: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VariantRates {
    /// Bạch tạng, vàng kim: chỉ khi trời ao không hợp biến thể thời tiết nào (trừ vàng kim lúc mưa vàng).
    pub albino: f64,
    pub gold: f64,
    /// Trời ao đang hợp biến thể thời tiết (`weather_variants`) thì mỗi con có chừng này phần là biến thể thời tiết,
    /// các kiểu đang hợp ngang nhau.
    pub weather: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Rates {
    /// Xác suất mỗi lần cá cắn là rác.
    pub junk: f64,
    pub tiers: TierWeights,
    pub boost: f64,
    pub variants: VariantRates,
    /// Dải màu [tối, giữa, sáng] của từng biến thể (theo `Variant::key`).
    pub ramps: BTreeMap<String, [String; 3]>,
    /// Màu mắt riêng của biến thể (cá bạch tạng mắt đỏ); không có thì giữ mắt.
    #[serde(default)]
    pub eyes: BTreeMap<String, String>,
    /// Cỡ từ chừng này phần của khoảng cỡ trở lên là cỡ khủng.
    pub record: f64,
}

#[derive(Debug, Clone)]
pub struct Table {
    pub rates: Rates,
    pub fish: Vec<Species>,
}

/// Các nhóm loài, đúng thứ tự `GROUPS` trong scripts/fish.mjs (thứ tự trong sổ cá).
const GROUPS: [(&str, &str); 7] = [
    ("common", include_str!("../../../packages/core/src/fish/common.json")),
    ("rare", include_str!("../../../packages/core/src/fish/rare.json")),
    ("epic", include_str!("../../../packages/core/src/fish/epic.json")),
    ("legend", include_str!("../../../packages/core/src/fish/legend.json")),
    ("seasons", include_str!("../../../packages/core/src/fish/seasons.json")),
    ("ponds", include_str!("../../../packages/core/src/fish/ponds.json")),
    ("junk", include_str!("../../../packages/core/src/fish/junk.json")),
];

pub static TABLE: LazyLock<Table> = LazyLock::new(|| Table {
    rates: serde_json::from_str(include_str!("../../../packages/core/src/fish/rates.json")).expect("fish/rates.json hỏng"),
    fish: GROUPS
        .iter()
        .flat_map(|(name, json)| {
            serde_json::from_str::<Vec<Species>>(json).unwrap_or_else(|e| panic!("fish/{name}.json hỏng: {e}"))
        })
        .collect(),
});

/// Biến thể màu của một con: biến thể thời tiết khi trời ao hợp (`weather_variants`), không thì vàng, bạch tạng. Mỗi
/// con nhiều nhất một biến thể.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Variant {
    Albino,
    Gold,
    /// Đêm trời quang.
    Moon,
    Snow,
    /// Đột biến cực quang.
    Aurora,
    /// Trời giông.
    Thunder,
    /// Nắng nóng.
    Heat,
    /// Trời sương mù hay đột biến sương tím.
    Fog,
    /// Gió mạnh.
    Wind,
}

impl Variant {
    pub const ALL: [Self; 9] =
        [Self::Albino, Self::Gold, Self::Moon, Self::Snow, Self::Aurora, Self::Thunder, Self::Heat, Self::Fog, Self::Wind];

    /// Tên như trong bảng cá và file chữ ("moon").
    pub fn key(self) -> &'static str {
        match self {
            Self::Albino => "albino",
            Self::Gold => "gold",
            Self::Moon => "moon",
            Self::Snow => "snow",
            Self::Aurora => "aurora",
            Self::Thunder => "thunder",
            Self::Heat => "heat",
            Self::Fog => "fog",
            Self::Wind => "wind",
        }
    }
}

/// Biến thể cá của trời ao `weather` (lúc `hour`): ánh trăng khi đêm trời quang, tuyết, sấm sét khi giông, nắng
/// nóng, sương mù, gió mạnh; trời yên thì không có.
pub fn weather_variant(weather: Weather, hour: f64) -> Option<Variant> {
    match weather {
        Weather::Clear if TimeOfDay::at(hour) == TimeOfDay::Night => Some(Variant::Moon),
        Weather::Snow => Some(Variant::Snow),
        Weather::Storm => Some(Variant::Thunder),
        Weather::Heat => Some(Variant::Heat),
        Weather::Fog => Some(Variant::Fog),
        Weather::Wind => Some(Variant::Wind),
        _ => None,
    }
}

/// Các biến thể thời tiết hợp với lúc này (`env`): theo trời ao (`weather_variant`), thêm cực quang, sương mù lúc ao
/// có đột biến cực quang, sương tím.
pub fn weather_variants(env: &Env) -> Vec<Variant> {
    let mut out: Vec<Variant> = env.weather.and_then(|w| weather_variant(w, env.hour)).into_iter().collect();
    let spell = match env.mutation {
        Some(Mutation::Aurora) => Some(Variant::Aurora),
        Some(Mutation::Mist) => Some(Variant::Fog),
        _ => None,
    };
    if let Some(v) = spell.filter(|v| !out.contains(v)) {
        out.push(v);
    }
    out
}

/// Lúc mưa vàng, biến thể vàng kim dễ ra gấp chừng này lần.
pub const GOLD_BOOST: f64 = 5.0;

/// Ao đang có đột biến: mỗi lần cá cắn có chừng này phần ra cá đột biến (nhãn bảy sắc), để cá bảy sắc ra ngang cá tím
/// (huyền thoại) lúc đó, không hơn: phần cá tím trong lúc thường là `L`, lúc có đột biến còn `(1 − p)·L`, nên
/// `p = L / (1 + L)`.
pub fn mutation_odds(rates: &Rates) -> f64 {
    let t = &rates.tiers;
    let legend = (1.0 - rates.junk) * t.legend / (t.common + t.rare + t.epic + t.legend);
    legend / (1.0 + legend)
}

/// Một con câu được.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Catch {
    /// Chỗ trong `Table::fish`.
    pub species: usize,
    /// Cỡ (cm, số nguyên); rác không có.
    pub size: Option<f64>,
    pub variant: Option<Variant>,
    /// Cỡ khủng.
    pub record: bool,
    /// Bốc lúc đang xem thử đột biến (`Env::practice`): câu được thì thả lại, không vào giỏ.
    pub practice: bool,
}

impl Catch {
    /// Cỡ bóng dưới nước, 1–7 (`SHADOW_CUTS`).
    pub fn shadow(&self) -> u8 {
        match self.size {
            Some(cm) => 1 + SHADOW_CUTS.iter().filter(|c| cm >= **c).count() as u8,
            None => JUNK_SHADOW,
        }
    }

    /// Bề dài bóng (px): theo cỡ bóng, rồi theo cm trong cỡ đó (thang log, như các mốc). Con dài hơn luôn có bóng
    /// dài hơn hoặc bằng.
    pub fn shadow_length(&self) -> f64 {
        let i = usize::from(self.shadow() - 1);
        let Some(cm) = self.size else {
            return SHADOW_LENGTH[i];
        };
        let lo = if i == 0 { SHADOW_MIN_CM } else { SHADOW_CUTS[i - 1] };
        let hi = SHADOW_CUTS.get(i).copied().unwrap_or(SHADOW_MAX_CM);
        let next = SHADOW_LENGTH.get(i + 1).copied().unwrap_or(SHADOW_MAX_LENGTH);
        let k = ((cm.clamp(lo, hi) / lo).ln() / (hi / lo).ln()).clamp(0.0, 1.0);
        SHADOW_LENGTH[i] + (next - SHADOW_LENGTH[i]) * k
    }

    /// Con to: cắn câu xong phải kéo co.
    pub fn big(&self) -> bool {
        self.shadow() >= FIGHT_SHADOW
    }
}

/// Chọn một con theo `env`: rác hay không, rồi hạng, rồi loài trong hạng, cỡ, biến thể màu.
pub fn roll(table: &Table, env: &Env, rng: &mut Rng) -> Catch {
    let rates = &table.rates;
    let w = &rates.tiers;
    let tier_weight = |t: Tier| match t {
        Tier::Common => w.common,
        Tier::Rare => w.rare,
        Tier::Epic => w.epic,
        Tier::Legend => w.legend,
        Tier::Junk => 0.0,
    };
    let spell = |s: &&Species| s.only.as_ref().is_some_and(|c| !c.mutation.is_empty());
    // Ao có đột biến: trúng `mutation_odds` thì ra một loài của đột biến đó.
    if env.mutation.is_some() {
        if rng.chance(mutation_odds(rates)) {
            let (ids, weights): (Vec<usize>, Vec<f64>) = (table.fish.iter().enumerate())
                .filter(|(_, s)| spell(s) && s.only.as_ref().is_some_and(|c| c.holds(env)))
                .map(|(i, s)| (i, tier_weight(s.tier)))
                .unzip();
            if !ids.is_empty() {
                return finish(table, env, ids[weighted(&weights, rng)], rng);
            }
        }
    }
    let tier = if rng.chance(rates.junk) {
        Tier::Junk
    } else {
        let tiers = [Tier::Common, Tier::Rare, Tier::Epic, Tier::Legend].map(|t| (t, tier_weight(t)));
        tiers[weighted(&tiers.map(|(_, w)| w), rng)].0
    };
    // Hạng đó lúc này không có loài nào (cá theo mùa): lùi xuống hạng thấp hơn.
    let order = [Tier::Junk, Tier::Legend, Tier::Epic, Tier::Rare, Tier::Common];
    let start = order.iter().position(|t| *t == tier).unwrap_or(0);
    let mut species = 0;
    for t in &order[start..] {
        let (ids, weights): (Vec<usize>, Vec<f64>) = (table.fish.iter().enumerate())
            .filter(|(_, s)| s.tier == *t && !spell(s) && s.only.as_ref().is_none_or(|c| c.holds(env)))
            .map(|(i, s)| (i, rates.boost.powi(s.more.iter().filter(|c| c.holds(env)).count() as i32)))
            .unzip();
        if !ids.is_empty() {
            species = ids[weighted(&weights, rng)];
            break;
        }
    }
    finish(table, env, species, rng)
}

/// Loài `species` đã chọn: bốc cỡ (con nhỏ hay gặp hơn), cỡ khủng, biến thể màu.
fn finish(table: &Table, env: &Env, species: usize, rng: &mut Rng) -> Catch {
    let rates = &table.rates;
    let s = &table.fish[species];
    // Con nhỏ hay gặp hơn con to: bình phương số ngẫu nhiên.
    let (size, record) = match s.size {
        Some([lo, hi]) => {
            let size = (lo + (hi - lo) * rng.next().powi(2)).round();
            (Some(size), size >= lo + (hi - lo) * rates.record)
        }
        None => (None, false),
    };
    let variant = if s.tier == Tier::Junk {
        None
    } else {
        // Trời ao hợp biến thể thời tiết nào thì có `weather` phần là một trong số đó (ngang nhau), không ra bạch tạng,
        // vàng kim; trời yên thì chỉ có vàng kim, bạch tạng. Mưa vàng: vàng kim gấp `GOLD_BOOST` lần, trời nào cũng có.
        let r = rng.next();
        let v = &rates.variants;
        let fits = weather_variants(env);
        let calm = fits.is_empty();
        let gold = match env.mutation {
            Some(Mutation::Gold) => v.gold * GOLD_BOOST,
            _ if calm => v.gold,
            _ => 0.0,
        };
        let albino = if calm { v.albino } else { 0.0 };
        if r < gold {
            Some(Variant::Gold)
        } else if r < gold + albino {
            Some(Variant::Albino)
        } else {
            (!calm && rng.chance(v.weather)).then(|| fits[rng.index(fits.len())])
        }
    };
    Catch { species, size, variant, record, practice: env.practice }
}

fn weighted(weights: &[f64], rng: &mut Rng) -> usize {
    let total: f64 = weights.iter().sum();
    let mut r = rng.next() * total;
    for (i, w) in weights.iter().enumerate() {
        if r < *w {
            return i;
        }
        r -= w;
    }
    weights.len() - 1
}

/// Mặt nước của ao (px của overlay): mép trái, phải, mặt nước, đáy (mặt đất). `scale`: cỡ cả góc câu so với cỡ gốc,
/// theo cỡ pet trong Cài đặt (pet 200% thì ao, cần, bóng cá to gấp đôi; các hằng px ở đây là cỡ gốc).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pond {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub floor: f64,
    pub scale: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Swim {
    /// Bơi lững lờ qua lại.
    Roam,
    /// Bơi lại phao.
    Approach,
    /// Đang ở phao (rỉa, cắn).
    Hooked,
    /// Bỏ chạy ra khỏi ao rồi biến mất.
    Flee,
}

/// Một con cá trong ao; con gì đã định sẵn lúc ra ao. Bóng chỉ hiện lúc nó bơi lại phao, nhìn cỡ bóng là biết con to
/// hay nhỏ.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FishShadow {
    pub x: f64,
    /// Độ sâu, 0 là mặt nước, 1 là đáy ao.
    pub depth: f64,
    pub dir: f64,
    pub speed: f64,
    pub swim: Swim,
    pub catch: Catch,
    pub length: f64,
    /// Mờ dần lúc bỏ chạy, hiện dần lúc mới ra (0–1).
    pub alpha: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Phase {
    /// Pet đang đi ra chỗ câu: ao, cần câu đã hiện dần, chưa thả câu.
    Travel,
    /// Quăng câu, phao đang bay ra.
    Cast,
    /// Phao nằm yên chờ cá.
    Wait { until: f64 },
    /// Cá rỉa phao, còn `left` lần nữa, lần tới sau `next` giây (tính trong phase).
    Nibble { left: u32, next: f64 },
    /// Cá cắn câu, phao chìm.
    Bite,
    /// Kéo co với con to (`Session::fight`).
    Fight,
    /// Giật cần; `catch`: con đang bị kéo lên, `None` là xổng.
    Reel { catch: Option<Catch> },
    Show(Catch),
    Miss,
    /// Hết buổi: mờ dần rồi thôi.
    End,
}

/// Kéo co với con cá to: bấm liên tục cho hết sức cá; lúc cá vùng thì bấm ít ăn thua, thôi bấm thì cá hồi sức.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fight {
    /// Sức cá còn lại (0–1); hết thì cá bị kéo lên.
    pub hp: f64,
    /// Mỗi lần bấm bớt chừng này sức.
    hit: f64,
    /// Cá vùng tới lúc này (giây tính trong phase); lần vùng sau bắt đầu lúc `next`.
    pub thrash: f64,
    next: f64,
    /// Số giây từ lần bấm cuối.
    pub idle: f64,
    /// Lúc bấm gần nhất (giây tính trong phase), cho cần giật một cái.
    pub tug: f64,
    /// Chỗ phao lúc cá mới cắn.
    from: f64,
    /// Pet tự kéo: lần giật sau lúc này (giây tính trong phase); `None` là người dùng kéo.
    auto: Option<f64>,
}

impl Fight {
    pub fn thrashing(&self, time: f64) -> bool {
        time < self.thrash
    }
}

/// Chuyện xảy ra trong buổi câu, app đọc để cho pet nói, lưu sổ cá.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FishEvent {
    /// Pet bắt đầu đi ra chỗ câu; `called`: người dùng gọi (khay), pet đã nói rồi.
    Start { uid: u32, called: bool },
    /// Cá cắn câu; `big`: con to, phải kéo co.
    Bite { uid: u32, big: bool },
    /// Bắt đầu kéo co; `auto`: pet tự kéo (người dùng không bấm kịp).
    Fight { uid: u32, auto: bool },
    /// Đứt dây lúc kéo co.
    Snapped { uid: u32 },
    Caught { uid: u32, catch: Catch },
    Missed { uid: u32 },
    /// Bấm vào pet lúc chưa có cá cắn: cá sợ bỏ chạy.
    Shoo { uid: u32 },
    End { uid: u32 },
}

#[derive(Debug, Clone)]
pub struct Session {
    /// Pet đang câu.
    pub uid: u32,
    /// Chỗ pet ngồi (điểm chân).
    pub spot: f64,
    pub pond: Pond,
    pub phase: Phase,
    /// Số giây đã ở phase hiện tại.
    pub time: f64,
    /// Còn câu chừng này giây (lượt đang dở thì câu nốt).
    pub left: f64,
    pub bobber: f64,
    pub shadows: Vec<FishShadow>,
    /// Độ hiện của cầu, ao, cần (0–1).
    pub fade: f64,
    next_spawn: f64,
    /// Thả câu vào chỗ này ở lượt sau (người dùng bấm vào ao).
    aim: Option<f64>,
    /// Đang kéo co (`Phase::Fight`).
    pub fight: Option<Fight>,
    /// Cá dưới ao bốc theo lúc này; `step` thấy `Env` đổi khác thì bốc lại.
    odds: Odds,
}

impl Session {
    pub fn new(uid: u32, spot: f64, pond: Pond, rng: &mut Rng, env: &Env) -> Self {
        let left = rng.range(SESSION_TIME.0, SESSION_TIME.1);
        let mut session = Self {
            uid,
            spot,
            pond,
            phase: Phase::Travel,
            time: 0.0,
            left,
            bobber: (pond.left + pond.right) / 2.0,
            shadows: Vec::new(),
            fade: 0.0,
            next_spawn: rng.range(SPAWN_GAP.0, SPAWN_GAP.1),
            aim: None,
            fight: None,
            odds: env.odds(),
        };
        for _ in 0..2 {
            session.spawn(rng, env);
        }
        session
    }

    /// Ao chỉ để ngắm (Xem thử kiểu cần, kiểu hồ trong Cài đặt): không pet, không cá, phao nằm yên giữa ao. `step` thì
    /// chỉ hiện dần, không bao giờ có cá cắn; `stop` thì mờ dần rồi `done`.
    pub fn showcase(spot: f64, pond: Pond) -> Self {
        Self {
            uid: 0,
            spot,
            pond,
            phase: Phase::Wait { until: f64::INFINITY },
            time: 0.0,
            left: 0.0,
            bobber: (pond.left + pond.right) / 2.0,
            shadows: Vec::new(),
            fade: 0.0,
            next_spawn: f64::INFINITY,
            aim: None,
            fight: None,
            odds: Env::default().odds(),
        }
    }

    pub fn resume_showcase(&mut self) {
        if self.phase == Phase::End {
            self.go(Phase::Wait { until: f64::INFINITY });
        }
    }

    /// Pet đã ngồi vào chỗ: bắt đầu câu, đếm giờ của buổi câu từ lúc này.
    pub fn begin(&mut self, rng: &mut Rng) {
        if self.phase == Phase::Travel {
            self.left = rng.range(SESSION_TIME.0, SESSION_TIME.1);
            self.cast(rng);
        }
    }

    /// Hết hẳn: đã mờ hết sau `End`.
    pub fn done(&self) -> bool {
        self.phase == Phase::End && self.fade <= 0.0
    }

    /// Đang có cá cắn câu.
    pub fn biting(&self) -> bool {
        self.phase == Phase::Bite
    }

    /// Đang kéo co.
    pub fn fighting(&self) -> bool {
        self.phase == Phase::Fight
    }

    fn go(&mut self, phase: Phase) {
        self.phase = phase;
        self.time = 0.0;
        if phase != Phase::Fight {
            self.fight = None;
        }
    }

    /// Con đang cắn câu (hay đang bơi lại).
    pub fn hooked_catch(&self) -> Option<Catch> {
        self.hooked().map(|i| self.shadows[i].catch)
    }

    /// Bắt đầu kéo co với con đang cắn câu; `auto`: pet tự kéo.
    fn start_fight(&mut self, auto: bool, rng: &mut Rng, events: &mut Vec<FishEvent>) {
        let Some(catch) = self.hooked_catch() else {
            return self.reel(false);
        };
        let clicks = FIGHT_CLICKS[usize::from(catch.shadow() > FIGHT_SHADOW)]
            + if TABLE.fish[catch.species].tier == Tier::Legend { FIGHT_LEGEND } else { 0.0 };
        self.go(Phase::Fight);
        // Vừa vào là cá vùng luôn một cái cho biết.
        let thrash = rng.range(THRASH_TIME.0, THRASH_TIME.1);
        self.fight = Some(Fight {
            hp: 1.0,
            hit: 1.0 / clicks,
            thrash,
            next: thrash + rng.range(THRASH_GAP.0, THRASH_GAP.1),
            idle: 0.0,
            tug: -1.0,
            from: self.bobber,
            auto: auto.then(|| rng.range(AUTO_TUG.0, AUTO_TUG.1)),
        });
        events.push(FishEvent::Fight { uid: self.uid, auto });
    }

    /// Một lần giật lúc kéo co (người dùng bấm hay pet tự giật). Cá đang vùng thì kéo được ít, có khi đứt dây.
    fn tug(&mut self, rng: &mut Rng, events: &mut Vec<FishEvent>) {
        let time = self.time;
        let Some(f) = self.fight.as_mut() else {
            return;
        };
        let thrashing = f.thrashing(time);
        f.hp -= f.hit * if thrashing { THRASH_GRIP } else { 1.0 };
        f.idle = 0.0;
        f.tug = time;
        if thrashing && rng.chance(SNAP_CHANCE) {
            self.scare();
            events.push(FishEvent::Snapped { uid: self.uid });
            self.go(Phase::Miss);
        } else if f.hp <= 1e-9 {
            self.reel(true);
        }
    }

    /// Giật cần: được thì con cá rời ao ngay (bóng mất, cá treo ở đầu dây), xổng thì bóng bỏ chạy.
    fn reel(&mut self, caught: bool) {
        let catch = match self.hooked() {
            Some(i) if caught => Some(self.shadows.remove(i).catch),
            _ => {
                self.scare();
                None
            }
        };
        self.go(Phase::Reel { catch });
    }

    fn cast(&mut self, rng: &mut Rng) {
        let margin = BOBBER_MARGIN * self.pond.scale;
        // Ao hẹp hơn hai lề (màn hình quá hẹp so với cỡ pet): phao ở lề trái, không để `clamp` panic.
        let lo = self.pond.left + margin;
        let hi = (self.pond.right - margin).max(lo);
        self.bobber = match self.aim.take() {
            Some(x) => x.clamp(lo, hi),
            None => rng.range(lo, hi),
        };
        self.go(Phase::Cast);
    }

    fn spawn(&mut self, rng: &mut Rng, env: &Env) {
        let catch = roll(&TABLE, env, rng);
        let length = catch.shadow_length() * self.pond.scale;
        let half = length / 2.0;
        let x = rng.range(self.pond.left + half, (self.pond.right - half).max(self.pond.left + half));
        let dir = if rng.chance(0.5) { 1.0 } else { -1.0 };
        self.shadows.push(FishShadow {
            x,
            depth: rng.range(0.35, 0.8),
            dir,
            speed: rng.range(SWIM_SPEED.0, SWIM_SPEED.1) * self.pond.scale,
            swim: Swim::Roam,
            catch,
            length,
            alpha: 0.0,
        });
    }

    /// Trời, lúc trong ngày, đột biến, kiểu hồ vừa đổi (hay bắt đầu, hết xem thử đột biến): cá còn bơi lững lờ bốc lại
    /// theo lúc này, cho khớp lịch trong Cài đặt ngay từ mốc đổi. Bóng của chúng chưa hiện nên đổi con không thấy giật.
    /// Con đang bơi lại phao, đang cắn câu thì giữ nguyên.
    fn reroll(&mut self, rng: &mut Rng, env: &Env) {
        let pond = self.pond;
        for s in self.shadows.iter_mut().filter(|s| s.swim == Swim::Roam) {
            s.catch = roll(&TABLE, env, rng);
            s.length = s.catch.shadow_length() * pond.scale;
            let half = s.length / 2.0;
            s.x = s.x.clamp(pond.left + half, (pond.right - half).max(pond.left + half));
        }
    }

    fn hooked(&self) -> Option<usize> {
        self.shadows.iter().position(|s| matches!(s.swim, Swim::Approach | Swim::Hooked))
    }

    /// Bóng đang bơi lại hoặc đang ở phao bỏ chạy.
    fn scare(&mut self) {
        if let Some(i) = self.hooked() {
            let s = &mut self.shadows[i];
            s.swim = Swim::Flee;
            s.dir = if s.x - self.pond.left < self.pond.right - s.x { -1.0 } else { 1.0 };
        }
    }

    /// Người dùng bấm vào pet đang câu: cá đang cắn thì giật được chắc, cá đang bơi lại hay đang rỉa thì sợ bỏ chạy.
    /// Trả về `false` nếu không có gì để làm (pet phản ứng như bị chọc).
    pub fn click(&mut self, rng: &mut Rng, events: &mut Vec<FishEvent>) -> bool {
        match self.phase {
            Phase::Bite if self.hooked_catch().is_some_and(|c| c.big()) => {
                self.start_fight(false, rng, events);
                true
            }
            Phase::Bite => {
                self.reel(true);
                true
            }
            Phase::Fight => {
                self.tug(rng, events);
                true
            }
            Phase::Wait { .. } | Phase::Nibble { .. } if self.hooked().is_some() => {
                self.scare();
                self.go(Phase::Wait { until: rng.range(WAIT_TIME.0, WAIT_TIME.1) });
                events.push(FishEvent::Shoo { uid: self.uid });
                true
            }
            _ => false,
        }
    }

    /// Người dùng bấm vào ao ở `x`. Đang kéo co hay cá đang cắn: như bấm vào pet. Không thì thả câu vào đó: đang chờ
    /// mà chưa có cá bơi lại thì quăng lại ngay, không thì để lượt sau.
    pub fn press_pond(&mut self, x: f64, rng: &mut Rng, events: &mut Vec<FishEvent>) {
        if matches!(self.phase, Phase::Fight | Phase::Bite) {
            self.click(rng, events);
            return;
        }
        self.aim = Some(x);
        if matches!(self.phase, Phase::Wait { .. }) && self.hooked().is_none() {
            self.cast(rng);
        }
    }

    /// Mặt đất đổi (taskbar tự ẩn trồi lên, thụt xuống, đổi DPI) hay đổi cỡ pet: dời ao, phao, bóng cá theo chỗ mới.
    /// Đổi cỡ thì phao, bóng cá giữ chỗ tương đối trên ao, bóng to nhỏ và bơi nhanh chậm theo.
    pub fn relayout(&mut self, spot: f64, pond: Pond) {
        let (old, k) = (self.pond, pond.scale / self.pond.scale);
        let map = |x: f64| pond.left + (x - old.left) * k;
        self.spot = spot;
        self.pond = pond;
        self.bobber = map(self.bobber);
        if let Some(x) = self.aim.as_mut() {
            *x = map(*x);
        }
        if let Some(f) = self.fight.as_mut() {
            f.from = map(f.from);
        }
        for s in &mut self.shadows {
            s.x = map(s.x);
            s.length *= k;
            s.speed *= k;
        }
    }

    /// Kết thúc sớm (pet bị kéo đi, tắt câu cá): mờ dần.
    pub fn stop(&mut self) {
        if self.phase != Phase::End {
            self.scare();
            self.go(Phase::End);
        }
    }

    /// Cho mẻ vừa câu lên bờ rồi kết thúc buổi câu.
    pub fn finish_catch(&mut self) {
        self.left = 0.0;
    }

    /// Có con đang cắn câu, đang kéo co, đang được kéo lên hay đang khoe: con đó đã bốc xong, chưa nên thay cá dưới ao.
    pub fn fish_on_line(&self) -> bool {
        matches!(self.phase, Phase::Bite | Phase::Fight | Phase::Reel { .. } | Phase::Show(_))
    }

    /// Thay cá đang ở dưới ao và thả lại cần theo kiểu hồ vừa được dùng. Đang có con mắc câu (`fish_on_line`) thì để
    /// pet kéo nốt con đó: cá còn bơi lững lờ bốc lại theo hồ mới ở `step`, lượt sau thả câu ở hồ mới.
    pub fn change_pond(&mut self, rng: &mut Rng, env: &Env) {
        if self.phase == Phase::End || self.fish_on_line() {
            return;
        }
        self.odds = env.odds();
        self.shadows.clear();
        self.spawn(rng, env);
        self.spawn(rng, env);
        if !matches!(self.phase, Phase::Travel | Phase::Show(_)) {
            self.cast(rng);
        }
    }

    pub fn step(&mut self, dt: f64, rng: &mut Rng, env: &Env, events: &mut Vec<FishEvent>) {
        let odds = env.odds();
        if odds != self.odds {
            self.odds = odds;
            self.reroll(rng, env);
        }
        self.time += dt;
        self.left -= dt;
        self.fade = if self.phase == Phase::End {
            (self.fade - dt / FADE_TIME).max(0.0)
        } else {
            (self.fade + dt / FADE_TIME).min(1.0)
        };
        self.swim(dt, rng, env);
        let uid = self.uid;
        match self.phase {
            Phase::Cast if self.time >= CAST_TIME => self.go(Phase::Wait { until: rng.range(WAIT_TIME.0, WAIT_TIME.1) }),
            Phase::Wait { until } if self.time >= until && self.hooked().is_none() => {
                // Con gần phao nhất bơi lại; bóng nó hiện dần lên lúc bơi lại.
                let bobber = self.bobber;
                let near = (self.shadows.iter().enumerate())
                    .filter(|(_, s)| s.swim == Swim::Roam)
                    .min_by(|a, b| (a.1.x - bobber).abs().total_cmp(&(b.1.x - bobber).abs()))
                    .map(|(i, _)| i);
                match near {
                    // Con cá hiện ra gần phao (chừng `APPROACH_FROM` px) rồi mới bơi lại, ngoi dần lên sát mặt nước.
                    Some(i) => {
                        let pond = self.pond;
                        let s = &mut self.shadows[i];
                        let half = s.length / 2.0;
                        let gap = rng.range(APPROACH_FROM.0, APPROACH_FROM.1) * pond.scale + half;
                        let room_left = bobber - gap - half >= pond.left;
                        let room_right = bobber + gap + half <= pond.right;
                        let from_left = if room_left && room_right { rng.chance(0.5) } else { room_left };
                        s.x = (if from_left { bobber - gap } else { bobber + gap })
                            .clamp(pond.left + half, (pond.right - half).max(pond.left + half));
                        s.alpha = 0.0;
                        s.swim = Swim::Approach;
                    }
                    // Chưa có con nào: chờ thêm chút.
                    None => self.go(Phase::Wait { until: 1.0 }),
                }
            }
            Phase::Wait { .. } => {
                if self.hooked().is_some_and(|i| self.shadows[i].swim == Swim::Hooked) {
                    let left = NIBBLES.0 + rng.index((NIBBLES.1 - NIBBLES.0 + 1) as usize) as u32;
                    self.go(Phase::Nibble { left, next: rng.range(NIBBLE_GAP.0, NIBBLE_GAP.1) });
                }
            }
            Phase::Nibble { left, next } if self.time >= next => {
                if left <= 1 {
                    let big = self.hooked_catch().is_some_and(|c| c.big());
                    self.go(Phase::Bite);
                    events.push(FishEvent::Bite { uid, big });
                } else {
                    self.phase = Phase::Nibble { left: left - 1, next: next + rng.range(NIBBLE_GAP.0, NIBBLE_GAP.1) };
                }
            }
            // Không ai bấm: bốc số 0–100, quá `AUTO_YANK` thì pet tự giật (con to thì tự kéo co), không thì cá xổng.
            Phase::Bite if self.time >= BITE_WINDOW => {
                if rng.range(0.0, 100.0) <= AUTO_YANK {
                    self.reel(false);
                } else if self.hooked_catch().is_some_and(|c| c.big()) {
                    self.start_fight(true, rng, events);
                } else {
                    self.reel(true);
                }
            }
            Phase::Fight => self.step_fight(dt, rng, events),
            Phase::Reel { catch } if self.time >= REEL_TIME => match catch {
                Some(catch) => {
                    events.push(FishEvent::Caught { uid, catch });
                    self.go(Phase::Show(catch));
                }
                None => {
                    events.push(FishEvent::Missed { uid });
                    self.go(Phase::Miss);
                }
            },
            Phase::Show(_) if self.time >= SHOW_TIME => self.next(rng),
            Phase::Miss if self.time >= MISS_TIME => self.next(rng),
            _ => {}
        }
    }

    /// Một bước kéo co: cá vùng theo nhịp, thôi bấm thì cá hồi sức, thôi hẳn thì cá thoát; phao bị kéo dần về bờ.
    fn step_fight(&mut self, dt: f64, rng: &mut Rng, events: &mut Vec<FishEvent>) {
        let time = self.time;
        let shore = self.pond.left + BOBBER_MARGIN * self.pond.scale;
        let Some(f) = self.fight.as_mut() else {
            return self.reel(false);
        };
        // Pet tự kéo: giật đều tay; cá đang vùng thì nửa số lần chờ, nửa số lần cứ giật (có khi đứt dây).
        if let Some(at) = f.auto.filter(|at| time >= *at) {
            f.auto = Some(at + rng.range(AUTO_TUG.0, AUTO_TUG.1));
            if f.thrashing(time) && rng.chance(AUTO_WAIT) {
                return;
            }
            self.tug(rng, events);
            if self.phase != Phase::Fight {
                return;
            }
        }
        let Some(f) = self.fight.as_mut() else {
            return;
        };
        f.idle += dt;
        if time >= f.next {
            f.thrash = time + rng.range(THRASH_TIME.0, THRASH_TIME.1);
            f.next = f.thrash + rng.range(THRASH_GAP.0, THRASH_GAP.1);
        }
        if f.idle > REST_AFTER {
            f.hp = (f.hp + REGAIN * dt).min(1.0);
        }
        let pulled = f.from + (shore.min(f.from) - f.from) * (1.0 - f.hp) * FIGHT_DRAG;
        // Cá vùng thì phao giật ra xa một chút.
        let jerk = if f.thrashing(time) { (time * 23.0).sin() * 3.0 + 3.0 } else { 0.0 };
        let give_up = f.idle >= FIGHT_GIVE_UP;
        self.bobber = pulled + jerk;
        if give_up {
            self.reel(false);
        }
    }

    /// Lượt sau: còn giờ thì quăng câu lại, hết giờ thì thôi.
    fn next(&mut self, rng: &mut Rng) {
        if self.left > 0.0 {
            self.cast(rng);
        } else {
            self.go(Phase::End);
        }
    }

    fn swim(&mut self, dt: f64, rng: &mut Rng, env: &Env) {
        let pond = self.pond;
        let bobber = self.bobber;
        let resting = matches!(self.phase, Phase::Cast);
        let fighting = self.phase == Phase::Fight;
        for s in &mut self.shadows {
            let half = s.length / 2.0;
            match s.swim {
                // Bóng chỉ hiện lúc cá bơi lại phao: lúc đó mới biết con to hay nhỏ.
                Swim::Roam => {
                    s.alpha = (s.alpha - dt * 1.5).max(0.0);
                    s.x += s.dir * s.speed * dt;
                    if s.x < pond.left + half || s.x > pond.right - half || rng.chance(TURN_RATE * dt) {
                        s.dir = -s.dir;
                        s.x = s.x.clamp(pond.left + half, (pond.right - half).max(pond.left + half));
                    }
                }
                Swim::Approach | Swim::Hooked => s.alpha = (s.alpha + dt * 1.5).min(1.0),
                _ => {}
            }
            match s.swim {
                Swim::Approach if !resting => {
                    s.depth += (HOOK_DEPTH - s.depth) * (dt * 1.2).min(1.0);
                    // Đầu cá chạm phao: giữa bóng lùi nửa thân về phía bơi tới. Quay đầu trước rồi mới tính chỗ tới, kẻo
                    // con đang ở sát phao cứ lắc qua lắc lại quanh phao mãi.
                    s.dir = if bobber >= s.x { 1.0 } else { -1.0 };
                    let target = bobber - s.dir * half;
                    let gap = target - s.x;
                    let step = APPROACH_SPEED * pond.scale * dt;
                    if gap.abs() <= step {
                        s.x = target;
                        s.depth = HOOK_DEPTH;
                        s.swim = Swim::Hooked;
                    } else {
                        s.x += gap.signum() * step;
                    }
                }
                // Đang kéo co: đầu cá ở phao, thân quay ra giữa ao, vùng thì quẫy qua lại.
                Swim::Hooked if fighting => {
                    s.dir = -1.0;
                    s.x = (bobber + half).min(pond.right - half).max(pond.left + half);
                }
                Swim::Flee => {
                    s.x += s.dir * FLEE_SPEED * pond.scale * dt;
                    s.alpha = (s.alpha - dt * 1.5).max(0.0);
                }
                _ => {}
            }
        }
        self.shadows.retain(|s| s.swim != Swim::Flee || s.alpha > 0.0);
        if self.phase == Phase::End {
            return;
        }
        self.next_spawn -= dt;
        if self.next_spawn <= 0.0 {
            self.next_spawn = rng.range(SPAWN_GAP.0, SPAWN_GAP.1);
            if self.shadows.len() < MAX_SHADOWS {
                self.spawn(rng, env);
            }
        }
    }
}

/// Ao và chỗ ngồi cho pet rộng `width` trong vùng `left`–`right`, mặt đất `floor`: góc trái.
/// `scale`: cỡ góc câu (theo cỡ pet).
pub fn layout(left: f64, right: f64, floor: f64, width: f64, scale: f64) -> (f64, Pond) {
    let spot = left + SPOT_MARGIN * scale + width / 2.0;
    let pond_left = spot + width / 2.0 + POND_GAP * scale;
    let right = (pond_left + POND_WIDTH * scale).min(right);
    (spot, Pond { left: pond_left, right, top: floor - POND_DEPTH * scale, floor, scale })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn bien_the_thoi_tiet_chi_ra_khi_dung_troi() {
        let count = |e: &Env| {
            let mut rng = Rng::new(9);
            let mut seen: HashMap<Option<Variant>, usize> = HashMap::new();
            for _ in 0..20_000 {
                *seen.entry(roll(&TABLE, e, &mut rng).variant).or_default() += 1;
            }
            seen
        };
        let share = |seen: &HashMap<Option<Variant>, usize>, v: Variant| *seen.get(&Some(v)).unwrap_or(&0) as f64 / 20_000.0;
        let weather = |v: &Option<Variant>| !matches!(v, None | Some(Variant::Albino | Variant::Gold));
        let plain = |v: &Option<Variant>| matches!(v, Some(Variant::Albino | Variant::Gold));
        // Trời ao yên: chỉ có vàng kim, bạch tạng.
        for w in [None, Some(Weather::Cloudy), Some(Weather::Rain), Some(Weather::Sunny)] {
            let seen = count(&env(12.0, w, (3, 10)));
            assert!(!seen.keys().any(weather), "{w:?}");
            assert!(seen.keys().any(plain), "{w:?}");
        }
        // Trời ao ra biến thể: mỗi kiểu chừng 8% (ngang nhau), không ra kiểu khác, không có vàng kim, bạch tạng.
        for (w, hour, v) in [
            (Weather::Clear, 22.0, Variant::Moon),
            (Weather::Snow, 12.0, Variant::Snow),
            (Weather::Storm, 12.0, Variant::Thunder),
            (Weather::Heat, 12.0, Variant::Heat),
            (Weather::Fog, 22.0, Variant::Fog),
            (Weather::Wind, 12.0, Variant::Wind),
        ] {
            let seen = count(&env(hour, Some(w), (3, 10)));
            let rate = share(&seen, v);
            assert!((rate - TABLE.rates.variants.weather).abs() < 0.015, "{w:?} {rate}");
            assert!(seen.keys().filter(|v| weather(v)).all(|x| *x == Some(v)), "{w:?}");
            assert!(!seen.keys().any(plain), "{w:?}");
        }
        // Đêm trời quang có ánh trăng, ngày quang thì không.
        assert!(!count(&env(12.0, Some(Weather::Clear), (3, 10))).contains_key(&Some(Variant::Moon)));
        // Giông thêm cực quang của ao: hai kiểu ngang nhau, chia nhau phần biến thể thời tiết.
        let both = count(&Env { mutation: Some(Mutation::Aurora), ..env(22.0, Some(Weather::Storm), (3, 10)) });
        let (thunder, aurora) = (share(&both, Variant::Thunder), share(&both, Variant::Aurora));
        assert!((thunder - aurora).abs() < 0.012 && thunder > 0.02, "{thunder} {aurora}");
        // Mưa vàng giữ luật cũ: trời nào cũng ra vàng kim, gấp `GOLD_BOOST` lần.
        let gold = count(&Env { mutation: Some(Mutation::Gold), ..env(12.0, Some(Weather::Snow), (3, 10)) });
        let rate = share(&gold, Variant::Gold);
        assert!((rate - TABLE.rates.variants.gold * GOLD_BOOST).abs() < 0.008, "{rate}");
        assert!(!gold.contains_key(&Some(Variant::Albino)));
    }

    #[test]
    fn doi_mau_bien_the_giong_het_script() {
        // Kết quả của `variant()` trong scripts/fish/draw.mjs cho cá diếc, biến thể sấm sét.
        let diec = &TABLE.fish[index("diec")];
        let want = [
            ("K", "#2a1a5a"), ("B", "#5c4ab2"), ("Y", "#aa99c1"), ("L", "#fff27a"), ("F", "#7765e3"),
            ("H", "#d0c1a1"), ("G", "#7664e0"), ("M", "#2a1a5a"), ("E", "#fff27a"),
        ];
        let got = diec.colors(Some(Variant::Thunder));
        for (k, c) in want {
            assert_eq!(got.get(k).map(String::as_str), Some(c), "{k}");
        }
        // Mọi biến thể đều có dải màu.
        for v in Variant::ALL {
            assert!(TABLE.rates.ramps.contains_key(v.key()), "{}", v.key());
        }
    }

    #[test]
    fn hinh_min_gap_doi_hinh_thuong_va_du_mau() {
        let size = |rows: &[String]| (rows.iter().map(String::len).max().unwrap_or(0), rows.len());
        for s in &TABLE.fish {
            for row in s.rows.iter().chain(&s.fine) {
                for ch in row.chars().filter(|&c| c != '.') {
                    assert!(s.palette.contains_key(&ch.to_string()), "{}: thiếu màu {ch}", s.id);
                }
            }
            // Mọi loài cá có hình mịn, vẽ ô nửa cỡ: đúng gấp đôi hình thường thì mới hiện đúng cỡ.
            assert_eq!(s.fine.is_empty(), s.tier == Tier::Junk, "{}", s.id);
            if s.fine.is_empty() {
                continue;
            }
            let ((w, h), (fw, fh)) = (size(&s.rows), size(&s.fine));
            assert!(fw == w * 2 && fh == h * 2, "{}: {w}×{h} với {fw}×{fh}", s.id);
        }
    }

    fn env(hour: f64, weather: Option<Weather>, lunar: (i32, i32)) -> Env {
        Env { hour, weather, lunar, ..Env::default() }
    }

    fn index(id: &str) -> usize {
        TABLE.fish.iter().position(|s| s.id == id).unwrap()
    }

    fn counts(env: &Env, n: usize) -> HashMap<usize, usize> {
        let mut rng = Rng::new(7);
        let mut counts = HashMap::new();
        for _ in 0..n {
            *counts.entry(roll(&TABLE, env, &mut rng).species).or_default() += 1;
        }
        counts
    }

    #[test]
    fn bang_ca_doc_duoc_va_du_loai() {
        assert!(TABLE.fish.len() >= 27);
        for tier in [Tier::Common, Tier::Rare, Tier::Epic, Tier::Legend, Tier::Junk] {
            assert!(TABLE.fish.iter().any(|s| s.tier == tier), "{tier:?}");
        }
        for s in &TABLE.fish {
            assert_eq!(s.tier == Tier::Junk, s.size.is_none(), "{}", s.id);
        }
    }

    #[test]
    fn ty_le_hang_gan_dung_bang() {
        let n = 40_000;
        let counts = counts(&env(12.0, Some(Weather::Cloudy), (3, 10)), n);
        let share = |tier: Tier| {
            let hits: usize = counts.iter().filter(|(i, _)| TABLE.fish[**i].tier == tier).map(|(_, c)| c).sum();
            hits as f64 / n as f64
        };
        let r = &TABLE.rates;
        let sum = r.tiers.common + r.tiers.rare + r.tiers.epic + r.tiers.legend;
        assert!((share(Tier::Junk) - r.junk).abs() < 0.01);
        assert!((share(Tier::Common) - (1.0 - r.junk) * r.tiers.common / sum).abs() < 0.015);
        assert!((share(Tier::Legend) - (1.0 - r.junk) * r.tiers.legend / sum).abs() < 0.004);
    }

    #[test]
    fn ca_theo_mua_chi_ra_dung_mua() {
        let linh = index("linh");
        let chep_do = index("chep-do");
        let off = counts(&env(12.0, None, (3, 10)), 20_000);
        assert!(!off.contains_key(&linh) && !off.contains_key(&chep_do));
        assert!(counts(&env(12.0, None, (8, 1)), 20_000).contains_key(&linh));
        assert!(counts(&env(12.0, None, (12, 23)), 40_000).contains_key(&chep_do));
        // Cá chình chỉ ra lúc chiều tối, ban đêm.
        assert!(!counts(&env(10.0, None, (3, 10)), 20_000).contains_key(&index("chinh")));
    }

    #[test]
    fn ca_rieng_chi_ra_o_dung_ho() {
        let sen = index("sen");
        let lotus = Env { pond: Some("lotus"), ..env(12.0, None, (3, 10)) };
        let lava = Env { pond: Some("lava"), ..lotus };
        assert!(counts(&lotus, 20_000).contains_key(&sen));
        assert!(!counts(&lava, 20_000).contains_key(&sen));
        assert!(!counts(&env(12.0, None, (3, 10)), 20_000).contains_key(&sen));
    }

    #[test]
    fn dung_dieu_kien_thi_de_ra_hon() {
        let ro = index("ro-dong");
        let dry = counts(&env(12.0, Some(Weather::Sunny), (3, 10)), 30_000)[&ro];
        let rain = counts(&env(12.0, Some(Weather::Rain), (3, 10)), 30_000)[&ro];
        // Mưa thì lươn cũng dễ ra hơn, nên phần của rô đồng trong hạng Hiếm tăng chừng 1,8 lần chứ không đủ 3 lần.
        assert!(rain as f64 > dry as f64 * 1.5, "mưa {rain}, nắng {dry}");
    }

    #[test]
    fn co_ca_nam_trong_khoang_bien_the_hiem() {
        let mut rng = Rng::new(3);
        let e = env(12.0, None, (3, 10));
        let mut variants = 0;
        for _ in 0..20_000 {
            let c = roll(&TABLE, &e, &mut rng);
            let s = &TABLE.fish[c.species];
            if let (Some([lo, hi]), Some(size)) = (s.size, c.size) {
                assert!(size >= lo && size <= hi, "{} {size}", s.id);
                assert_eq!(c.record, size >= lo + (hi - lo) * TABLE.rates.record);
            }
            if s.tier == Tier::Junk {
                assert!(c.variant.is_none() && c.size.is_none());
            }
            variants += usize::from(c.variant.is_some());
        }
        let rate = variants as f64 / 20_000.0;
        assert!(rate > 0.01 && rate < 0.03, "{rate}");
    }

    #[test]
    fn dieu_kien_am_lich_qua_nam_moi() {
        let cond = Cond { lunar: Some([[12, 20], [1, 5]]), ..Cond::default() };
        assert!(cond.holds(&env(12.0, None, (12, 25))));
        assert!(cond.holds(&env(12.0, None, (1, 3))));
        assert!(!cond.holds(&env(12.0, None, (2, 1))));
    }

    #[test]
    fn ca_dot_bien_chi_ra_luc_ao_co_dot_bien() {
        let cond: Cond = serde_json::from_str(r#"{"mutation":["mist","aurora"]}"#).unwrap();
        let mut e = env(22.0, None, (3, 10));
        assert!(!cond.holds(&e));
        e.mutation = Some(Mutation::Gold);
        assert!(!cond.holds(&e));
        e.mutation = Some(Mutation::Aurora);
        assert!(cond.holds(&e));
        // Bảng cá: loài nào chỉ ra lúc đột biến thì không bao giờ ra khi ao yên ả.
        let mutants: Vec<usize> = (TABLE.fish.iter().enumerate())
            .filter(|(_, s)| s.only.as_ref().is_some_and(|c| !c.mutation.is_empty()))
            .map(|(i, _)| i)
            .collect();
        let calm = counts(&env(22.0, Some(Weather::Clear), (3, 10)), 20_000);
        assert!(mutants.iter().all(|i| !calm.contains_key(i)));
    }

    #[test]
    fn ca_bay_sac_ra_ngang_ca_tim() {
        // Ao có đột biến: cá bảy sắc (của đột biến đang có) ra ngang cá tím (huyền thoại), chừng 5%, không hơn.
        let e = Env { mutation: Some(Mutation::Aurora), ..env(22.0, Some(Weather::Clear), (3, 10)) };
        let mut rng = Rng::new(5);
        let n = 60_000;
        let (mut rainbow, mut purple) = (0, 0);
        for _ in 0..n {
            let s = &TABLE.fish[roll(&TABLE, &e, &mut rng).species];
            match s.rarity() {
                Rarity::Rainbow => {
                    assert!(s.only.as_ref().is_some_and(|o| o.mutation.contains(&Mutation::Aurora)), "{}", s.id);
                    rainbow += 1;
                }
                Rarity::Purple => purple += 1,
                _ => {}
            }
        }
        let (rainbow, purple) = (rainbow as f64 / f64::from(n), purple as f64 / f64::from(n));
        assert!((rainbow - mutation_odds(&TABLE.rates)).abs() < 0.005, "bảy sắc {rainbow}");
        assert!((rainbow - purple).abs() < 0.008 && rainbow < 0.06, "bảy sắc {rainbow}, tím {purple}");
    }

    #[test]
    fn mua_vang_de_ra_vang_kim() {
        let gold = |mutation: Option<Mutation>| {
            let mut rng = Rng::new(11);
            let e = Env { mutation, ..env(12.0, None, (3, 10)) };
            (0..40_000).filter(|_| roll(&TABLE, &e, &mut rng).variant == Some(Variant::Gold)).count() as f64
        };
        let (calm, rain) = (gold(None), gold(Some(Mutation::Gold)));
        assert!(rain > calm * 3.5, "thường {calm}, mưa vàng {rain}");
    }

    fn session(seed: u64) -> (Session, Rng) {
        let mut rng = Rng::new(seed);
        let (spot, pond) = layout(0.0, 1920.0, 1040.0, 60.0, 1.0);
        let mut s = Session::new(1, spot, pond, &mut rng, &Env::default());
        s.begin(&mut rng);
        (s, rng)
    }

    fn run(s: &mut Session, rng: &mut Rng, seconds: f64, mut each: impl FnMut(&Session, &[FishEvent])) -> Vec<FishEvent> {
        let mut all = Vec::new();
        let dt = 1.0 / 30.0;
        let mut t = 0.0;
        while t < seconds && !s.done() {
            let mut events = Vec::new();
            s.step(dt, rng, &Env::default(), &mut events);
            each(s, &events);
            all.extend(events);
            t += dt;
        }
        all
    }

    #[test]
    fn ao_de_ngam_khong_co_ca_hien_roi_mo_dan() {
        let mut rng = Rng::new(3);
        let (spot, pond) = layout(0.0, 1920.0, 1040.0, 60.0, 1.0);
        let mut s = Session::showcase(spot, pond);
        let events = run(&mut s, &mut rng, 120.0, |s, _| assert!(s.shadows.is_empty()));
        assert!(events.is_empty(), "{events:?}");
        assert!(matches!(s.phase, Phase::Wait { .. }));
        assert_eq!(s.fade, 1.0);
        s.stop();
        run(&mut s, &mut rng, FADE_TIME / 2.0, |_, _| {});
        s.resume_showcase();
        run(&mut s, &mut rng, FADE_TIME, |s, _| assert!(s.shadows.is_empty()));
        assert_eq!(s.fade, 1.0);
        s.stop();
        let events = run(&mut s, &mut rng, FADE_TIME + 0.5, |_, _| {});
        assert!(events.is_empty() && s.done());
    }

    #[test]
    fn ao_o_goc_trai_canh_cho_ngoi() {
        let (spot, pond) = layout(0.0, 1920.0, 1040.0, 60.0, 1.0);
        assert_eq!(spot, SPOT_MARGIN + 30.0);
        assert!(pond.left > spot + 30.0);
        assert_eq!(pond.right - pond.left, POND_WIDTH);
        assert_eq!((pond.top, pond.floor), (1040.0 - POND_DEPTH, 1040.0));
    }

    #[test]
    fn ao_to_nho_theo_co_pet() {
        for k in [0.5, 0.75, 1.5, 2.0] {
            let (spot, pond) = layout(0.0, 1920.0, 1040.0, 60.0 * k, k);
            assert_eq!(spot, SPOT_MARGIN * k + 30.0 * k);
            assert_eq!(pond.left, spot + 30.0 * k + POND_GAP * k);
            assert!((pond.right - pond.left - POND_WIDTH * k).abs() < 1e-9);
            assert!((pond.floor - pond.top - POND_DEPTH * k).abs() < 1e-9);
            // Bóng cá dài theo cỡ, phao vẫn cách hai bờ đủ xa.
            let mut rng = Rng::new(7);
            let mut s = Session::new(1, spot, pond, &mut rng, &Env::default());
            s.begin(&mut rng);
            for f in &s.shadows {
                assert!((f.length - f.catch.shadow_length() * k).abs() < 1e-9);
            }
            run(&mut s, &mut rng, 20.0, |s, _| {
                if s.phase != Phase::Travel {
                    let margin = BOBBER_MARGIN * k;
                    assert!(s.bobber >= pond.left + margin - 1e-9 && s.bobber <= pond.right - margin + 1e-9);
                }
            });
        }
    }

    #[test]
    fn doi_co_pet_giua_buoi_thi_ao_phao_ca_co_gian_theo() {
        let (mut s, _) = session(5);
        let before = s.clone();
        let (spot, pond) = layout(0.0, 1920.0, 1040.0, 120.0, 2.0);
        s.relayout(spot, pond);
        assert_eq!(s.pond, pond);
        let at = |old: f64| pond.left + (old - before.pond.left) * 2.0;
        assert!((s.bobber - at(before.bobber)).abs() < 1e-9);
        for (a, b) in before.shadows.iter().zip(&s.shadows) {
            assert!((b.x - at(a.x)).abs() < 1e-9);
            assert!((b.length - a.length * 2.0).abs() < 1e-9 && (b.speed - a.speed * 2.0).abs() < 1e-9);
            assert!(b.x - b.length / 2.0 >= pond.left - 1e-6 && b.x + b.length / 2.0 <= pond.right + 1e-6);
        }
    }

    #[test]
    fn me_cuoi_van_hien_ca_truoc_khi_dong_ao() {
        let (mut s, mut rng) = session(1);
        let fish = s.shadows[0].catch;
        s.go(Phase::Show(fish));
        s.finish_catch();
        run(&mut s, &mut rng, SHOW_TIME - 0.25, |s, _| assert_eq!(s.phase, Phase::Show(fish)));
        run(&mut s, &mut rng, 0.5, |_, _| {});
        assert_eq!(s.phase, Phase::End);
    }

    #[test]
    fn doi_ho_thay_ca_cu_va_tha_lai_can() {
        let (mut s, mut rng) = session(19);
        let old = Catch { species: index("sen"), size: Some(12.0), variant: None, record: false, practice: false };
        s.shadows[0].catch = old;
        s.go(Phase::Wait { until: 5.0 });
        let env = Env { pond: Some("stone"), ..Env::default() };
        s.change_pond(&mut rng, &env);
        assert_eq!(s.phase, Phase::Cast);
        assert_eq!(s.shadows.len(), 2);
        assert!(s.shadows.iter().all(|fish| {
            let species = &TABLE.fish[fish.catch.species];
            fish.catch != old && species.only.as_ref().is_none_or(|cond| cond.holds(&env))
        }));
    }

    #[test]
    fn doi_ho_luc_dang_keo_ca_thi_keo_not_con_do() {
        let env = Env { pond: Some("stone"), ..Env::default() };
        for phase in ["bite", "fight", "reel"] {
            let (mut s, mut rng) = session(19);
            bite_with(&mut s, &mut rng, big_one());
            match phase {
                "fight" => s.start_fight(false, &mut rng, &mut Vec::new()),
                "reel" => s.reel(true),
                _ => {}
            }
            let before = s.phase;
            s.change_pond(&mut rng, &env);
            assert_eq!(s.phase, before, "{phase}");
            // Kéo tiếp tới khi lên: vẫn là con đang mắc câu, không phải con của hồ mới.
            let mut events = Vec::new();
            let dt = 1.0 / 30.0;
            for i in 0..(60.0 / dt) as usize {
                s.step(dt, &mut rng, &env, &mut events);
                // Chờ cá thôi vùng mới bấm, kẻo đứt dây.
                let calm = s.fight.is_none_or(|f| !f.thrashing(s.time));
                if (s.biting() || s.fighting()) && i.is_multiple_of(6) && calm {
                    s.click(&mut rng, &mut events);
                }
                if events.iter().any(|e| matches!(e, FishEvent::Caught { .. })) {
                    break;
                }
            }
            let caught = events.iter().find_map(|e| match e {
                FishEvent::Caught { catch, .. } => Some(*catch),
                _ => None,
            });
            assert_eq!(caught, Some(big_one()), "{phase}");
            // Cá còn bơi lững lờ đã bốc lại theo hồ mới.
            assert!(s.shadows.iter().filter(|f| f.swim == Swim::Roam).all(|f| {
                TABLE.fish[f.catch.species].only.as_ref().is_none_or(|cond| cond.holds(&env))
            }));
        }
    }

    #[test]
    fn troi_doi_thi_ca_boi_long_bong_boc_lai_con_dang_can_giu_nguyen() {
        let (mut s, mut rng) = session(23);
        bite_with(&mut s, &mut rng, big_one());
        s.spawn(&mut rng, &Env::default());
        let roaming: Vec<Catch> = s.shadows.iter().filter(|f| f.swim == Swim::Roam).map(|f| f.catch).collect();
        assert!(!roaming.is_empty());
        let storm = Env { weather: Some(Weather::Storm), hour: 22.0, ..Env::default() };
        s.step(1.0 / 30.0, &mut rng, &storm, &mut Vec::new());
        assert_eq!(s.hooked_catch(), Some(big_one()));
        let after: Vec<Catch> = s.shadows.iter().filter(|f| f.swim == Swim::Roam).map(|f| f.catch).collect();
        assert_eq!(after.len(), roaming.len());
        assert_ne!(after, roaming);
        for f in s.shadows.iter().filter(|f| f.swim == Swim::Roam) {
            assert!((f.length - f.catch.shadow_length() * s.pond.scale).abs() < 1e-9);
        }
        // Cùng lúc trong ngày, cùng trời: không bốc lại.
        let same = s.shadows.clone();
        s.step(1.0 / 30.0, &mut rng, &Env { hour: 23.0, ..storm }, &mut Vec::new());
        assert!(s.shadows.iter().zip(&same).all(|(a, b)| a.catch == b.catch));
    }

    #[test]
    fn ca_boc_luc_xem_thu_dot_bien_la_ca_cau_thu() {
        let preview = Env { mutation: Some(Mutation::Aurora), practice: true, ..Env::default() };
        let mut rng = Rng::new(5);
        assert!(roll(&TABLE, &preview, &mut rng).practice);
        assert!(!roll(&TABLE, &Env::default(), &mut rng).practice);
        // Bắt đầu xem thử lúc con thật đang cắn: con đó vẫn là cá thật; cá bơi lững lờ thành cá câu thử.
        let (mut s, mut rng) = session(29);
        bite_with(&mut s, &mut rng, big_one());
        s.spawn(&mut rng, &Env::default());
        s.step(1.0 / 30.0, &mut rng, &preview, &mut Vec::new());
        assert_eq!(s.hooked_catch().map(|c| c.practice), Some(false));
        assert!(s.shadows.iter().filter(|f| f.swim == Swim::Roam).all(|f| f.catch.practice));
        // Hết xem thử: con câu thử đang mắc câu vẫn là câu thử, cá bơi lững lờ thành cá thật.
        let i = s.hooked().unwrap();
        s.shadows[i].catch.practice = true;
        s.step(1.0 / 30.0, &mut rng, &Env::default(), &mut Vec::new());
        assert_eq!(s.hooked_catch().map(|c| c.practice), Some(true));
        assert!(s.shadows.iter().filter(|f| f.swim == Swim::Roam).all(|f| !f.catch.practice));
    }

    #[test]
    fn ao_hep_hon_hai_le_van_tha_cau_duoc() {
        let (spot, pond) = layout(0.0, 100.0, 1040.0, 60.0, 1.0);
        let mut rng = Rng::new(3);
        let mut s = Session::new(1, spot, pond, &mut rng, &Env::default());
        s.begin(&mut rng);
        s.aim = Some(pond.right);
        s.cast(&mut rng);
        assert!(s.bobber.is_finite());
    }

    #[test]
    fn ca_dang_mac_cau_la_tu_luc_can_toi_luc_khoe_xong() {
        let (mut s, _) = session(3);
        let fish = s.shadows[0].catch;
        for (phase, on_line) in [
            (Phase::Wait { until: 5.0 }, false),
            (Phase::Nibble { left: 2, next: 1.0 }, false),
            (Phase::Bite, true),
            (Phase::Fight, true),
            (Phase::Reel { catch: Some(fish) }, true),
            (Phase::Show(fish), true),
            (Phase::Miss, false),
            (Phase::Cast, false),
        ] {
            s.phase = phase;
            assert_eq!(s.fish_on_line(), on_line, "{phase:?}");
        }
    }

    #[test]
    fn ca_sat_phao_van_boi_toi_duoc() {
        // Bóng cá ở ngay cạnh phao, đang quay đầu ngược: không được lắc qua lắc lại mãi mà phải tới phao.
        for (offset, dir) in [(-0.1, -1.0), (0.1, 1.0), (-0.3, 1.0), (0.3, -1.0)] {
            let (mut s, mut rng) = session(5);
            s.go(Phase::Wait { until: 1e9 });
            s.shadows.truncate(1);
            let shadow = &mut s.shadows[0];
            shadow.x = s.bobber + offset;
            shadow.dir = dir;
            shadow.swim = Swim::Approach;
            shadow.alpha = 1.0;
            let mut events = Vec::new();
            for _ in 0..60 {
                s.step(1.0 / 30.0, &mut rng, &Env::default(), &mut events);
            }
            assert!(matches!(s.phase, Phase::Nibble { .. } | Phase::Bite), "lệch {offset}: {:?}", s.phase);
        }
    }

    #[test]
    fn khong_bam_thi_pet_tu_giat_luc_duoc_luc_xong() {
        let (mut s, mut rng) = session(5);
        let events = run(&mut s, &mut rng, 900.0, |_, _| {});
        let bites = events.iter().filter(|e| matches!(e, FishEvent::Bite { .. })).count();
        let caught = events.iter().filter(|e| matches!(e, FishEvent::Caught { .. })).count();
        let missed = events.iter().filter(|e| matches!(e, FishEvent::Missed { .. })).count();
        assert!(bites >= 5, "chỉ {bites} lần cá cắn");
        assert_eq!(bites, caught + missed);
        assert!(caught > 0 && missed > 0);
        assert!(s.done(), "buổi câu không tự kết thúc");
    }

    #[test]
    fn bam_luc_ca_can_va_keo_co_thi_chac_chan_duoc_ca() {
        let (mut s, mut rng) = session(9);
        let mut clicked = 0;
        let mut events = Vec::new();
        let dt = 1.0 / 30.0;
        for _ in 0..(600.0 / dt) as usize {
            let mut out = Vec::new();
            s.step(dt, &mut rng, &Env::default(), &mut out);
            // Con to thì kéo co: bấm tiếp tới khi lên.
            if (s.biting() && s.time > 0.5) || s.fighting() {
                assert!(s.click(&mut rng, &mut out));
                clicked += 1;
            }
            events.extend(out);
            if s.done() {
                break;
            }
        }
        assert!(clicked > 0);
        assert!(!events.iter().any(|e| matches!(e, FishEvent::Missed { .. })));
        assert!(events.iter().any(|e| matches!(e, FishEvent::Caught { .. })));
    }

    #[test]
    fn bong_ca_luon_o_trong_ao_va_phao_giua_hai_bo() {
        let (mut s, mut rng) = session(11);
        let pond = s.pond;
        run(&mut s, &mut rng, 400.0, |s, _| {
            assert!(s.shadows.len() <= MAX_SHADOWS + 1);
            assert!(s.bobber >= pond.left + BOBBER_MARGIN - 1e-9 && s.bobber <= pond.right - BOBBER_MARGIN + 1e-9);
            for f in s.shadows.iter().filter(|f| f.swim != Swim::Flee) {
                assert!(f.x - f.length / 2.0 >= pond.left - 1e-6 && f.x + f.length / 2.0 <= pond.right + 1e-6);
            }
        });
    }

    #[test]
    fn bam_luc_chua_can_thi_ca_so_bo_chay() {
        let (mut s, mut rng) = session(2);
        let mut out = Vec::new();
        let dt = 1.0 / 30.0;
        for _ in 0..(120.0 / dt) as usize {
            s.step(dt, &mut rng, &Env::default(), &mut Vec::new());
            if matches!(s.phase, Phase::Nibble { .. }) {
                assert!(s.click(&mut rng, &mut out));
                break;
            }
        }
        assert_eq!(out, [FishEvent::Shoo { uid: 1 }]);
        assert!(matches!(s.phase, Phase::Wait { .. }));
        assert!(s.shadows.iter().any(|f| f.swim == Swim::Flee));
    }

    #[test]
    fn dung_giua_chung_thi_mo_dan_roi_het() {
        let (mut s, mut rng) = session(4);
        run(&mut s, &mut rng, 3.0, |_, _| {});
        assert_eq!(s.fade, 1.0);
        s.stop();
        let events = run(&mut s, &mut rng, 5.0, |_, _| {});
        assert!(s.done());
        assert!(events.is_empty());
    }

    /// Chạy tới lúc cá cắn câu, con đang cắn là `catch`.
    fn bite_with(s: &mut Session, rng: &mut Rng, catch: Catch) {
        let dt = 1.0 / 30.0;
        for _ in 0..(600.0 / dt) as usize {
            if let Some(i) = s.hooked() {
                s.shadows[i].catch = catch;
            }
            s.step(dt, rng, &Env::default(), &mut Vec::new());
            if s.biting() {
                return;
            }
        }
        panic!("không thấy cá cắn");
    }

    fn big_one() -> Catch {
        Catch { species: index("ho"), size: Some(150.0), variant: None, record: false, practice: false }
    }

    #[test]
    fn co_bong_theo_co_that() {
        let at = |cm: Option<f64>| Catch { species: 0, size: cm, variant: None, record: false, practice: false }.shadow();
        assert_eq!(at(Some(3.0)), 1);
        assert_eq!(at(Some(5.0)), 2);
        assert_eq!(at(Some(19.0)), 3);
        assert_eq!(at(Some(20.0)), 4);
        assert_eq!(at(Some(79.0)), 5);
        assert_eq!(at(Some(80.0)), 6);
        assert_eq!(at(Some(149.0)), 6);
        assert_eq!(at(Some(150.0)), 7);
        assert_eq!(at(Some(300.0)), 7);
        assert_eq!(at(None), JUNK_SHADOW);
        // Con dài hơn (cm) thì bóng dài hơn, liền mạch qua các mốc.
        let length = |cm: f64| Catch { species: 0, size: Some(cm), variant: None, record: false, practice: false }.shadow_length();
        let mut last = 0.0;
        for cm in 2..=300 {
            let now = length(f64::from(cm));
            assert!(now > last, "{cm} cm");
            last = now;
        }
        assert!((length(2.0) - SHADOW_LENGTH[0]).abs() < 1e-9 && (length(300.0) - 50.0).abs() < 1e-9);
        assert!((length(80.0) - SHADOW_LENGTH[5]).abs() < 1e-9);
        // Khoảng một phần mười lần cá cắn là con to phải kéo co: không quá hiếm, không quá dày.
        let mut rng = Rng::new(5);
        let n = 40_000;
        let big = (0..n).filter(|_| roll(&TABLE, &env(12.0, None, (3, 10)), &mut rng).big()).count() as f64 / n as f64;
        assert!(big > 0.05 && big < 0.16, "{big}");
    }

    #[test]
    fn con_to_phai_keo_co_bam_du_thi_len() {
        let (mut s, mut rng) = session(21);
        bite_with(&mut s, &mut rng, big_one());
        let mut events = Vec::new();
        assert!(s.click(&mut rng, &mut events));
        assert!(s.fighting());
        assert_eq!(events, [FishEvent::Fight { uid: 1, auto: false }]);
        // Bấm đều tay (5 lần mỗi giây) thì vài giây là lên, kể cả lúc cá vùng.
        let dt = 1.0 / 30.0;
        let mut t = 0.0;
        while s.fighting() && t < 20.0 {
            // Chờ cá thôi vùng mới bấm, như người chơi khéo tay.
            if ((t / dt) as usize).is_multiple_of(6) && !s.fight.unwrap().thrashing(s.time) {
                s.click(&mut rng, &mut events);
            }
            s.step(dt, &mut rng, &Env::default(), &mut events);
            t += dt;
        }
        assert!(t > 2.0 && t < 12.0, "kéo co mất {t} giây");
        run(&mut s, &mut rng, 1.0, |_, _| {});
        assert!(matches!(s.phase, Phase::Show(c) if c == big_one()), "{:?}", s.phase);
    }

    #[test]
    fn keo_co_bo_do_thi_ca_thoat_va_phao_bi_keo_ve_bo() {
        let (mut s, mut rng) = session(22);
        bite_with(&mut s, &mut rng, big_one());
        let mut events = Vec::new();
        s.click(&mut rng, &mut events);
        // Chờ hết cú vùng mở màn: bấm lúc cá vùng có khi đứt dây, không phải chuyện test này xem.
        while s.fight.is_some_and(|f| f.thrashing(s.time)) {
            s.step(1.0 / 30.0, &mut rng, &Env::default(), &mut events);
        }
        let from = s.bobber;
        for _ in 0..6 {
            s.click(&mut rng, &mut events);
        }
        s.step(1.0 / 30.0, &mut rng, &Env::default(), &mut events);
        assert!(s.fighting(), "{:?}", s.phase);
        assert!(s.bobber < from, "phao không bị kéo về bờ");
        // Thôi bấm: cá hồi sức rồi thoát.
        let mut all = Vec::new();
        for _ in 0..(FIGHT_GIVE_UP * 30.0 + 30.0) as usize {
            s.step(1.0 / 30.0, &mut rng, &Env::default(), &mut all);
        }
        assert!(all.iter().any(|e| matches!(e, FishEvent::Missed { .. })), "{all:?}");
        assert!(!s.fighting());
    }

    #[test]
    fn con_nho_bam_mot_cai_la_len_va_bao_dau_mot_cham_than() {
        let (mut s, mut rng) = session(23);
        let small = Catch { species: index("diec"), size: Some(10.0), variant: None, record: false, practice: false };
        let dt = 1.0 / 30.0;
        let mut bite = None;
        for _ in 0..(600.0 / dt) as usize {
            if let Some(i) = s.hooked() {
                s.shadows[i].catch = small;
            }
            let mut out = Vec::new();
            s.step(dt, &mut rng, &Env::default(), &mut out);
            bite = bite.or(out.into_iter().find(|e| matches!(e, FishEvent::Bite { .. })));
            if s.biting() {
                break;
            }
        }
        assert_eq!(bite, Some(FishEvent::Bite { uid: 1, big: false }));
        s.click(&mut rng, &mut Vec::new());
        assert!(matches!(s.phase, Phase::Reel { catch: Some(c) } if c == small));
    }

    #[test]
    fn bong_chi_hien_luc_ca_boi_lai_phao() {
        let (mut s, mut rng) = session(24);
        let dt = 1.0 / 30.0;
        let mut seen = false;
        for _ in 0..(120.0 / dt) as usize {
            s.step(dt, &mut rng, &Env::default(), &mut Vec::new());
            for f in &s.shadows {
                if f.swim == Swim::Roam {
                    assert!(f.alpha < 1e-9 || s.time < 1.0, "bóng đang lượn mà vẫn hiện");
                }
                seen |= f.swim == Swim::Approach && f.alpha > 0.5;
            }
        }
        assert!(seen, "cá bơi lại mà không thấy bóng");
    }

    #[test]
    fn khong_bam_thi_pet_tu_keo_co_luc_thang_luc_dut_day() {
        let (mut wins, mut snaps, mut runs) = (0, 0, 0);
        for seed in 0..60 {
            let (mut s, mut rng) = session(100 + seed);
            bite_with(&mut s, &mut rng, big_one());
            let mut events = Vec::new();
            let dt = 1.0 / 30.0;
            let mut t = 0.0;
            while t < 40.0 && !matches!(s.phase, Phase::Show(_) | Phase::Miss) {
                s.step(dt, &mut rng, &Env::default(), &mut events);
                t += dt;
            }
            // Bốc số không quá `AUTO_YANK` thì pet không giật, cá xổng luôn.
            if !events.iter().any(|e| matches!(e, FishEvent::Fight { auto: true, .. })) {
                assert!(matches!(s.phase, Phase::Miss), "không kéo co thì cá phải xổng");
                continue;
            }
            wins += usize::from(events.iter().any(|e| matches!(e, FishEvent::Caught { .. })));
            snaps += usize::from(events.contains(&FishEvent::Snapped { uid: 1 }));
            runs += 1;
        }
        // Khoảng nửa số lần pet tự kéo co; kéo thì quá nửa là được, phần còn lại đứt dây.
        assert!((15..=45).contains(&runs), "kéo co {runs}/60");
        assert!(wins * 100 / runs >= 45 && wins * 100 / runs <= 85, "thắng {wins}/{runs}");
        assert_eq!(wins + snaps, runs);
    }

    #[test]
    fn gio_trong_ngay() {
        let at = |minute: f64| TimeOfDay::at(pond_hour(minute));
        for (minute, time, light) in [
            (5.0, TimeOfDay::Night, 0.0),
            (11.0, TimeOfDay::Dawn, 0.5),
            (15.0, TimeOfDay::Day, 1.0),
            (23.0, TimeOfDay::Dusk, 0.5),
            (30.0, TimeOfDay::Night, 0.0),
            (41.0, TimeOfDay::Dawn, 0.5),
            (45.0, TimeOfDay::Day, 1.0),
            (49.0, TimeOfDay::Dusk, 0.5),
            (55.0, TimeOfDay::Night, 0.0),
        ] {
            assert_eq!(at(minute), time, "phút {minute}");
            assert!((pond_light(minute) - light).abs() < 1e-9, "phút {minute}");
        }
        // Độ sáng đổi liền mạch (không nhảy ở phút 10, 25, 40, 50), sáng hẳn đúng lúc ban ngày, tối hẳn đúng lúc đêm.
        let mut last = pond_light(0.0);
        for i in 1..=60_000 {
            let minute = f64::from(i) / 1000.0;
            let light = pond_light(minute);
            assert!((light - last).abs() < 0.002, "nhảy ở phút {minute}: {last} -> {light}");
            match at(minute) {
                TimeOfDay::Day => assert_eq!(light, 1.0, "phút {minute}"),
                TimeOfDay::Night => assert_eq!(light, 0.0, "phút {minute}"),
                _ => {}
            }
            last = light;
        }
        assert_eq!(TimeOfDay::at(5.5), TimeOfDay::Dawn);
        assert_eq!(TimeOfDay::at(12.0), TimeOfDay::Day);
        assert_eq!(TimeOfDay::at(18.0), TimeOfDay::Dusk);
        assert_eq!(TimeOfDay::at(23.0), TimeOfDay::Night);
        assert_eq!(TimeOfDay::at(2.0), TimeOfDay::Night);
    }
}
