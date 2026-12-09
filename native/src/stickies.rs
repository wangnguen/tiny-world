//! Ghi chú dán lên màn hình (nút "Dán lên màn hình" trong cửa sổ Ghi chú, `Note::sticky`): mỗi ghi chú một tờ giấy
//! nhớ nằm cố định trên overlay, dưới các pet. Vẽ như bubble (`bubble.rs`): nền kem viền tím đậm bo góc, bóng đổ xuống;
//! dải màu nhóm ở trên, tiêu đề đậm, nút × gỡ xuống. Chữ Markdown rút gọn thành dòng (`lines_of`): tiêu đề đậm, gạch đầu
//! dòng, ô tích bấm được; dài quá thì cắt, thêm "…".
//!
//! Kéo tờ giấy để dời chỗ (lưu ở `stickies.json`, không đổi lúc sửa của ghi chú); bấm ô tích là tích; bấm × là gỡ xuống;
//! bấm chỗ khác là mở cửa sổ Ghi chú ở đúng ghi chú đó (`app.rs`).

use crate::gfx::{rect, Color, Gfx, Group, Layer};
use crate::sim::terrain::Bounds;
use crate::sim::Point;
use anyhow::Result;
use std::collections::HashMap;
use std::path::PathBuf;
use tinyworld_backend::notes::{check_item, NotesState};
use windows::Win32::Graphics::Direct2D::D2D1_ROUNDED_RECT;
use windows::Win32::Graphics::DirectWrite::{IDWriteTextLayout, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER};

/// Bề ngang tờ giấy, cao nhất (CSS pixel, cả viền).
const WIDTH: f64 = 210.0;
const MAX_HEIGHT: f64 = 300.0;
const BORDER: f64 = 2.0;
/// Dải màu nhóm ở mép trên (trong viền).
const STRIP: f64 = 5.0;
const PAD: f64 = 9.0;
/// Hàng tiêu đề (chữ đậm và nút ×).
const HEADER: f64 = 20.0;
const CLOSE: f64 = 16.0;
const RADIUS: f64 = 8.0;
const SHADOW: f64 = 3.0;
const FONT: f32 = 12.5;
const LINE: f32 = FONT * 1.4;
const TITLE_FONT: f32 = 13.0;
/// Ô tích vuông cạnh chừng này, cách chữ chừng này.
const BOX: f64 = 12.0;
const BOX_GAP: f64 = 6.0;
/// Khoảng trống của một dòng trống, và lùi vào mỗi bậc gạch đầu dòng.
const GAP: f64 = 5.0;
const INDENT: f64 = 12.0;
/// Tờ mới chưa có chỗ: tìm chỗ trống theo cột từ mép phải (cách mép, cách nhau chừng này), dò xuống từng bước;
/// hết chỗ thì xếp lệch dần.
const MARGIN: f64 = 16.0;
const SPACING: f64 = 10.0;
const STEP: f64 = 8.0;
const CASCADE: f64 = 26.0;
/// Con trỏ đi quá chừng này (CSS pixel) từ lúc bấm thì là kéo, không phải bấm.
pub const DRAG_SLOP: f64 = 4.0;
const INK: Color = Color::hex(0x2a2340, 1.0);
const PAPER: Color = Color::hex(0xfffaf0, 1.0);
const MUTED: Color = Color::hex(0x7d7395, 1.0);
const HOT: Color = Color::hex(0xffe08a, 1.0);
const DONE: Color = Color::hex(0x5fbf8a, 1.0);
const FADE_SECONDS: f32 = 0.15;

/// Một dòng của tờ giấy (Markdown đã rút gọn).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    Text { text: String, bold: bool, muted: bool, indent: u8 },
    /// Ô tích ở dòng `source` (đếm từ 0) của chữ gốc.
    Check { text: String, done: bool, source: usize },
    Gap,
}

