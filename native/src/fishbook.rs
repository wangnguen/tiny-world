//! Sổ cá: số lượt câu, con to nhất, biến thể và ngày câu được con đầu tiên của mỗi loài.
//! Sổ được lưu cùng giỏ trong tackle.json. Bản cũ lưu riêng trong fishbook.json.

use crate::sim::fishing::{Catch, Tier, Variant, TABLE};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Entry {
    pub count: u32,
    /// Con to nhất (cm); rác không có.
    pub best: Option<f64>,
    /// Con to nhất là cỡ khủng.
    pub record: bool,
    /// Biến thể màu đã gặp ("albino", "gold").
    pub variants: BTreeSet<String>,
    /// Ngày câu được con đầu tiên, dạng "2026-12-06".
    pub first: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FishBook {
    fish: BTreeMap<String, Entry>,
}

/// Thêm một con vào sổ thì biết: loài mới, to hơn con to nhất trước đó.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Added {
    pub first: bool,
    pub bigger: bool,
}

impl FishBook {
    pub fn load(path: PathBuf) -> Self {
        std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }

    pub fn add(&mut self, id: &str, catch: &Catch, day: &str) -> Added {
        add(&mut self.fish, id, catch, day)
    }

    /// Cả sổ, gửi cho Cài đặt.
    pub fn json(&self) -> serde_json::Value {
        serde_json::to_value(&self.fish).unwrap_or_default()
    }

    /// Bản dev (`Tackle::seed_dev`): loài nào trong bảng cá cũng đã câu được, con to nhất là cỡ lớn nhất của loài (cỡ
    /// khủng), đủ mọi biến thể (rác không có). Mục đã có thì chỉ bù chỗ thiếu. Trả về `true` nếu có đổi.
    #[cfg(debug_assertions)]
    pub fn fill(&mut self, day: &str) -> bool {
        let before = self.fish.clone();
        for species in &TABLE.fish {
            let entry = self.fish.entry(species.id.clone()).or_default();
            entry.count = entry.count.max(1);
            if entry.first.is_empty() {
                entry.first = day.to_owned();
            }
            if let Some([_, hi]) = species.size {
                if entry.best.is_none_or(|best| best < hi) {
                    entry.best = Some(hi);
                    entry.record = true;
                }
            }
            if species.tier != Tier::Junk {
                entry.variants.extend(Variant::ALL.iter().map(|v| v.key().to_owned()));
            }
        }
        self.fish != before
    }
}

fn add(book: &mut BTreeMap<String, Entry>, id: &str, catch: &Catch, day: &str) -> Added {
    let entry = book.entry(id.to_owned()).or_default();
    let first = entry.count == 0;
    if first {
        entry.first = day.to_owned();
    }
    entry.count += 1;
    let bigger = catch.size.is_some_and(|size| entry.best.is_none_or(|best| size > best));
    if bigger {
        entry.best = catch.size;
        entry.record = catch.record;
    }
    if let Some(variant) = catch.variant {
        entry.variants.insert(variant.key().to_owned());
    }
    Added { first, bigger }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catch(size: Option<f64>, variant: Option<Variant>, record: bool) -> Catch {
        Catch { species: 0, size, variant, record, practice: false }
    }

    #[test]
    fn ghi_so_con_con_to_nhat_bien_the_ngay_dau() {
        let mut book = BTreeMap::new();
        let first = add(&mut book, "chep", &catch(Some(30.0), None, false), "2026-12-06");
        assert_eq!(first, Added { first: true, bigger: true });
        let smaller = add(&mut book, "chep", &catch(Some(25.0), Some(Variant::Gold), false), "2026-12-07");
        assert_eq!(smaller, Added { first: false, bigger: false });
        let bigger = add(&mut book, "chep", &catch(Some(58.0), None, true), "2026-12-08");
        assert!(bigger.bigger);
        let entry = &book["chep"];
        assert_eq!(entry.count, 3);
        assert_eq!(entry.best, Some(58.0));
        assert!(entry.record);
        assert_eq!(entry.first, "2026-12-06");
        assert!(entry.variants.contains("gold"));
    }

    #[test]
    fn so_ban_dev_du_moi_loai_moi_bien_the() {
        let mut book = FishBook::default();
        book.add("chep", &catch(Some(10.0), None, false), "2026-12-01");
        assert!(book.fill("2026-12-10"));
        assert_eq!(book.fish.len(), TABLE.fish.len());
        for species in &TABLE.fish {
            let entry = &book.fish[&species.id];
            assert!(entry.count >= 1);
            assert_eq!(entry.best, species.size.map(|[_, hi]| hi), "{}", species.id);
            let all = if species.tier == Tier::Junk { 0 } else { Variant::ALL.len() };
            assert_eq!(entry.variants.len(), all, "{}", species.id);
        }
        // Mục đã có giữ ngày đầu; đủ rồi thì không đổi gì.
        assert_eq!(book.fish["chep"].first, "2026-12-01");
        assert!(!book.fill("2026-12-11"));
    }

    #[test]
    fn rac_khong_co_co() {
        let mut book = BTreeMap::new();
        let added = add(&mut book, "dep-to-ong", &catch(None, None, false), "2026-12-06");
        assert_eq!(added, Added { first: true, bigger: false });
        assert_eq!(book["dep-to-ong"].best, None);
    }
}
