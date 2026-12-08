//! Chọn ứng dụng theo chữ người dùng gõ, theo cách của launcher `look` (`core/matching`, `core/ranking`,
//! `core/ai/matcher`): chấm điểm theo bậc (khớp hẳn, chứa ở đầu một chữ, mọi chữ gõ khớp đầu một chữ), khớp gần đúng
//! (gõ tắt, sai chính tả) làm bậc yếu, cộng điểm nhẹ cho app hay mở. Pet chỉ tự mở khi khớp mạnh và bỏ xa app thứ hai;
//! khớp yếu hay sát điểm thì đưa danh sách cho người dùng chọn, không có gì khớp thì báo không có.
//!
//! Thuần logic, không gọi Windows. Chữ vào đã bỏ dấu, chữ thường (`assistant::fold_vi`).

/// Từ bậc này trở lên là khớp mạnh, đủ để tự mở.
pub const STRONG: i64 = 300;
/// Tên trùng hẳn.
const EXACT: i64 = 1000;
/// Tên chứa chữ gõ, bắt đầu ở đầu một chữ ("studio code" trong "Visual Studio Code"). look tính cả chứa giữa chữ là
/// mạnh, nhưng launcher có danh sách cho người chọn còn pet thì mở luôn: "tel" sẽ mở nhầm "Intel...".
const WORD_CONTAINS: i64 = 500;
/// Mỗi chữ gõ khớp đầu một chữ trong tên ("vis stu" với "Visual Studio").
const WORD_PREFIXES: i64 = STRONG;
/// Khớp gần đúng (và chứa giữa chữ) nén vào khoảng này, luôn dưới `STRONG`: chỉ để gợi ý, không bao giờ tự mở.
const WEAK_MIN: i64 = 100;
const WEAK_SPAN: i64 = 199;
/// Chữ gõ ngắn hơn chừng này thì không khớp gần đúng: "ab" là dãy con của quá nhiều tên.
const FUZZY_MIN_CHARS: usize = 3;
/// Danh sách cho người chọn dài tối đa chừng này.
pub const CHOICES: usize = 5;

/// Điểm cộng cho app từng mở qua pet, như `rank_score` của look: log2(số lần) × 5 cộng 25. Dùng nhiều thì lợi nhưng
/// không lấn át tên khớp tốt hơn (mở 100 lần mới được khoảng 58).
const USAGE_LOG_SCALE: f64 = 5.0;
const USED_BONUS: i64 = 25;

// Khớp gần đúng (port `fuzzy_score_dp_prepared` của look): mỗi ký tự khớp +10, khớp ở đầu một chữ +8, càng gần đầu tên
// càng được cộng, khớp liền nhau cộng dồn, cách quãng bị trừ (tối đa 20 mỗi quãng).
const MAX_DP_QUERY_LEN: usize = 64;
const MATCH_BASE: i64 = 10;
const WORD_BOUNDARY_BONUS: i64 = 8;
const LEADING_BONUS_MAX_INDEX: usize = 5;
const LEADING_BONUS_STEP: i64 = 2;
const CONSECUTIVE_BONUS_STEP: i64 = 6;
const MAX_GAP_PENALTY: i64 = 20;

fn is_boundary(prev: Option<char>) -> bool {
    matches!(prev, None | Some(' ' | '-' | '_' | '/' | '.' | '(' | '['))
}

/// Điểm bậc của tên `title` với chữ gõ `query` (cả hai đã bỏ dấu, chữ thường). `None`: không khớp.
pub fn tier(query: &str, title: &str) -> Option<i64> {
    let query = query.trim();
    if query.is_empty() || title.is_empty() {
        return None;
    }
    if title == query {
        return Some(EXACT);
    }
    if title.match_indices(query).any(|(at, _)| is_boundary(title[..at].chars().last())) {
        return Some(WORD_CONTAINS);
    }
    let words: Vec<&str> = query.split_whitespace().collect();
    if words.iter().all(|word| title.split(|c: char| is_boundary(Some(c))).any(|part| part.starts_with(word))) {
        return Some(WORD_PREFIXES);
    }
    if query.chars().count() < FUZZY_MIN_CHARS {
        return None;
    }
    fuzzy(query, title).map(|raw| WEAK_MIN + (raw / 10).clamp(0, WEAK_SPAN))
}

/// Điểm cộng của app đã mở `count` lần qua pet.
pub fn usage_bonus(count: u32) -> i64 {
    if count == 0 {
        return 0;
    }
    (f64::from(count).log2() * USAGE_LOG_SCALE) as i64 + USED_BONUS
}