/// Phần của tờ giấy dưới con trỏ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Body,
    Close,
    /// Ô tích ở dòng này của chữ gốc.
    Check(usize),
}

/// Chữ Markdown thành các dòng của tờ giấy: dòng trống liền nhau gộp một, bỏ dòng trống đầu và cuối.
pub fn lines_of(markdown: &str) -> Vec<Line> {
    let mut out = Vec::new();
    let mut fence = false;
    for (i, raw) in markdown.split('\n').enumerate() {
        let raw = raw.trim_end_matches('\r');
        let trimmed = raw.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fence = !fence;
            continue;
        }
        if fence {
            out.push(Line::Text { text: raw.to_owned(), bold: false, muted: true, indent: 0 });
            continue;
        }
        if is_table_rule(trimmed) {
            continue;
        }
        let indent = u8::try_from((raw.len() - raw.trim_start().len()) / 2).unwrap_or(0).min(3);
        let line = if trimmed.is_empty() || is_rule(trimmed) {
            Line::Gap
        } else if let Some((done, text)) = check_item(raw) {
            Line::Check { text: plain(text), done, source: i }
        } else if let Some(text) = heading(trimmed) {
            Line::Text { text: plain(text), bold: true, muted: false, indent: 0 }
        } else if let Some(text) = ["- ", "* ", "+ "].iter().find_map(|b| trimmed.strip_prefix(b)) {
            Line::Text { text: format!("• {}", plain(text)), bold: false, muted: false, indent }
        } else if let Some((n, text)) = ordered(trimmed) {
            Line::Text { text: format!("{n}. {}", plain(text)), bold: false, muted: false, indent }
        } else if let Some(text) = trimmed.strip_prefix('>') {
            Line::Text { text: plain(text.trim_start()), bold: false, muted: true, indent: 0 }
        } else if trimmed.starts_with('|') {
            let cells: Vec<String> = trimmed.trim_matches('|').split('|').map(|c| plain(c.trim())).collect();
            Line::Text { text: cells.join("  ·  "), bold: false, muted: false, indent: 0 }
        } else {
            Line::Text { text: plain(trimmed.trim_end_matches('\\')), bold: false, muted: false, indent: 0 }
        };
        if line == Line::Gap && matches!(out.last(), None | Some(Line::Gap)) {
            continue;
        }
        out.push(line);
    }
    while out.last() == Some(&Line::Gap) {
        out.pop();
    }
    out
}

fn is_rule(line: &str) -> bool {
    let compact: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    compact.len() >= 3 && ['-', '*', '_'].iter().any(|&m| compact.chars().all(|c| c == m))
}

fn is_table_rule(line: &str) -> bool {
    line.starts_with('|') && line.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

fn heading(line: &str) -> Option<&str> {
    let hashes = line.chars().take_while(|&c| c == '#').count();
    (1..=6).contains(&hashes).then(|| line[hashes..].strip_prefix(' ')).flatten()
}

fn ordered(line: &str) -> Option<(&str, &str)> {
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    let rest = line.get(digits..)?;
    let text = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") "))?;
    (digits > 0 && digits <= 3).then(|| (&line[..digits], text))
}

/// Bỏ dấu Markdown trong một dòng: `**đậm**`, `*nghiêng*`, `~~gạch~~`, `` `code` ``, `[chữ](link)` thành chữ, `\*` thành
/// `*`.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\\' if i + 1 < chars.len() && chars[i + 1].is_ascii_punctuation() => {
                out.push(chars[i + 1]);
                i += 2;
                continue;
            }
            '!' if chars.get(i + 1) == Some(&'[') => {}
            '[' => {
                // `[chữ](link)`: giữ chữ, bỏ link.
                if let Some(close) = chars[i + 1..].iter().position(|&c| c == ']').map(|p| p + i + 1) {
                    if chars.get(close + 1) == Some(&'(') {
                        if let Some(end) = chars[close + 1..].iter().position(|&c| c == ')').map(|p| p + close + 1) {
                            out.extend(&chars[i + 1..close]);
                            i = end + 1;
                            continue;
                        }
                    }
                }
                out.push(c);
            }
            '*' | '_' | '~' | '`' => {
                // Dấu nhấn dính vào chữ thì bỏ; đứng một mình ("5 * 3") thì giữ.
                let prev = i.checked_sub(1).map(|p| chars[p]);
                let next = chars.get(i + 1).copied();
                let lone = prev.is_none_or(char::is_whitespace) && next.is_none_or(char::is_whitespace);
                if lone {
                    out.push(c);
                }
            }
            _ => out.push(c),
        }
        i += 1;
    }
    out.trim().to_owned()
}

