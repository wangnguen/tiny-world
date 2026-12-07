//! Giỏ cá, xu, cửa hàng: cá câu được vào giỏ (kèm giá bán tính lúc câu), bán trong Cài đặt lấy xu, xu mua kiểu cần,
//! kiểu hồ (cần chỉ để làm đẹp, mỗi hồ có cá riêng: `fishing::Cond::pond`). Giá ở `packages/core/src/tackle.json` (Cài đặt đọc cùng file). Lưu ở `tackle.json` trong
//! thư mục dữ liệu.

use crate::pond::{Rod, Style};
use crate::sim::fishing::{Catch, Rarity, Tier, Variant, TABLE};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::LazyLock;
use tinyworld_backend::storage::write_atomic;

#[derive(Debug, Deserialize)]
struct Sell {
    base: BTreeMap<String, f64>,
    rainbow: f64,
    record: f64,
    variants: BTreeMap<String, f64>,
}

#[derive(Debug, Deserialize)]
pub struct Item {
    pub id: String,
    pub price: u64,
}

#[derive(Debug, Deserialize)]
pub struct Prices {
    sell: Sell,
    /// Giỏ đựng tối đa chừng này con; đầy thì pet thôi câu, nhắc người chơi đi bán.
    basket: usize,
    pub rods: Vec<Item>,
    pub ponds: Vec<Item>,
}

pub static PRICES: LazyLock<Prices> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../packages/core/src/tackle.json")).expect("tackle.json hỏng")
});

/// Giá bán con `catch` (xu): giá gốc theo hạng, con càng to càng đắt (tới gấp đôi), cỡ khủng, cá kỳ ảo, biến thể màu
/// nhân thêm.
pub fn value(catch: &Catch) -> u64 {
    let species = &TABLE.fish[catch.species];
    let sell = &PRICES.sell;
    let tier = match species.tier {
        Tier::Junk => "junk",
        Tier::Common => "common",
        Tier::Rare => "rare",
        Tier::Epic => "epic",
        Tier::Legend => "legend",
    };
    let mut price = sell.base.get(tier).copied().unwrap_or(1.0);
    if let (Some([lo, hi]), Some(size)) = (species.size, catch.size) {
        price *= 1.0 + ((size - lo) / (hi - lo).max(1.0)).clamp(0.0, 1.0);
    }
    if catch.record {
        price *= sell.record;
    }
    if species.rarity() == Rarity::Rainbow {
        price *= sell.rainbow;
    }
    if let Some(v) = catch.variant {
        price *= sell.variants.get(v.key()).copied().unwrap_or(1.0);
    }
    price.round().max(1.0) as u64
}

/// Một con trong giỏ.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    pub id: String,
    pub size: Option<f64>,
    pub variant: Option<String>,
    pub record: bool,
    /// Lúc câu được (ms từ 1970).
    pub at: f64,
    /// Giá bán (xu).
    pub value: u64,
    /// Cỡ bóng dưới nước lúc cắn câu, 1–7 (0: con câu từ trước khi có mục này).
    #[serde(default)]
    pub shadow: u8,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct File {
    coins: u64,
    /// Tổng xu đã kiếm được từ trước tới giờ.
    earned: u64,
    basket: Vec<Kept>,
    rods: BTreeSet<String>,
    ponds: BTreeSet<String>,
    rod: String,
    pond: String,
}

impl Default for File {
    fn default() -> Self {
        Self {
            coins: 0,
            earned: 0,
            basket: Vec::new(),
            rods: BTreeSet::from([Rod::default().key().to_owned()]),
            ponds: BTreeSet::from([Style::default().key().to_owned()]),
            rod: Rod::default().key().to_owned(),
            pond: Style::default().key().to_owned(),
        }
    }
}

/// Mua, dùng: cần hay hồ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Rod,
    Pond,
}

/// Lỗi lúc bán, mua, dùng (khoá chữ trong file chữ, mục `errors`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Unknown,
    NotEnough,
    NotOwned,
}

impl Refusal {
    pub fn key(self) -> &'static str {
        match self {
            Self::Unknown => "errors.shopUnknown",
            Self::NotEnough => "errors.shopNotEnough",
            Self::NotOwned => "errors.shopNotOwned",
        }
    }
}

pub struct Tackle {
    path: Option<PathBuf>,
    file: File,
}