/// Khớp gần đúng: mọi ký tự của `query` có mặt trong `title` theo đúng thứ tự; điểm cao khi khớp liền nhau, ở đầu chữ,
/// gần đầu tên.
pub fn fuzzy(query: &str, title: &str) -> Option<i64> {
    let query: Vec<char> = query.chars().collect();
    if query.is_empty() {
        return Some(0);
    }
    // Gõ quá dài thì so tham lam cho nhanh (look cũng vậy).
    if query.len() > MAX_DP_QUERY_LEN {
        let mut at = 0;
        for ch in title.chars() {
            if at < query.len() && ch == query[at] {
                at += 1;
            }
        }
        return (at == query.len()).then_some(MATCH_BASE * query.len() as i64);
    }
    #[derive(Clone, Copy)]
    struct State {
        score: i64,
        last: usize,
        consecutive: i64,
    }
    // dp[i]: cách tốt nhất khớp query[0..=i] tới vị trí đang xét của `title`.
    let mut dp = [None::<State>; MAX_DP_QUERY_LEN];
    let mut prev = None;
    for (at, ch) in title.chars().enumerate() {
        let leading = LEADING_BONUS_MAX_INDEX.saturating_sub(at) as i64 * LEADING_BONUS_STEP;
        let position = if is_boundary(prev) { WORD_BOUNDARY_BONUS } else { 0 } + leading;
        // Đi ngược để ký tự này không dùng lại kết quả vừa ghi cho chính nó.
        for qi in (0..query.len()).rev() {
            if ch != query[qi] {
                continue;
            }
            let next = if qi == 0 {
                State { score: MATCH_BASE + position, last: at, consecutive: 0 }
            } else if let Some(before) = dp[qi - 1] {
                let gap = (at - before.last - 1) as i64;
                if gap == 0 {
                    let consecutive = before.consecutive + 1;
                    let score = before.score + MATCH_BASE + position + consecutive * CONSECUTIVE_BONUS_STEP;
                    State { score, last: at, consecutive }
                } else {
                    State { score: before.score + MATCH_BASE + position - gap.min(MAX_GAP_PENALTY), last: at, consecutive: 0 }
                }
            } else {
                continue;
            };
            if dp[qi].is_none_or(|best| next.score > best.score) {
                dp[qi] = Some(next);
            }
        }
        prev = Some(ch);
    }
    dp[query.len() - 1].map(|state| state.score.max(0))
}

/// Kết quả chọn ứng dụng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick<T> {
    /// Khớp mạnh và bỏ xa app thứ hai: mở luôn.
    One(T),
    /// Khớp yếu hay vài app sát điểm (`close`: có app khớp mạnh, chỉ là chưa rõ app nào): cho người dùng chọn.
    Several { choices: Vec<T>, close: bool },
    /// Không app nào khớp.
    None,
}

/// Chọn từ các ứng viên đã chấm `(bậc, điểm dùng, ứng viên)` theo cổng an toàn của look: chỉ `One` khi bậc cao nhất
/// mạnh (`STRONG`) và tổng điểm hơn hẳn ứng viên thứ hai. Cùng điểm thì giữ thứ tự đưa vào.
pub fn pick<T>(mut scored: Vec<(i64, i64, T)>) -> Pick<T> {
    scored.sort_by_key(|&(tier, bonus, _)| std::cmp::Reverse(tier + bonus));
    let Some(&(best_tier, best_bonus, _)) = scored.first() else {
        return Pick::None;
    };
    let lead = scored.get(1).is_none_or(|&(tier, bonus, _)| best_tier + best_bonus > tier + bonus);
    let strong = best_tier >= STRONG;
    if strong && lead {
        return scored.into_iter().next().map_or(Pick::None, |(_, _, item)| Pick::One(item));
    }
    let choices = scored.into_iter().take(CHOICES).map(|(_, _, item)| item).collect();
    Pick::Several { choices, close: strong }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bac_diem_tu_manh_toi_yeu() {
        assert_eq!(tier("zalo", "zalo"), Some(EXACT));
        assert_eq!(tier("studio code", "visual studio code"), Some(WORD_CONTAINS));
        assert_eq!(tier("vis stu", "visual studio 2022"), Some(WORD_PREFIXES));
        let weak = tier("vsc", "visual studio code").expect("gõ tắt vẫn khớp");
        assert!((WEAK_MIN..STRONG).contains(&weak), "{weak}");
        assert_eq!(tier("zebra", "visual studio code"), None);
    }

    #[test]
    fn chua_giua_chu_chi_la_khop_yeu() {
        let intel = tier("tel", "intel graphics command center").expect("vẫn là gợi ý");
        assert!(intel < STRONG, "{intel}");
        assert!(tier("tel", "telegram").expect("khớp đầu tên") >= STRONG);
    }

    #[test]
    fn go_qua_ngan_thi_khong_khop_gan_dung() {
        assert_eq!(tier("vc", "visual studio code"), None);
    }

    #[test]
    fn khop_gan_dung_uu_tien_lien_nhau() {
        let tight = fuzzy("chr", "chrome").expect("khớp");
        let loose = fuzzy("chr", "cashier").expect("khớp");
        assert!(tight > loose, "{tight} <= {loose}");
        assert_eq!(fuzzy("rhc", "chrome"), None, "sai thứ tự thì không khớp");
    }

    #[test]
    fn diem_dung_tang_cham_dan() {
        assert_eq!(usage_bonus(0), 0);
        assert_eq!(usage_bonus(1), USED_BONUS);
        assert!(usage_bonus(10) > usage_bonus(1));
        assert!(usage_bonus(100) - usage_bonus(10) <= 20, "dùng nhiều không lấn át");
        assert!(usage_bonus(1000) < WORD_CONTAINS - WORD_PREFIXES, "không đẩy bậc yếu lên trên bậc mạnh hơn");
    }

    #[test]
    fn chi_tu_mo_khi_manh_va_bo_xa() {
        assert_eq!(pick(vec![(EXACT, 0, "zalo"), (WORD_CONTAINS, 0, "zalo pc installer")]), Pick::One("zalo"));
        assert_eq!(
            pick(vec![(WORD_CONTAINS, 0, "visual studio 2022"), (WORD_CONTAINS, 0, "visual studio code")]),
            Pick::Several { choices: vec!["visual studio 2022", "visual studio code"], close: true }
        );
        // App hay mở phá thế hoà.
        assert_eq!(
            pick(vec![(WORD_CONTAINS, 0, "visual studio 2022"), (WORD_CONTAINS, usage_bonus(3), "visual studio code")]),
            Pick::One("visual studio code")
        );
        // Khớp yếu một mình vẫn chỉ là gợi ý.
        assert_eq!(pick(vec![(150, 0, "intel")]), Pick::Several { choices: vec!["intel"], close: false });
        assert_eq!(pick(Vec::<(i64, i64, &str)>::new()), Pick::None);
    }
}