/// Dòng đã dàn chữ: chỗ (CSS pixel, tính từ góc trên trái tờ giấy) và cỡ.
struct Row {
    y: f64,
    height: f64,
    layout: Option<IDWriteTextLayout>,
    x: f64,
    muted: bool,
    check: Option<(usize, bool)>,
}

/// Thứ quyết định hình của tờ giấy (đổi thì dàn chữ lại).
#[derive(Clone, PartialEq, Eq)]
struct Look {
    title: String,
    color: u32,
    text: String,
}

struct Card {
    id: String,
    layer: Layer,
    look: Look,
    /// Góc trên trái (CSS pixel của overlay).
    at: Point,
    /// Đã có chỗ (đã lưu, hay đã tìm chỗ trống); chưa thì `place` tìm.
    placed: bool,
    height: f64,
    title: Option<IDWriteTextLayout>,
    rows: Vec<Row>,
    /// Đã dàn chữ cho chừng này pixel màn hình mỗi CSS pixel.
    built: Option<f64>,
    /// Lần vẽ trước: phần đang sáng, pixel màn hình mỗi CSS pixel.
    drawn: Option<(Option<Part>, f64)>,
}

pub struct Stickies {
    group: Group,
    cards: Vec<Card>,
    hot: Option<(String, Part)>,
    /// Chỗ đặt từng tờ theo mã ghi chú (`stickies.json`).
    places: HashMap<String, (f64, f64)>,
    path: Option<PathBuf>,
}

