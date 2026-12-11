//! Giỏ cá, xu, cửa hàng: cá câu được vào giỏ (kèm giá bán tính lúc câu), bán trong Cài đặt lấy xu, xu mua kiểu cần,
//! kiểu hồ (cần chỉ để làm đẹp, mỗi hồ có cá riêng: `fishing::Cond::pond`). Giá ở `packages/core/src/tackle.json` (Cài đặt đọc cùng file). Lưu ở `tackle.json` trong
//! thư mục dữ liệu, có chữ ký và một bản dự phòng (xem `Tackle::load`).

use crate::fishbook::{Added, FishBook};
use crate::pond::{Rod, Style};
use crate::sim::fishing::{Catch, Rarity, Tier, Variant, TABLE};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use tinyworld_backend::error::{AppError, AppResult};
use tinyworld_backend::i18n;
use tinyworld_backend::storage::write_atomic;

// 01/01/2000, trước khi TinyWorld có thể ghi thời điểm câu theo giờ Unix.
const MIN_CATCH_EPOCH_MS: f64 = 946_684_800_000.0;
#[cfg(debug_assertions)]
/// Bản dev: xu ít nhất chừng này, đủ mua hết đồ trong Cửa hàng mấy lượt (`Tackle::seed_dev`).
const DEV_COINS: u64 = 1_000_000;
#[cfg(debug_assertions)]
/// Bản dev: giỏ trống thì bỏ sẵn chừng này con (một con là rác) để thử bán.
const DEV_BASKET: usize = 8;

/// Khoá ký `tackle.json`. Nằm trong exe nên chỉ chặn được sửa tay file JSON (số xu, giá cá, đồ đã mua), không chặn
/// được người mò exe hay sửa bộ nhớ: app chạy hẳn trên máy người dùng thì không có cách nào chặn hết.
const SIGN_KEY: [u8; 32] = [
    0x9b, 0x56, 0xeb, 0xff, 0xe1, 0x70, 0xa1, 0x7e,
    0x31, 0xb9, 0xb6, 0x29, 0x70, 0xd0, 0xea, 0x8f,
    0xeb, 0xdc, 0xd3, 0xa9, 0xdf, 0xf9, 0xc1, 0x80,
    0x41, 0x65, 0xf1, 0x62, 0x66, 0xe9, 0x90, 0x0c,
];
/// File ký bắt đầu bằng `{"sig":"<64 chữ số hex>",`, phần còn lại là JSON của `File` bỏ dấu `{` đầu.
const SIG_HEAD: &[u8] = br#"{"sig":""#;
const SIG_HEX: usize = 64;

/// HMAC-SHA256 (RFC 2104), viết tay cho khỏi thêm crate. Khoá không dài hơn một khối (64 byte) nên chỉ cần đệm số 0.
fn hmac(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut block = [0u8; 64];
    block[..key.len()].copy_from_slice(key);
    let pad = |byte: u8| block.map(|b| b ^ byte);
    let inner = Sha256::new().chain_update(pad(0x36)).chain_update(message).finalize();
    Sha256::new().chain_update(pad(0x5c)).chain_update(inner).finalize().into()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Ký đúng chuỗi byte sẽ ghi ra (không ký lại sau khi đọc vào: đọc số thực rồi ghi lại có thể lệch chữ số cuối).
fn sign(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + SIG_HEAD.len() + SIG_HEX + 2);
    out.extend_from_slice(SIG_HEAD);
    out.extend_from_slice(hex(&hmac(&SIGN_KEY, body)).as_bytes());
    out.extend_from_slice(b"\",");
    out.extend_from_slice(&body[1..]);
    out
}

/// Một file trạng thái đọc từ đĩa.
enum Read {
    /// Chữ ký khớp.
    Signed(File),
    /// Bản từ trước khi có chữ ký: chỉ nhận một lần (xem `Tackle::load`).
    Legacy(File),
    /// Không có file.
    Missing,
    /// Hỏng, hoặc chữ ký không khớp (sửa tay).
    Bad,
}

