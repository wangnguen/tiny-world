//! Giỏ cá, xu, cửa hàng: cá câu được vào giỏ (kèm giá bán tính lúc câu), bán trong Cài đặt lấy xu, xu mua kiểu cần,
//! kiểu hồ (cần chỉ để làm đẹp, mỗi hồ có cá riêng: `fishing::Cond::pond`). Giá ở `packages/core/src/tackle.json` (Cài đặt đọc cùng file). Lưu ở `tackle.json` trong
//! thư mục dữ liệu.

use crate::fishbook::{Added, FishBook};
use crate::pond::{Rod, Style};
use crate::sim::fishing::{Catch, Rarity, Tier, Variant, TABLE};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::LazyLock;
use tinyworld_backend::error::{AppError, AppResult};
use tinyworld_backend::i18n;
use tinyworld_backend::storage::write_atomic;

// 01/01/2000, trước khi TinyWorld có thể ghi thời điểm câu theo giờ Unix.
const MIN_CATCH_EPOCH_MS: f64 = 946_684_800_000.0;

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
    #[serde(default)]
    pub key: u64,
    pub id: String,
    pub size: Option<f64>,
    pub variant: Option<String>,
    pub record: bool,
    /// Lúc câu được (ms từ 1970). Bản cũ ghi số ms từ khi app chạy nên giờ thật không còn.
    pub at: Option<f64>,
    /// Giá bán (xu).
    pub value: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct File {
    coins: u64,
    /// Tổng xu đã kiếm được từ trước tới giờ.
    earned: u64,
    basket: Vec<Kept>,
    last_key: u64,
    fishbook: Option<FishBook>,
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
            last_key: 0,
            fishbook: None,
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
    Storage,
}

impl Refusal {
    pub fn key(self) -> &'static str {
        match self {
            Self::Unknown => "errors.shopUnknown",
            Self::NotEnough => "errors.shopNotEnough",
            Self::NotOwned => "errors.shopNotOwned",
            Self::Storage => "errors.fishingSave",
        }
    }
}

pub struct Tackle {
    path: Option<PathBuf>,
    file: File,
    revision: u64,
}