impl Stickies {
    /// `path`: file lưu chỗ đặt (`None`: chỉ nhớ lúc chạy).
    pub fn new(gfx: &Gfx, path: Option<PathBuf>) -> Result<Self> {
        let places = path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|bytes| serde_json::from_slice::<HashMap<String, (f64, f64)>>(&bytes).ok())
            .unwrap_or_default();
        Ok(Self { group: gfx.group()?, cards: Vec::new(), hot: None, places, path })
    }

    /// Tạo lại trên thiết bị GPU mới (giữ chỗ đặt); gọi `sync` sau đó.
    pub fn rebuild(&mut self, gfx: &Gfx) -> Result<()> {
        self.cards.clear();
        self.hot = None;
        self.group = gfx.group()?;
        Ok(())
    }

    /// Hiện đúng các ghi chú đang dán trong `state`: thêm tờ mới, bỏ tờ đã gỡ, chữ đổi thì dàn lại.
    pub fn sync(&mut self, gfx: &Gfx, state: &NotesState, bounds: &Bounds) -> Result<()> {
        let wanted: Vec<_> = state.notes.iter().filter(|n| n.sticky).collect();
        let group = &self.group;
        self.cards.retain(|card| {
            let keep = wanted.iter().any(|n| n.id == card.id);
            if !keep {
                group.remove_layer(&card.layer);
            }
            keep
        });
        for note in wanted {
            let color = note
                .group
                .as_ref()
                .and_then(|id| state.groups.iter().find(|g| &g.id == id))
                .and_then(|g| u32::from_str_radix(g.color.trim_start_matches('#'), 16).ok())
                .unwrap_or(0x8ab4ff);
            let look = Look { title: note.title.trim().to_owned(), color, text: note.text.clone() };
            if let Some(card) = self.cards.iter_mut().find(|c| c.id == note.id) {
                if card.look != look {
                    card.look = look;
                    card.built = None;
                }
                continue;
            }
            // Chưa có chỗ đã lưu: tìm chỗ trống lúc đã biết chiều cao (`place`).
            let saved = self.places.get(&note.id).map(|&(x, y)| Point { x, y });
            let at = saved.unwrap_or(Point { x: bounds.right - WIDTH - MARGIN, y: bounds.top + MARGIN });
            let mut layer = gfx.layer(Some(&self.group))?;
            layer.set_visible(true)?;
            gfx.fade_in(&layer, FADE_SECONDS)?;
            self.cards.push(Card {
                id: note.id.clone(),
                layer,
                look,
                at,
                placed: saved.is_some(),
                height: 0.0,
                title: None,
                rows: Vec::new(),
                built: None,
                drawn: None,
            });
        }
        Ok(())
    }

    /// Dàn chữ (nếu cần), vẽ lại tờ nào đổi và đặt đúng chỗ, không ra khỏi `bounds`.
    pub fn place(&mut self, gfx: &Gfx, bounds: &Bounds, px: f64) -> Result<()> {
        for card in &mut self.cards {
            if card.built != Some(px) {
                card.build(gfx, px)?;
                card.drawn = None;
            }
        }
        // Tờ mới: chỗ trống đầu tiên không đè lên tờ nào đã có chỗ, rồi lưu lại.
        let mut placed_any = false;
        for i in 0..self.cards.len() {
            if self.cards[i].placed {
                continue;
            }
            let taken: Vec<(Point, f64)> =
                self.cards.iter().filter(|c| c.placed).map(|c| (c.at, c.height)).collect();
            let card = &mut self.cards[i];
            card.at = free_spot(&taken, card.height, bounds, i);
            card.placed = true;
            placed_any = true;
        }
        if placed_any {
            self.save_places();
        }
        for card in &mut self.cards {
            card.at = clamp(card.at, card.height, bounds);
            let hot = self.hot.as_ref().filter(|(id, _)| *id == card.id).map(|(_, part)| *part);
            let resized = card.layer.resize(
                gfx,
                (WIDTH * px).ceil() as u32,
                ((card.height + SHADOW) * px).ceil() as u32,
            )?;
            if resized || card.drawn != Some((hot, px)) {
                card.drawn = Some((hot, px));
                card.draw(hot, px)?;
            }
            card.layer.move_to((card.at.x * px).round() as f32, (card.at.y * px).round() as f32)?;
        }
        Ok(())
    }

    /// Tờ và phần dưới `point` (tờ trên cùng trước).
    pub fn hit(&self, point: Point) -> Option<(String, Part)> {
        self.cards.iter().rev().find_map(|card| card.hit(point).map(|part| (card.id.clone(), part)))
    }

    /// Đổi phần đang sáng; `true` nếu có đổi.
    pub fn set_hot(&mut self, hot: Option<(String, Part)>) -> bool {
        let changed = hot != self.hot;
        self.hot = hot;
        changed
    }

    /// Góc trên trái của tờ `id`.
    pub fn at(&self, id: &str) -> Option<Point> {
        self.cards.iter().find(|c| c.id == id).map(|c| c.at)
    }

    /// Đưa tờ `id` lên trên các tờ khác.
    pub fn raise(&mut self, id: &str) -> Result<()> {
        let Some(i) = self.cards.iter().position(|c| c.id == id) else {
            return Ok(());
        };
        let card = self.cards.remove(i);
        self.group.raise_layer(&card.layer)?;
        self.cards.push(card);
        Ok(())
    }

    /// Dời tờ `id` tới `at` (đang kéo); chưa lưu.
    pub fn move_to(&mut self, id: &str, at: Point, bounds: &Bounds) {
        if let Some(card) = self.cards.iter_mut().find(|c| c.id == id) {
            card.at = clamp(at, card.height, bounds);
        }
    }

    /// Lưu chỗ đặt của tờ `id` (thả chuột sau khi kéo).
    pub fn remember(&mut self, id: &str) {
        if self.at(id).is_some() {
            self.save_places();
        }
    }

    /// Ghi chỗ đặt của các tờ đang dán ra `stickies.json` (tờ đã gỡ xuống thì bỏ).
    fn save_places(&mut self) {
        self.places =
            self.cards.iter().filter(|c| c.placed).map(|c| (c.id.clone(), (c.at.x.round(), c.at.y.round()))).collect();
        let Some(path) = &self.path else {
            return;
        };
        let result = serde_json::to_vec(&self.places)
            .map_err(|e| tinyworld_backend::error::AppError::internal(e.to_string()))
            .and_then(|bytes| tinyworld_backend::storage::write_atomic(path, &bytes));
        if let Err(e) = result {
            log!("Không lưu được stickies.json: {e}");
        }
    }
}