impl Tackle {
    pub fn load(path: PathBuf) -> Self {
        let file = std::fs::read(&path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        Self { path: Some(path), file }
    }

    #[cfg(test)]
    fn memory() -> Self {
        Self { path: None, file: File::default() }
    }

    pub fn rod(&self) -> Rod {
        Rod::from_key(&self.file.rod).unwrap_or_default()
    }

    pub fn pond(&self) -> Style {
        Style::from_key(&self.file.pond).unwrap_or_default()
    }

    /// Giỏ đã đầy: phải bán bớt mới câu tiếp.
    pub fn full(&self) -> bool {
        self.file.basket.len() >= PRICES.basket
    }

    /// Bỏ con vừa câu được (loài `id`) vào giỏ lúc `at`. Giỏ đầy thì không bỏ được (`false`).
    pub fn keep(&mut self, id: &str, catch: &Catch, at: f64) -> bool {
        if self.full() {
            return false;
        }
        self.file.basket.push(Kept {
            id: id.to_owned(),
            size: catch.size,
            variant: catch.variant.map(Variant::key).map(str::to_owned),
            record: catch.record,
            at,
            value: value(catch),
            shadow: catch.shadow(),
        });
        self.save();
        true
    }

    /// Bán các con ở chỗ `indices` trong giỏ (`None`: bán hết). Trả về số xu nhận được.
    pub fn sell(&mut self, indices: Option<&[usize]>) -> u64 {
        let basket = std::mem::take(&mut self.file.basket);
        let (sold, kept): (Vec<_>, Vec<_>) =
            basket.into_iter().enumerate().partition(|(i, _)| indices.is_none_or(|list| list.contains(i)));
        self.file.basket = kept.into_iter().map(|(_, k)| k).collect();
        let coins = sold.iter().map(|(_, k)| k.value).sum();
        self.earn(coins);
        self.save();
        coins
    }

    fn earn(&mut self, coins: u64) {
        self.file.coins += coins;
        self.file.earned += coins;
    }

    fn known(kind: Kind, id: &str) -> Option<&'static Item> {
        let list = match kind {
            Kind::Rod => &PRICES.rods,
            Kind::Pond => &PRICES.ponds,
        };
        list.iter().find(|item| item.id == id)
    }

    fn owned(&mut self, kind: Kind) -> &mut BTreeSet<String> {
        match kind {
            Kind::Rod => &mut self.file.rods,
            Kind::Pond => &mut self.file.ponds,
        }
    }

    /// Mua món `id` rồi dùng luôn. Có rồi thì chỉ dùng.
    pub fn buy(&mut self, kind: Kind, id: &str) -> Result<(), Refusal> {
        let item = Self::known(kind, id).ok_or(Refusal::Unknown)?;
        if !self.owned(kind).contains(id) {
            if self.file.coins < item.price {
                return Err(Refusal::NotEnough);
            }
            self.file.coins -= item.price;
            self.owned(kind).insert(id.to_owned());
        }
        self.equip(kind, id)
    }

    /// Dùng món `id` đã có.
    pub fn equip(&mut self, kind: Kind, id: &str) -> Result<(), Refusal> {
        Self::known(kind, id).ok_or(Refusal::Unknown)?;
        if !self.owned(kind).contains(id) {
            return Err(Refusal::NotOwned);
        }
        match kind {
            Kind::Rod => self.file.rod = id.to_owned(),
            Kind::Pond => self.file.pond = id.to_owned(),
        }
        self.save();
        Ok(())
    }

    /// Cả giỏ, xu, đồ đã có, đồ đang dùng, bảng giá, gửi cho Cài đặt.
    pub fn json(&self) -> serde_json::Value {
        let items = |list: &[Item], owned: &BTreeSet<String>| {
            list.iter()
                .map(|item| serde_json::json!({ "id": item.id, "price": item.price, "owned": owned.contains(&item.id) }))
                .collect::<Vec<_>>()
        };
        serde_json::json!({
            "coins": self.file.coins,
            "earned": self.file.earned,
            "basket": self.file.basket,
            "basketMax": PRICES.basket,
            "rod": self.rod().key(),
            "pond": self.pond().key(),
            "rods": items(&PRICES.rods, &self.file.rods),
            "ponds": items(&PRICES.ponds, &self.file.ponds),
        })
    }

    fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        let result = serde_json::to_vec(&self.file)
            .map_err(|e| e.to_string())
            .and_then(|bytes| write_atomic(path, &bytes).map_err(|e| e.message));
        if let Err(e) = result {
            log!("Không lưu được tackle.json: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catch(id: &str, size: Option<f64>, variant: Option<Variant>) -> Catch {
        let species = TABLE.fish.iter().position(|s| s.id == id).unwrap();
        Catch { species, size, variant, record: false }
    }

    #[test]
    fn bang_gia_khop_kieu_can_kieu_ho() {
        assert_eq!(PRICES.rods.len(), Rod::ALL.len());
        assert_eq!(PRICES.ponds.len(), Style::ALL.len());
        for item in &PRICES.rods {
            assert!(Rod::from_key(&item.id).is_some(), "{}", item.id);
        }
        for item in &PRICES.ponds {
            assert!(Style::from_key(&item.id).is_some(), "{}", item.id);
        }
        assert_eq!(PRICES.rods[0].price, 0);
        assert_eq!(PRICES.ponds[0].price, 0);
        // Biến thể nào cũng bán đắt hơn con thường.
        for v in Variant::ALL {
            assert!(PRICES.sell.variants.get(v.key()).is_some_and(|x| *x > 1.0), "{}", v.key());
        }
    }

    #[test]
    fn kieu_ho_nao_cung_co_bon_loai_rieng_moi_hang_mot_loai() {
        for style in Style::ALL {
            let mut tiers: Vec<_> = (TABLE.fish.iter())
                .filter(|f| f.only.as_ref().is_some_and(|c| c.pond.iter().any(|p| p == style.key())))
                .map(|f| f.tier)
                .collect();
            tiers.sort_by_key(|t| *t as u8);
            assert_eq!(tiers, [Tier::Common, Tier::Rare, Tier::Epic, Tier::Legend], "{}", style.key());
        }
        for f in &TABLE.fish {
            for p in f.only.iter().chain(&f.more).flat_map(|c| &c.pond) {
                assert!(Style::from_key(p).is_some(), "{}: {p}", f.id);
            }
        }
    }

    #[test]
    fn gia_ban_theo_hang_co_bien_the() {
        let small = value(&catch("ro-phi", Some(12.0), None));
        let big = value(&catch("ro-phi", Some(35.0), None));
        assert!(big > small);
        assert!(value(&catch("ro-phi", Some(12.0), Some(Variant::Gold))) >= small * 4);
        assert!(value(&catch("ho", Some(80.0), None)) > big * 10);
    }

    #[test]
    fn ban_mua_dung() {
        let mut t = Tackle::memory();
        t.keep("ho", &catch("ho", Some(200.0), None), 1.0);
        t.keep("ro-phi", &catch("ro-phi", Some(20.0), None), 2.0);
        assert_eq!(t.buy(Kind::Rod, "bamboo"), Err(Refusal::NotEnough));
        let coins = t.sell(Some(&[0]));
        assert!(coins > 150);
        assert_eq!(t.file.basket.len(), 1);
        assert_eq!(t.file.basket[0].id, "ro-phi");
        t.buy(Kind::Rod, "bamboo").unwrap();
        assert_eq!(t.rod(), Rod::Bamboo);
        assert_eq!(t.file.coins, coins - 150);
        // Có rồi thì mua lại không mất xu, đổi qua lại được.
        t.equip(Kind::Rod, "wood").unwrap();
        t.buy(Kind::Rod, "bamboo").unwrap();
        assert_eq!(t.file.coins, coins - 150);
        assert_eq!(t.equip(Kind::Pond, "lava"), Err(Refusal::NotOwned));
        assert_eq!(t.buy(Kind::Pond, "volcano"), Err(Refusal::Unknown));
        t.sell(None);
        assert!(t.file.basket.is_empty());
    }

    #[test]
    fn gio_day_thi_khong_bo_them_duoc_ban_bot_thi_lai_co_cho() {
        let mut t = Tackle::memory();
        for i in 0..PRICES.basket {
            assert!(t.keep("ro-phi", &catch("ro-phi", Some(20.0), None), i as f64));
        }
        assert!(t.full());
        assert!(!t.keep("ro-phi", &catch("ro-phi", Some(20.0), None), 999.0));
        assert_eq!(t.file.basket.len(), PRICES.basket);
        assert_eq!(t.file.coins, 0, "giỏ đầy không được tự bán");
        t.sell(Some(&[0]));
        assert!(!t.full());
    }
}