fn read(path: &Path) -> Read {
    let Ok(bytes) = std::fs::read(path) else {
        return Read::Missing;
    };
    let Some(rest) = bytes.strip_prefix(SIG_HEAD) else {
        return serde_json::from_slice(&bytes).map_or(Read::Bad, Read::Legacy);
    };
    if rest.len() < SIG_HEX + 3 || &rest[SIG_HEX..SIG_HEX + 2] != b"\"," {
        return Read::Bad;
    }
    let mut body = Vec::with_capacity(rest.len() - SIG_HEX - 1);
    body.push(b'{');
    body.extend_from_slice(&rest[SIG_HEX + 2..]);
    if rest[..SIG_HEX] != *hex(&hmac(&SIGN_KEY, &body)).as_bytes() {
        return Read::Bad;
    }
    serde_json::from_slice(&body).map_or(Read::Bad, Read::Signed)
}

/// Bản dự phòng cạnh `tackle.json`, lần lưu nào cũng ghi cùng nội dung đã ký. Tên riêng cho khỏi trùng bản sao người
/// dùng tự chép (như `tackle.backup.json`).
fn backup_of(path: &Path) -> PathBuf {
    path.with_file_name("tackle.restore.json")
}

/// Bản chính đọc tốt mà bản dự phòng khác nó (lần lưu trước ghi bản dự phòng hỏng, hay bản dự phòng bị xoá): chép lại
/// cho khớp, để mai kia bản chính hỏng thì không quay về một lần lưu cũ hơn.
fn sync_backup(path: &Path) {
    let Ok(main) = std::fs::read(path) else {
        return;
    };
    let backup = backup_of(path);
    if std::fs::read(&backup).is_ok_and(|bytes| bytes == main) {
        return;
    }
    if let Err(e) = write_atomic(&backup, &main) {
        log!("Không lưu được tackle.restore.json: {}", e.message);
    }
}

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
    /// Đọc `tackle.json`. Chữ ký không khớp (sửa tay), file hỏng hay mất thì quay về bản dự phòng (lần lưu gần nhất).
    /// Bản chưa có chữ ký (từ trước khi có chữ ký) chỉ nhận khi chưa có bản dự phòng đã ký, rồi ký luôn: đã ký một lần
    /// thì bỏ chữ ký đi để sửa cũng bị quay về bản dự phòng.
    pub fn load(path: PathBuf) -> Self {
        let (mut file, resign) = match read(&path) {
            Read::Signed(file) => {
                sync_backup(&path);
                (file, false)
            }
            main => match (main, read(&backup_of(&path))) {
                (_, Read::Signed(file)) => {
                    log!("tackle.json bị sửa tay, hỏng hoặc mất: quay về bản dự phòng.");
                    (file, true)
                }
                (Read::Legacy(file), _) => (file, true),
                (Read::Missing, _) => (File::default(), false),
                _ => {
                    // Chưa ghi đè vội: lần câu, bán, mua tới mới ghi.
                    log!("tackle.json bị sửa tay hoặc hỏng, không có bản dự phòng dùng được: bắt đầu lại.");
                    (File::default(), false)
                }
            },
        };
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
        let mut tackle = Self { path: Some(path), file: File::default(), revision };
        if resign {
            // Ký ngay (và ghi bản dự phòng), không đợi lần câu, bán, mua tới. Ghi không được thì lần lưu sau ký.
            let _ = tackle.save(file.clone());
        }
        tackle.file = file;
        tackle
    }

    /// Bản dev (app gọi mỗi lần mở): sổ cá đủ mọi loài, biến thể (`FishBook::fill`), xu ít nhất `DEV_COINS`, có sẵn mọi
    /// kiểu cần, kiểu hồ; giỏ trống thì có `DEV_BASKET` con để thử bán. Xoá `tackle.json` hay tiêu hết xu thì lần mở sau
    /// lại đủ. Không đổi đồ đang dùng. `day`: hôm nay ("2026-12-10"), `at`: giờ hiện tại (ms từ 1970).
    #[cfg(debug_assertions)]
    pub fn seed_dev(&mut self, day: &str, at: i64) -> AppResult<()> {
        let mut next = self.file.clone();
        let mut changed = next.fishbook.get_or_insert_with(FishBook::default).fill(day);
        if next.coins < DEV_COINS {
            next.coins = DEV_COINS;
            changed = true;
        }
        for (owned, list) in [(&mut next.rods, &PRICES.rods), (&mut next.ponds, &PRICES.ponds)] {
            for item in list {
                changed |= owned.insert(item.id.clone());
            }
        }
        if next.basket.is_empty() {
            let fish: Vec<usize> = (0..TABLE.fish.len()).filter(|&i| TABLE.fish[i].tier != Tier::Junk).collect();
            let junk = TABLE.fish.iter().position(|s| s.tier == Tier::Junk);
            let step = (fish.len() / DEV_BASKET).max(1);
            let picks = fish.iter().step_by(step).take(DEV_BASKET - 1).copied().chain(junk);
            for (n, species) in picks.enumerate() {
                let s = &TABLE.fish[species];
                let size = s.size.map(|[lo, hi]| (lo + (hi - lo) * (n as f64 / DEV_BASKET as f64)).round());
                let variant = (s.tier != Tier::Junk && n % 2 == 1).then(|| Variant::ALL[(n / 2) % Variant::ALL.len()]);
                let catch = Catch { species, size, variant, record: n == 0, practice: false };
                next.last_key += 1;
                next.basket.push(Kept {
                    key: next.last_key,
                    id: s.id.clone(),
                    size,
                    variant: variant.map(|v| v.key().to_owned()),
                    record: catch.record,
                    at: Some(at as f64 - n as f64 * 60_000.0),
                    value: value(&catch),
                });
            }
            changed = true;
        }
        if changed {
            self.save(next)?;
        }
        Ok(())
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
            let bytes = sign(&serde_json::to_vec(&next)?);
            if let Err(e) = write_atomic(path, &bytes) {
                log!("Không lưu được tackle.json: {}", e.message);
                return Err(AppError::internal(i18n::t("errors.fishingSave")));
            }
            // Bản dự phòng hỏng thì vẫn còn bản chính, chỉ ghi log.
            if let Err(e) = write_atomic(&backup_of(path), &bytes) {
                log!("Không lưu được tackle.restore.json: {}", e.message);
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
        Catch { species, size, variant, record: false, practice: false }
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

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn hmac_khop_mau_rfc_4231() {
        assert_eq!(
            hex(&hmac(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    /// Thư mục tạm có sẵn một `tackle.json` bản cũ (chưa ký) 12 xu, đã đọc một lần (nên đã ký, có bản dự phòng).
    fn signed_dir(name: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("tinyworld-tackle-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir(&dir).unwrap();
        let path = dir.join("tackle.json");
        fs::write(&path, br#"{"coins":12,"earned":12}"#).unwrap();
        assert_eq!(Tackle::load(path.clone()).file.coins, 12, "bản cũ chưa ký được nhận một lần");
        assert!(fs::read(&path).unwrap().starts_with(SIG_HEAD), "nhận xong thì ký luôn");
        assert!(backup_of(&path).exists());
        (dir, path)
    }

    #[test]
    fn ban_du_phong_lech_thi_mo_lan_sau_chep_lai_theo_ban_chinh() {
        let (dir, path) = signed_dir("sync");
        let mut tackle = Tackle::load(path.clone());
        tackle.keep("ro-phi", &catch("ro-phi", Some(20.0), None), CAUGHT_AT, DAY).unwrap();
        // Giả như lần lưu vừa rồi không ghi được bản dự phòng: bản dự phòng còn là lần lưu trước (giỏ trống).
        let old = fs::read(&path).unwrap();
        tackle.keep("ro-phi", &catch("ro-phi", Some(21.0), None), CAUGHT_AT, DAY).unwrap();
        fs::write(backup_of(&path), &old).unwrap();
        assert_eq!(Tackle::load(path.clone()).file.basket.len(), 2);
        assert_eq!(fs::read(backup_of(&path)).unwrap(), fs::read(&path).unwrap());
        // Bản dự phòng bị xoá cũng ghi lại.
        fs::remove_file(backup_of(&path)).unwrap();
        Tackle::load(path.clone());
        assert_eq!(fs::read(backup_of(&path)).unwrap(), fs::read(&path).unwrap());
        // Giờ bản chính hỏng thì về đúng lần lưu gần nhất.
        fs::write(&path, b"{").unwrap();
        assert_eq!(Tackle::load(path).file.basket.len(), 2);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn ban_dev_du_so_ca_du_xu_du_do_ke_ca_khi_xoa_file() {
        let dir = std::env::temp_dir().join(format!("tinyworld-tackle-seed-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir(&dir).unwrap();
        let path = dir.join("tackle.json");
        let total: u64 = PRICES.rods.iter().chain(&PRICES.ponds).map(|item| item.price).sum();
        assert!(DEV_COINS >= total, "xu bản dev phải đủ mua hết đồ ({total})");
        let check = |t: &Tackle| {
            assert!(t.file.coins >= DEV_COINS);
            assert_eq!(t.file.rods.len(), PRICES.rods.len());
            assert_eq!(t.file.ponds.len(), PRICES.ponds.len());
            assert_eq!(t.fishbook().as_object().unwrap().len(), TABLE.fish.len());
            assert!(!t.full() && !t.file.basket.is_empty());
        };
        for _ in 0..2 {
            let mut t = Tackle::load(path.clone());
            t.seed_dev(DAY, CAUGHT_AT).unwrap();
            check(&t);
            assert_eq!(t.file.basket.len(), DEV_BASKET);
            assert_eq!(t.rod(), Rod::default(), "không đổi đồ đang dùng");
            check(&Tackle::load(path.clone()));
            // Xoá file: lần mở sau lại đủ.
            fs::remove_file(&path).unwrap();
            fs::remove_file(backup_of(&path)).unwrap();
        }
        // Tiêu bớt xu, bán hết giỏ: mở lại thì đủ xu, giỏ lại có cá.
        let mut t = Tackle::load(path.clone());
        t.seed_dev(DAY, CAUGHT_AT).unwrap();
        t.buy(Kind::Pond, &PRICES.ponds.last().unwrap().id).unwrap();
        let keys: Vec<u64> = t.file.basket.iter().map(|f| f.key).collect();
        t.sell(&keys).unwrap();
        let mut again = Tackle::load(path.clone());
        again.seed_dev(DAY, CAUGHT_AT).unwrap();
        check(&again);
        assert_eq!(again.pond().key(), PRICES.ponds.last().unwrap().id);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn sua_tay_so_xu_thi_quay_ve_ban_du_phong() {
        let (dir, path) = signed_dir("edit");
        let mut tackle = Tackle::load(path.clone());
        tackle.keep("ro-phi", &catch("ro-phi", Some(20.0), None), CAUGHT_AT, DAY).unwrap();
        let text = String::from_utf8(fs::read(&path).unwrap()).unwrap();
        fs::write(&path, text.replace(r#""coins":12"#, r#""coins":99999999"#)).unwrap();

        let back = Tackle::load(path.clone());
        assert_eq!(back.file.coins, 12);
        assert_eq!(back.file.basket.len(), 1, "về đúng lần lưu gần nhất");
        assert!(matches!(read(&path), Read::Signed(_)), "ghi lại bản chính từ bản dự phòng");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn bo_chu_ky_hay_xoa_file_cung_quay_ve_ban_du_phong() {
        let (dir, path) = signed_dir("strip");
        fs::write(&path, br#"{"coins":99999999}"#).unwrap();
        assert_eq!(Tackle::load(path.clone()).file.coins, 12, "đã ký một lần thì không nhận bản chưa ký nữa");
        fs::remove_file(&path).unwrap();
        assert_eq!(Tackle::load(path.clone()).file.coins, 12);
        assert!(matches!(read(&path), Read::Signed(_)));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn sua_ca_hai_file_thi_bat_dau_lai() {
        let (dir, path) = signed_dir("both");
        for file in [path.clone(), backup_of(&path)] {
            let text = String::from_utf8(fs::read(&file).unwrap()).unwrap();
            fs::write(&file, text.replace(r#""coins":12"#, r#""coins":500"#)).unwrap();
        }
        assert_eq!(Tackle::load(path.clone()).file.coins, 0);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn ban_du_phong_khong_ky_thi_van_nhan_ban_cu() {
        let dir = std::env::temp_dir().join(format!("tinyworld-tackle-stray-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir(&dir).unwrap();
        let path = dir.join("tackle.json");
        fs::write(&path, br#"{"coins":12}"#).unwrap();
        fs::write(backup_of(&path), br#"{"coins":1500}"#).unwrap();
        assert_eq!(Tackle::load(path.clone()).file.coins, 12, "bản dự phòng không có chữ ký thì không tin");
        assert!(matches!(read(&backup_of(&path)), Read::Signed(_)));
        fs::remove_dir_all(dir).unwrap();
    }
}