/// Chỗ cho tờ cao `height` không đè lên tờ nào trong `taken` (góc trên trái, chiều cao): theo cột từ mép phải, dò từ
/// trên xuống. Hết chỗ thì xếp lệch theo thứ tự `index` từ góc trên phải.
fn free_spot(taken: &[(Point, f64)], height: f64, bounds: &Bounds, index: usize) -> Point {
    let overlaps = |x: f64, y: f64| {
        taken.iter().any(|(at, h)| {
            x < at.x + WIDTH + SPACING && at.x < x + WIDTH + SPACING && y < at.y + h + SPACING && at.y < y + height + SPACING
        })
    };
    let mut x = bounds.right - MARGIN - WIDTH;
    while x >= bounds.left + MARGIN {
        let mut y = bounds.top + MARGIN;
        while y + height + SHADOW <= bounds.floor - MARGIN {
            if !overlaps(x, y) {
                return Point { x, y };
            }
            y += STEP;
        }
        x -= WIDTH + SPACING;
    }
    let shift = (index % 10) as f64 * CASCADE;
    Point { x: bounds.right - MARGIN - WIDTH - shift, y: bounds.top + MARGIN + shift }
}

/// Giữ tờ giấy cao `height` nằm trọn trong `bounds`.
fn clamp(at: Point, height: f64, bounds: &Bounds) -> Point {
    let x = at.x.min(bounds.right - WIDTH).max(bounds.left);
    let y = at.y.min(bounds.floor - height - SHADOW).max(bounds.top);
    Point { x, y }
}

impl Card {
    fn content_x() -> f64 {
        BORDER + PAD
    }

    fn content_width() -> f64 {
        WIDTH - 2.0 * (BORDER + PAD)
    }