impl Tackle {
    pub fn load(path: PathBuf) -> Self {
        let mut file: File = std::fs::read(&path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        file.fishbook.get_or_insert_with(|| FishBook::load(path.with_file_name("fishbook.json")));
        file.last_key = file.basket.iter().map(|fish| fish.key).max().unwrap_or(0).max(file.last_key);
        for fish in &mut file.basket {
            if fish.key == 0 {
                file.last_key += 1;
                fish.key = file.last_key;
            }
            if fish.at.is_some_and(|at| at < MIN_CATCH_EPOCH_MS) {
                fish.at = None;
            }
        }
        // Bắt đầu từ giờ hiện tại (ms) để Cài đặt đang mở không bỏ qua trạng thái mới sau khi overlay chạy lại.
        let revision = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        Self { path: Some(path), file, revision }
    }

    #[cfg(test)]
    fn memory() -> Self {
        Self { path: None, file: File::default(), revision: 0 }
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

    /// Lưu giỏ và sổ trong một lần thay file. Giỏ đầy thì thả lại.
    pub fn keep(&mut self, id: &str, catch: &Catch, at: i64, day: &str) -> AppResult<Option<Added>> {
        if self.full() {
            return Ok(None);
        }
        let mut next = self.file.clone();
        next.last_key += 1;
        next.basket.push(Kept {
            key: next.last_key,
            id: id.to_owned(),
            size: catch.size,
            variant: catch.variant.map(Variant::key).map(str::to_owned),
            record: catch.record,
            at: Some(at as f64),
            value: value(catch),
        });
        let added = next.fishbook.get_or_insert_with(FishBook::default).add(id, catch, day);
        self.save(next)?;
        Ok(Some(added))
    }

    /// Bán theo mã từng con, kể cả khi vị trí của nó trong giỏ đã đổi.
    pub fn sell(&mut self, keys: &[u64]) -> AppResult<u64> {
        let keys: BTreeSet<_> = keys.iter().copied().collect();
        let mut next = self.file.clone();
        let mut coins = 0;
        next.basket.retain(|fish| {
            if keys.contains(&fish.key) {
                coins += fish.value;
                false
            } else {
                true
            }
        });
        if coins > 0 {
            next.coins += coins;
            next.earned += coins;
            self.save(next)?;
        }
        Ok(coins)
    }

    fn known(kind: Kind, id: &str) -> Option<&'static Item> {
        let list = match kind {
            Kind::Rod => &PRICES.rods,
            Kind::Pond => &PRICES.ponds,
        };
        list.iter().find(|item| item.id == id)
    }

    /// Mua món `id` rồi dùng luôn. Có rồi thì chỉ dùng.
    pub fn buy(&mut self, kind: Kind, id: &str) -> Result<(), Refusal> {
        self.set_look(kind, id, true)
    }

    /// Dùng món `id` đã có.
    pub fn equip(&mut self, kind: Kind, id: &str) -> Result<(), Refusal> {
        self.set_look(kind, id, false)
    }

    fn set_look(&mut self, kind: Kind, id: &str, buy: bool) -> Result<(), Refusal> {
        let item = Self::known(kind, id).ok_or(Refusal::Unknown)?;
        let mut next = self.file.clone();
        let (owned, equipped) = match kind {
            Kind::Rod => (&mut next.rods, &mut next.rod),
            Kind::Pond => (&mut next.ponds, &mut next.pond),
        };
        if !owned.contains(id) {
            if !buy {
                return Err(Refusal::NotOwned);
            }
            if next.coins < item.price {
                return Err(Refusal::NotEnough);
            }
            next.coins -= item.price;
            owned.insert(id.to_owned());
        }
        *equipped = id.to_owned();
        self.save(next).map_err(|_| Refusal::Storage)
    }

    pub fn fishbook(&self) -> serde_json::Value {
        self.file.fishbook.as_ref().map_or_else(|| serde_json::json!({}), FishBook::json)
    }

    /// Cả giỏ, xu, đồ đã có, đồ đang dùng, bảng giá, gửi cho Cài đặt.
    pub fn json(&self) -> serde_json::Value {
        let items = |list: &[Item], owned: &BTreeSet<String>| {
            list.iter()
                .map(|item| serde_json::json!({ "id": item.id, "price": item.price, "owned": owned.contains(&item.id) }))
                .collect::<Vec<_>>()
        };
        serde_json::json!({
            "revision": self.revision,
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

    fn save(&mut self, next: File) -> AppResult<()> {
        if let Some(path) = &self.path {
            let bytes = serde_json::to_vec(&next)?;
            if let Err(e) = write_atomic(path, &bytes) {
                log!("Không lưu được tackle.json: {}", e.message);
                return Err(AppError::internal(i18n::t("errors.fishingSave")));
            }
        }
        self.file = next;
        self.revision += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const CAUGHT_AT: i64 = 1_796_619_600_000;
    const DAY: &str = "2026-12-07";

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
        t.keep("ho", &catch("ho", Some(200.0), None), CAUGHT_AT, DAY).unwrap();
        t.keep("ro-phi", &catch("ro-phi", Some(20.0), None), CAUGHT_AT, DAY).unwrap();
        assert_eq!(t.buy(Kind::Rod, "bamboo"), Err(Refusal::NotEnough));
        let key = t.file.basket[0].key;
        let coins = t.sell(&[key]).unwrap();
        assert_eq!(t.sell(&[key]).unwrap(), 0, "gửi lại không bán nhầm con kế tiếp");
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
        t.sell(&[t.file.basket[0].key]).unwrap();
        assert!(t.file.basket.is_empty());
    }

    #[test]
    fn gio_day_thi_khong_bo_them_duoc_ban_bot_thi_lai_co_cho() {
        let mut t = Tackle::memory();
        for i in 0..PRICES.basket {
            assert!(t.keep("ro-phi", &catch("ro-phi", Some(20.0), None), CAUGHT_AT + i as i64, DAY).unwrap().is_some());
        }
        assert!(t.full());
        assert!(t.keep("ro-phi", &catch("ro-phi", Some(20.0), None), CAUGHT_AT, DAY).unwrap().is_none());
        assert_eq!(t.file.basket.len(), PRICES.basket);
        assert_eq!(t.file.coins, 0, "giỏ đầy không được tự bán");
        t.sell(&[t.file.basket[0].key]).unwrap();
        assert!(!t.full());
    }

    #[test]
    fn giu_du_lieu_cu_va_luu_gio_cung_so_trong_mot_lan() {
        let dir = std::env::temp_dir().join(format!("tinyworld-tackle-migrate-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("tackle.json");
        fs::write(&path, br#"{"coins":12,"basket":[{"id":"ro-phi","at":32500.2,"value":6,"record":false,"shadow":2}]}"#).unwrap();
        fs::write(dir.join("fishbook.json"), br#"{"fish":{"ro-phi":{"count":1}}}"#).unwrap();
        let mut tackle = Tackle::load(path.clone());
        assert_eq!(tackle.file.basket[0].at, None);
        assert_eq!(tackle.file.coins, 12);
        assert_eq!(tackle.fishbook()["ro-phi"]["count"], 1);

        // Bản cũ đã đọc được, nhưng Windows sẽ từ chối ghi file tạm vì nó là thư mục.
        let blocked = path.with_extension("json.tmp");
        fs::create_dir(&blocked).unwrap();
        let fish = catch("ro-phi", Some(20.0), None);
        assert!(tackle.keep("ro-phi", &fish, CAUGHT_AT, DAY).is_err());
        assert_eq!(tackle.file.basket.len(), 1);
        assert_eq!(tackle.fishbook()["ro-phi"]["count"], 1);
        assert_eq!(Tackle::load(path.clone()).file.basket.len(), 1);

        fs::remove_dir(&blocked).unwrap();
        tackle.keep("ro-phi", &fish, CAUGHT_AT, DAY).unwrap();
        let reloaded = Tackle::load(path);
        assert_eq!(reloaded.file.basket.len(), 2);
        assert_ne!(reloaded.file.basket[0].key, reloaded.file.basket[1].key);
        assert_eq!(reloaded.file.basket[1].at, Some(CAUGHT_AT as f64));
        assert_eq!(reloaded.fishbook()["ro-phi"]["count"], 2);

        fs::remove_file(dir.join("fishbook.json")).unwrap();
        fs::remove_file(dir.join("tackle.json")).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