    /// Dàn chữ cho `px` pixel màn hình mỗi CSS pixel, tính chiều cao tờ giấy.
    fn build(&mut self, gfx: &Gfx, px: f64) -> Result<()> {
        let k = px as f32;
        let body = gfx.text_format(FONT * k, 400, LINE * k)?;
        let bold = gfx.text_format(FONT * k, 650, LINE * k)?;
        let head = gfx.text_format(TITLE_FONT * k, 700, TITLE_FONT * 1.35 * k)?;
        // Tiêu đề một dòng, dài quá thì "…".
        let title_width = Self::content_width() - CLOSE - 4.0;
        self.title = if self.look.title.is_empty() {
            None
        } else {
            let (layout, _, _) = gfx.layout(&self.look.title, &head, (title_width * px) as f32)?;
            unsafe {
                layout.SetWordWrapping(windows::Win32::Graphics::DirectWrite::DWRITE_WORD_WRAPPING_NO_WRAP)?;
                let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
                let sign = gfx.ellipsis(&head)?;
                layout.SetTrimming(&trimming, &sign)?;
            }
            Some(layout)
        };
        // Không có tiêu đề: chữ bắt đầu ngay hàng đầu, chừa chỗ cho nút × bên phải.
        let header_y = BORDER + STRIP + 4.0;
        let top = if self.title.is_some() { header_y + HEADER } else { header_y + 1.0 };
        let beside_close = |y: f64| if y < header_y + HEADER { CLOSE + 4.0 } else { 0.0 };
        let limit = MAX_HEIGHT - BORDER - PAD;
        let mut y = top;
        let mut rows = Vec::new();
        let lines = lines_of(&self.look.text);
        let mut cut = false;
        for line in &lines {
            let row = match line {
                Line::Gap => Row { y, height: GAP, layout: None, x: 0.0, muted: false, check: None },
                Line::Text { text, bold: strong, muted, indent } => {
                    let x = Self::content_x() + f64::from(*indent) * INDENT;
                    let width = Self::content_width() - f64::from(*indent) * INDENT - beside_close(y);
                    let format = if *strong { &bold } else { &body };
                    let (layout, _, h) = gfx.layout(text, format, (width * px) as f32)?;
                    Row { y, height: f64::from(h) / px, layout: Some(layout), x, muted: *muted, check: None }
                }
                Line::Check { text, done, source } => {
                    let x = Self::content_x() + BOX + BOX_GAP;
                    let width = Self::content_width() - BOX - BOX_GAP - beside_close(y);
                    let (layout, _, h) = gfx.layout(text, &body, (width * px) as f32)?;
                    Row { y, height: f64::from(h) / px, layout: Some(layout), x, muted: *done, check: Some((*source, *done)) }
                }
            };
            if y + row.height > limit {
                cut = true;
                break;
            }
            y += row.height;
            rows.push(row);
        }
        if cut {
            let (layout, _, h) = gfx.layout("…", &body, (Self::content_width() * px) as f32)?;
            let h = f64::from(h) / px;
            // Chừa chỗ cho "…": bỏ bớt dòng cuối nếu cần.
            while rows.last().is_some_and(|r| r.y + r.height + h > limit) {
                rows.pop();
            }
            let at = rows.last().map_or(top, |r| r.y + r.height);
            rows.push(Row { y: at, height: h, layout: Some(layout), x: Self::content_x(), muted: true, check: None });
            y = at + h;
        }
        self.height = (y + PAD + BORDER - 2.0).max(top + PAD + BORDER).ceil();
        self.rows = rows;
        self.built = Some(px);
        Ok(())
    }

    fn close_rect(&self) -> (f64, f64, f64, f64) {
        (WIDTH - BORDER - PAD - CLOSE + 4.0, BORDER + STRIP + 4.0 + (HEADER - CLOSE) / 2.0, CLOSE, CLOSE)
    }

    fn hit(&self, point: Point) -> Option<Part> {
        let (x, y) = (point.x - self.at.x, point.y - self.at.y);
        if !(0.0..=WIDTH).contains(&x) || !(0.0..=self.height).contains(&y) {
            return None;
        }
        let (cx, cy, cw, ch) = self.close_rect();
        if x >= cx - 3.0 && x <= cx + cw + 3.0 && y >= cy - 3.0 && y <= cy + ch + 3.0 {
            return Some(Part::Close);
        }
        let check = self.rows.iter().find_map(|row| {
            let (source, _) = row.check?;
            (y >= row.y && y < row.y + row.height && x >= BORDER && x <= WIDTH - BORDER).then_some(Part::Check(source))
        });
        Some(check.unwrap_or(Part::Body))
    }

    fn draw(&self, hot: Option<Part>, px: f64) -> Result<()> {
        let k = px as f32;
        let s = |v: f64| (v * px) as f32;
        let (w, h) = (WIDTH, self.height);
        let (r, g, b) = ((self.look.color >> 16) as u8, (self.look.color >> 8) as u8, self.look.color as u8);
        self.layer.draw(|canvas| {
            let ink = canvas.brush(INK)?;
            let paper = canvas.brush(PAPER)?;
            let muted = canvas.brush(MUTED)?;
            let light = canvas.brush(HOT)?;
            let done = canvas.brush(DONE)?;
            let strip = canvas.brush(Color::rgba(r, g, b, 1.0))?;
            let shadow = canvas.brush(Color::rgba(42, 35, 64, 0.3))?;
            let rounded = |x: f64, y: f64, w: f64, h: f64, radius: f64| D2D1_ROUNDED_RECT {
                rect: rect(s(x), s(y), s(w), s(h)),
                radiusX: s(radius),
                radiusY: s(radius),
            };
            unsafe {
                canvas.dc.FillRoundedRectangle(&rounded(0.0, SHADOW, w, h, RADIUS), &shadow);
                canvas.dc.FillRoundedRectangle(&rounded(0.0, 0.0, w, h, RADIUS), &ink);
                canvas.dc.FillRoundedRectangle(
                    &rounded(BORDER, BORDER, w - 2.0 * BORDER, h - 2.0 * BORDER, RADIUS - BORDER),
                    &paper,
                );
            }
            // Dải màu nhóm: bo theo góc trên, phần dưới vuông.
            canvas.push_clip(s(BORDER), s(BORDER), s(w - 2.0 * BORDER), s(STRIP));
            unsafe {
                canvas.dc.FillRoundedRectangle(
                    &rounded(BORDER, BORDER, w - 2.0 * BORDER, STRIP * 3.0, RADIUS - BORDER),
                    &strip,
                );
            }
            canvas.pop_clip();
            let header_y = BORDER + STRIP + 4.0;
            if let Some(title) = &self.title {
                canvas.text(title, s(Self::content_x()), s(header_y + 1.0), &ink);
            }
            // Nút ×: vòng tròn sáng lên khi con trỏ nằm trên.
            let (cx, cy, cw, _) = self.close_rect();
            let (mx, my, radius) = (cx + cw / 2.0, cy + cw / 2.0, cw / 2.0);
            if hot == Some(Part::Close) {
                canvas.fill_circle(s(mx), s(my), s(radius), &light);
            }
            let arm = radius * 0.42;
            canvas.line((s(mx - arm), s(my - arm)), (s(mx + arm), s(my + arm)), &ink, 1.6 * k);
            canvas.line((s(mx + arm), s(my - arm)), (s(mx - arm), s(my + arm)), &ink, 1.6 * k);
            for row in &self.rows {
                let Some(layout) = &row.layout else { continue };
                if let Some((source, checked)) = row.check {
                    if hot == Some(Part::Check(source)) {
                        let lit = rounded(BORDER + 3.0, row.y - 1.0, w - 2.0 * BORDER - 6.0, row.height + 2.0, 4.0);
                        unsafe { canvas.dc.FillRoundedRectangle(&lit, &light) };
                    }
                    let (bx, by) = (Self::content_x(), row.y + (f64::from(LINE) - BOX) / 2.0);
                    let frame = rounded(bx, by, BOX, BOX, 3.0);
                    unsafe {
                        if checked {
                            canvas.dc.FillRoundedRectangle(&frame, &done);
                        } else {
                            canvas.dc.FillRoundedRectangle(&frame, &paper);
                        }
                        canvas.dc.DrawRoundedRectangle(&frame, &ink, 1.4 * k, None);
                    }
                    if checked {
                        canvas.line((s(bx + 2.8), s(by + 6.2)), (s(bx + 5.0), s(by + 8.6)), &paper, 1.8 * k);
                        canvas.line((s(bx + 5.0), s(by + 8.6)), (s(bx + 9.4), s(by + 3.4)), &paper, 1.8 * k);
                    }
                }
                let brush = if row.muted { &muted } else { &ink };
                canvas.text(layout, s(row.x), s(row.y), brush);
                if row.check.is_some_and(|(_, checked)| checked) {
                    // Gạch ngang việc đã xong.
                    let mut metrics = windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_METRICS::default();
                    unsafe { layout.GetMetrics(&mut metrics)? };
                    if metrics.lineCount == 1 {
                        let mid = row.y + f64::from(LINE) / 2.0 + 0.5;
                        canvas.line((s(row.x), s(mid)), (s(row.x) + metrics.width, s(mid)), &muted, 1.2 * k);
                    }
                }
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(t: &str) -> Line {
        Line::Text { text: t.into(), bold: false, muted: false, indent: 0 }
    }

    #[test]
    fn markdown_thanh_dong_cua_to_giay() {
        let md = "# Đi chợ\n\n- [ ] **sữa** tươi\n- [x] trứng\n\n\n- rau\n  - cải\n1. một\n> nhớ mang túi\n---\n[link](https://a.b) và `code`\n";
        assert_eq!(
            lines_of(md),
            vec![
                Line::Text { text: "Đi chợ".into(), bold: true, muted: false, indent: 0 },
                Line::Gap,
                Line::Check { text: "sữa tươi".into(), done: false, source: 2 },
                Line::Check { text: "trứng".into(), done: true, source: 3 },
                Line::Gap,
                text("• rau"),
                Line::Text { text: "• cải".into(), bold: false, muted: false, indent: 1 },
                text("1. một"),
                Line::Text { text: "nhớ mang túi".into(), bold: false, muted: true, indent: 0 },
                Line::Gap,
                text("link và code"),
            ]
        );
    }

    #[test]
    fn giu_dau_khong_phai_markdown() {
        assert_eq!(plain("5 * 3 = 15"), "5 * 3 = 15");
        assert_eq!(plain("a\\*b"), "a*b");
        assert_eq!(plain("~~bỏ~~ _nghiêng_"), "bỏ nghiêng");
        assert_eq!(plain("[chưa đóng"), "[chưa đóng");
    }

    #[test]
    fn khoi_code_va_bang() {
        let md = "```\nlet a = **1**;\n```\n| a | b |\n|---|:-:|\n| 1 | 2 |";
        assert_eq!(
            lines_of(md),
            vec![
                Line::Text { text: "let a = **1**;".into(), bold: false, muted: true, indent: 0 },
                text("a  ·  b"),
                text("1  ·  2"),
            ]
        );
    }

    #[test]
    fn to_moi_tim_cho_trong_theo_cot() {
        let bounds = Bounds { left: 0.0, right: 1000.0, top: 0.0, floor: 600.0 };
        let first = free_spot(&[], 200.0, &bounds, 0);
        assert_eq!(first, Point { x: 1000.0 - MARGIN - WIDTH, y: MARGIN });
        let second = free_spot(&[(first, 200.0)], 200.0, &bounds, 1);
        assert_eq!(second.x, first.x, "cùng cột, bên dưới");
        assert!(second.y >= first.y + 200.0 + SPACING);
        // Cột đầy thì sang cột bên trái.
        let third = free_spot(&[(first, 200.0), (second, 200.0)], 200.0, &bounds, 2);
        assert_eq!(third.x, first.x - WIDTH - SPACING);
    }

    #[test]
    fn khong_ra_khoi_man_hinh() {
        let bounds = Bounds { left: 0.0, right: 1000.0, top: 0.0, floor: 600.0 };
        assert_eq!(clamp(Point { x: 950.0, y: -20.0 }, 100.0, &bounds), Point { x: 1000.0 - WIDTH, y: 0.0 });
        assert_eq!(clamp(Point { x: -5.0, y: 590.0 }, 100.0, &bounds), Point { x: 0.0, y: 600.0 - 100.0 - SHADOW });
    }
}
