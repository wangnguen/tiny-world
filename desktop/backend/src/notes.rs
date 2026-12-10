//! Ghi chú (cửa sổ Ghi chú, nút 📝 cạnh pet, `/ghichu` trong tab Giao việc): ghi chú chia theo nhóm có màu, lưu ở
//! `notes.json` trong thư mục dữ liệu. Cửa sổ Ghi chú đọc cả bộ (`get_notes`), sửa xong gửi lại cả bộ (`save_notes`);
//! tab Giao việc thêm nhanh một ghi chú (`add`). "Xuất .md" ghi cả bộ ra `Tài liệu\TinyWorld\notes.md`.
//!
//! Chữ của ghi chú là Markdown (cửa sổ Ghi chú sửa kiểu Word bằng Tiptap): `- [ ] việc` là một ô tích. Bộ ghi chú lưu
//! trước khi đổi sang Markdown (`format` < `FORMAT`) là chữ thường, dòng `[ ] việc` là ô tích: đọc vào thì đổi một lần
//! (`plain_to_markdown`).

use crate::error::{AppError, AppResult};
use crate::storage::write_atomic;
use pulldown_cmark::{Event, Parser, Tag};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Giữ tối đa chừng này ghi chú, chừng này nhóm; mỗi ghi chú dài tối đa chừng này ký tự.
pub const MAX_NOTES: usize = 500;
pub const MAX_GROUPS: usize = 20;
pub const MAX_TEXT: usize = 10_000;
pub const MAX_IMAGE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_IMAGE_SIDE: u32 = 1600;
const IMAGE_DIR: &str = "notes-images";
/// Bản định dạng chữ của ghi chú: 2 là Markdown.
pub const FORMAT: u32 = 2;
const MAX_TITLE: usize = 120;
const MAX_GROUP_NAME: usize = 30;
/// Màu cho nhóm mới, lần lượt (cửa sổ Ghi chú cho đổi màu).
pub const GROUP_COLORS: [&str; 8] = ["#7fd8be", "#ffb86b", "#8ab4ff", "#ff8fab", "#c3a6ff", "#ffe066", "#6ee7f2", "#b5e48c"];

/// Một nhóm ghi chú, khớp `NoteGroup` trong packages/core.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteGroup {
    pub id: String,
    pub name: String,
    /// Màu dạng `#rrggbb`.
    pub color: String,
}

/// Một ghi chú, khớp `Note` trong packages/core.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    /// Mã nhóm; `None` là chưa xếp nhóm.
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub text: String,
    /// Ghim lên đầu danh sách.
    #[serde(default)]
    pub pinned: bool,
    /// Dán lên màn hình: overlay vẽ thành tờ giấy nhớ (`native/src/stickies.rs`, chỗ đặt lưu ở `stickies.json`).
    #[serde(default)]
    pub sticky: bool,
    /// Lúc tạo, lúc sửa (ms Unix).
    pub created: i64,
    pub updated: i64,
}

/// Cả bộ ghi chú, khớp `NotesState` trong packages/core.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotesState {
    /// Bản định dạng chữ (`FORMAT`); thiếu là bộ cũ, chữ thường.
    #[serde(default)]
    pub format: u32,
    #[serde(default)]
    pub groups: Vec<NoteGroup>,
    #[serde(default)]
    pub notes: Vec<Note>,
}

impl NotesState {
    /// Cắt bớt cho đúng giới hạn, bỏ nhóm không có thật khỏi ghi chú, bỏ trùng mã.
    fn clean(mut self) -> Self {
        self.format = FORMAT;
        self.groups.truncate(MAX_GROUPS);
        for group in &mut self.groups {
            group.name = clip(group.name.trim(), MAX_GROUP_NAME);
            if !is_color(&group.color) {
                group.color = GROUP_COLORS[0].to_owned();
            }
        }
        let mut seen = std::collections::HashSet::new();
        self.groups.retain(|group| !group.id.is_empty() && seen.insert(group.id.clone()));
        let mut seen = std::collections::HashSet::new();
        self.notes.retain(|note| !note.id.is_empty() && seen.insert(note.id.clone()));
        self.notes.truncate(MAX_NOTES);
        let groups: Vec<String> = self.groups.iter().map(|g| g.id.clone()).collect();
        for note in &mut self.notes {
            note.title = clip(&note.title, MAX_TITLE);
            note.text = clip(&note.text, MAX_TEXT);
            if note.group.as_ref().is_some_and(|id| !groups.contains(id)) {
                note.group = None;
            }
        }
        self
    }
}

fn clip(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

fn is_color(color: &str) -> bool {
    color.len() == 7 && color.starts_with('#') && color[1..].chars().all(|c| c.is_ascii_hexdigit())
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

/// Mã mới, không trùng trong `taken`.
fn new_id(prefix: &str, taken: impl Fn(&str) -> bool) -> String {
    let base = now_ms();
    (0..)
        .map(|n| format!("{prefix}{base:x}{n}"))
        .find(|id| !taken(id))
        .unwrap_or_else(|| format!("{prefix}{base:x}"))
}

/// Bỏ dấu, chữ thường để so tên nhóm ("Mua sắm" và "mua sam" là một).
fn fold(text: &str) -> String {
    crate::assistant::fold_vi(text).replace(' ', "")
}

/// Kho ghi chú: đọc lúc mở app, ghi file mỗi lần đổi.
pub struct NotesStore {
    path: PathBuf,
    state: Mutex<StoredNotes>,
    image_writes: Mutex<()>,
}

struct StoredNotes {
    state: NotesState,
    // Chặn bộ ghi chú cũ từ cửa sổ Ghi chú lưu trễ và làm sống lại ghi chú đã xoá ngoài màn hình.
    removed: HashSet<String>,
}

impl NotesStore {
    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join("notes.json");
        let read = std::fs::read(&path).ok().and_then(|bytes| serde_json::from_slice::<NotesState>(&bytes).ok());
        let old = read.as_ref().is_some_and(|state| state.format < FORMAT);
        // Chỉ dọn ảnh khi đọc được bộ ghi chú: file hỏng mà dọn theo bộ rỗng thì mất hết ảnh.
        let prune = read.is_some();
        let state = read
            .map(|mut state| {
                if state.format < FORMAT {
                    for note in &mut state.notes {
                        note.text = plain_to_markdown(&note.text);
                    }
                }
                state.clean()
            })
            .unwrap_or_else(|| NotesState { format: FORMAT, ..NotesState::default() });
        let store = Self {
            path,
            state: Mutex::new(StoredNotes { state, removed: HashSet::new() }),
            image_writes: Mutex::new(()),
        };
        if old {
            if let Err(e) = store.write(&store.get()) {
                log!("Không lưu được notes.json sau khi đổi sang Markdown: {e}");
            }
        }
        if prune {
            store.prune_images();
        }
        store
    }

    /// Xoá ảnh trong `notes-images/` không ghi chú nào dùng (ảnh đã xoá khỏi chữ, ghi chú đã xoá). Chỉ gọi lúc mở app:
    /// lúc đang chạy, ảnh vừa dán còn chờ cửa sổ Ghi chú lưu chữ nên chưa ghi chú nào nhắc tới.
    fn prune_images(&self) {
        let dir = self.data_dir().join(IMAGE_DIR);
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return;
        };
        let used: HashSet<String> = self.get().notes.iter().flat_map(|note| image_references(&note.text)).collect();
        let _writing = self.image_writes.lock().unwrap_or_else(|e| e.into_inner());
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let reference = format!("{IMAGE_DIR}/{name}");
            if is_note_image_reference(&reference) && !used.contains(&reference) {
                if let Err(e) = std::fs::remove_file(entry.path()) {
                    log!("Không xoá được ảnh ghi chú thừa {name}: {e}");
                }
            }
        }
    }

    pub fn get(&self) -> NotesState {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).state.clone()
    }

    /// Thay cả bộ (cửa sổ Ghi chú vừa sửa), lưu file. Trả về bộ đã cắt cho đúng giới hạn.
    pub fn save(&self, next: NotesState) -> AppResult<NotesState> {
        let mut stored = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.save_locked(&mut stored, next)
    }

    fn save_locked(&self, stored: &mut StoredNotes, mut next: NotesState) -> AppResult<NotesState> {
        next.notes.retain(|note| !stored.removed.contains(&note.id));
        let next = next.clean();
        self.write(&next)?;
        stored.state = next.clone();
        Ok(next)
    }

    pub fn remove(&self, id: &str) -> AppResult<()> {
        let mut stored = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let mut next = stored.state.clone();
        next.notes.retain(|note| note.id != id);
        if next.notes.len() != stored.state.notes.len() {
            self.save_locked(&mut stored, next)?;
        }
        stored.removed.insert(id.to_owned());
        Ok(())
    }

    /// Thêm nhanh một ghi chú (tab Giao việc) vào nhóm tên `group` (chưa có thì tạo), lên đầu danh sách. `None` nếu
    /// chữ rỗng.
    pub fn add(&self, text: &str, group: Option<&str>) -> AppResult<Option<Note>> {
        let text = clip(&plain_to_markdown(text.trim()), MAX_TEXT);
        if text.is_empty() {
            return Ok(None);
        }
        let mut stored = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let mut state = stored.state.clone();
        let group = group.map(str::trim).filter(|name| !name.is_empty()).map(|name| {
            let wanted = fold(name);
            if let Some(found) = state.groups.iter().find(|g| fold(&g.name) == wanted) {
                return found.id.clone();
            }
            let id = new_id("g", |id| state.groups.iter().any(|g| g.id == id));
            let color = GROUP_COLORS[state.groups.len() % GROUP_COLORS.len()].to_owned();
            state.groups.push(NoteGroup { id: id.clone(), name: clip(name, MAX_GROUP_NAME), color });
            id
        });
        let now = now_ms();
        let id = new_id("n", |id| stored.removed.contains(id) || state.notes.iter().any(|n| n.id == id));
        let note = Note { id, group, title: String::new(), text, pinned: false, sticky: false, created: now, updated: now };
        state.notes.insert(0, note.clone());
        self.save_locked(&mut stored, state)?;
        Ok(Some(note))
    }

    /// Sửa ghi chú mã `id` bằng `change` (tờ dán trên màn hình: tích ô, gỡ xuống), đổi lúc sửa, lưu. `None` nếu không
    /// có ghi chú đó.
    pub fn patch(&self, id: &str, change: impl FnOnce(&mut Note)) -> AppResult<Option<NotesState>> {
        let mut stored = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let mut state = stored.state.clone();
        let Some(note) = state.notes.iter_mut().find(|n| n.id == id) else {
            return Ok(None);
        };
        change(note);
        note.updated = now_ms().max(note.updated + 1);
        self.save_locked(&mut stored, state).map(Some)
    }

    /// Ghi cả bộ ra file Markdown `path` (theo nhóm, ghi chú ghim trước).
    pub fn export(&self, path: &Path) -> AppResult<()> {
        let markdown = to_markdown(&self.get());
        let dir = path.parent().unwrap_or_else(|| Path::new("."));
        std::fs::create_dir_all(dir)?;
        let _writing = self.image_writes.lock().unwrap_or_else(|e| e.into_inner());
        let mut copied = HashSet::new();
        for event in Parser::new(&markdown) {
            if let Event::Start(Tag::Image { dest_url, .. }) = event {
                if let Some(target) = note_image_path(dir, &dest_url).filter(|path| copied.insert(path.clone())) {
                    std::fs::create_dir_all(dir.join(IMAGE_DIR))?;
                    write_atomic(&target, &read_note_image(self.data_dir(), &dest_url)?)?;
                }
            }
        }
        write_atomic(path, markdown.as_bytes())
    }

    /// Ảnh PNG cùng nội dung dùng chung một file, kể cả khi dán ở nhiều ghi chú.
    pub fn store_image(&self, png: &[u8]) -> AppResult<String> {
        let hash = Sha256::digest(png);
        let reference = format!("{IMAGE_DIR}/{hash:x}.png");
        let dir = self.data_dir();
        let _writing = self.image_writes.lock().unwrap_or_else(|e| e.into_inner());
        std::fs::create_dir_all(dir.join(IMAGE_DIR))?;
        write_atomic(&dir.join(&reference), png)?;
        Ok(reference)
    }

    pub fn read_image(&self, reference: &str) -> AppResult<Vec<u8>> {
        read_note_image(self.data_dir(), reference)
    }

    fn data_dir(&self) -> &Path {
        self.path.parent().unwrap_or_else(|| Path::new("."))
    }

    fn write(&self, state: &NotesState) -> AppResult<()> {
        let bytes = serde_json::to_vec_pretty(state).map_err(|e| AppError::internal(e.to_string()))?;
        write_atomic(&self.path, &bytes)
    }
}

/// Ảnh ghi chú (`notes-images/…`) có trong chữ Markdown `text`.
fn image_references(text: &str) -> Vec<String> {
    Parser::new(text)
        .filter_map(|event| match event {
            Event::Start(Tag::Image { dest_url, .. }) if is_note_image_reference(&dest_url) => Some(dest_url.into_string()),
            _ => None,
        })
        .collect()
}

fn note_image_path(dir: &Path, reference: &str) -> Option<PathBuf> {
    is_note_image_reference(reference).then(|| dir.join(reference))
}

pub fn is_note_image_reference(reference: &str) -> bool {
    reference.strip_prefix(IMAGE_DIR)
        .and_then(|tail| tail.strip_prefix('/'))
        .and_then(|tail| tail.strip_suffix(".png"))
        .is_some_and(|hash| hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()))
}

pub fn read_note_image(dir: &Path, reference: &str) -> AppResult<Vec<u8>> {
    let bad_image = || AppError::bad_request(crate::i18n::t("errors.noteImage"));
    let path = note_image_path(dir, reference).ok_or_else(bad_image)?;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?.take((MAX_IMAGE_BYTES + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(bad_image());
    }
    Ok(bytes)
}

/// Cả bộ ghi chú dạng Markdown: mỗi nhóm một mục `##`, chưa xếp nhóm để cuối; mỗi ghi chú một mục `###` (không có tiêu
/// đề thì chỉ có chữ, cách ghi chú trước bằng `---`). Tiêu đề theo ngôn ngữ đang dùng.
pub fn to_markdown(state: &NotesState) -> String {
    let mut out = format!("# {}\n", crate::i18n::t("notes.title"));
    let mut sections: Vec<(Option<&str>, Option<String>)> =
        state.groups.iter().map(|g| (Some(g.id.as_str()), Some(g.name.clone()))).collect();
    sections.push((None, None));
    for (group, name) in sections {
        let mut notes: Vec<&Note> = state.notes.iter().filter(|n| n.group.as_deref() == group).collect();
        if notes.is_empty() {
            continue;
        }
        notes.sort_by_key(|n| !n.pinned);
        out.push_str(&format!("\n## {}\n", name.unwrap_or_else(|| crate::i18n::t("notes.ungrouped"))));
        for (i, note) in notes.into_iter().enumerate() {
            let text = note.text.trim();
            if !note.title.trim().is_empty() {
                out.push_str(&format!("\n### {}\n\n{text}\n", note.title.trim()));
            } else {
                out.push_str(&format!("{}\n{text}\n", if i > 0 { "\n---\n" } else { "" }));
            }
        }
    }
    out
}

/// `- [ ] việc`, `- [x] việc` (cả `*`, `+` hay kiểu cũ không có gạch đầu dòng): ô tích (đã tích chưa) và chữ.
pub fn check_item(line: &str) -> Option<(bool, &str)> {
    let line = line.trim_start();
    let line = ["- ", "* ", "+ "].iter().find_map(|bullet| line.strip_prefix(bullet)).unwrap_or(line);
    let (done, rest) = match line.strip_prefix("[ ]") {
        Some(rest) => (false, rest),
        None => (true, line.strip_prefix("[x]").or_else(|| line.strip_prefix("[X]"))?),
    };
    Some((done, rest.trim()))
}

/// Tích (hay bỏ tích) ô ở dòng `line` (đếm từ 0) của `text`, giống `toggleCheck` trong packages/core; dòng đó không
/// phải ô tích thì trả lại nguyên `text`.
pub fn toggle_check(text: &str, line: usize) -> String {
    let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
    let Some(current) = lines.get(line) else {
        return text.to_owned();
    };
    let Some((done, _)) = check_item(current) else {
        return text.to_owned();
    };
    let next = if done {
        let mark = if current.contains("[X]") && !current.contains("[x]") { "[X]" } else { "[x]" };
        current.replacen(mark, "[ ]", 1)
    } else {
        current.replacen("[ ]", "[x]", 1)
    };
    lines[line] = next;
    lines.join("\n")
}

/// Chữ thường (ghi chú cũ, `/ghichu`) thành Markdown: ô tích `[ ] việc` thành `- [ ] việc`, dòng khác giữ nguyên và
/// vẫn xuống dòng như lúc gõ (hai dấu cách cuối dòng); hết danh sách ô tích thì cách một dòng để chữ sau không dính vào ô
/// cuối.
pub fn plain_to_markdown(text: &str) -> String {
    let mut out = String::new();
    let mut prev: Option<bool> = None;
    for line in text.lines() {
        let item = check_item(line);
        let is_item = item.is_some();
        match prev {
            Some(was_item) if was_item != is_item => out.push_str("\n\n"),
            Some(true) => out.push('\n'),
            Some(false) => out.push_str("  \n"),
            None => {}
        }
        match item {
            Some((done, item)) => out.push_str(&format!("- [{}] {item}", if done { 'x' } else { ' ' })),
            None => out.push_str(line.trim_end()),
        }
        prev = Some(is_item);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tinyworld-notes-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn them_nhanh_vao_nhom_theo_ten_khong_dau() {
        let dir = dir("add");
        let store = NotesStore::load(&dir);
        store.add("sữa", Some("Mua sắm")).unwrap();
        store.add("trứng", Some("mua sam")).unwrap();
        store.add("  ", None).unwrap();
        let state = store.get();
        assert_eq!(state.groups.len(), 1, "cùng một nhóm");
        assert_eq!(state.notes.len(), 2, "chữ rỗng thì không thêm");
        assert_eq!(state.notes[0].text, "trứng", "mới lên đầu");
        // Mở lại vẫn còn.
        assert_eq!(NotesStore::load(&dir).get(), state);
        store.add("[ ] sữa", None).unwrap();
        assert_eq!(store.get().notes[0].text, "- [ ] sữa", "ô tích gõ kiểu cũ thành Markdown");
    }

    #[test]
    fn luu_thi_bo_nhom_khong_co_that_va_ma_trung() {
        let store = NotesStore::load(&dir("save"));
        let note = |id: &str, group: Option<&str>| Note {
            id: id.into(),
            group: group.map(Into::into),
            title: String::new(),
            text: "x".into(),
            pinned: false,
            sticky: false,
            created: 1,
            updated: 1,
        };
        let saved = store
            .save(NotesState {
                format: FORMAT,
                groups: vec![NoteGroup { id: "g1".into(), name: "Việc".into(), color: "đỏ".into() }],
                notes: vec![note("a", Some("g1")), note("a", None), note("b", Some("mất"))],
            })
            .unwrap();
        assert_eq!(saved.notes.len(), 2);
        assert_eq!(saved.notes[1].group, None, "nhóm không có thật");
        assert_eq!(saved.groups[0].color, GROUP_COLORS[0], "màu sai thì về màu đầu");
    }

    #[test]
    fn xuat_markdown_theo_nhom() {
        let state = NotesState {
            format: FORMAT,
            groups: vec![NoteGroup { id: "g".into(), name: "Mua sắm".into(), color: "#ffffff".into() }],
            notes: vec![
                Note { id: "1".into(), group: Some("g".into()), title: String::new(), text: "- [ ] sữa\n- [x] trứng".into(), pinned: false, sticky: false, created: 0, updated: 0 },
                Note { id: "2".into(), group: None, title: "Ý tưởng".into(), text: "cá mập".into(), pinned: true, sticky: false, created: 0, updated: 0 },
            ],
        };
        let md = to_markdown(&state);
        assert!(md.contains("## Mua sắm\n\n- [ ] sữa\n- [x] trứng\n"), "{md}");
        assert_eq!(check_item("  [x] trứng "), Some((true, "trứng")));
        assert_eq!(check_item("[] không phải"), None);
        assert_eq!(check_item("- [ ] sữa"), Some((false, "sữa")));
        assert_eq!(check_item("- việc"), None);
        assert_eq!(toggle_check("a\n- [ ] sữa\n- [X] rau", 1), "a\n- [x] sữa\n- [X] rau");
        assert_eq!(toggle_check("a\n- [ ] sữa\n- [X] rau", 2), "a\n- [ ] sữa\n- [ ] rau");
        assert_eq!(toggle_check("a", 0), "a");
        assert_eq!(toggle_check("a", 5), "a");
        assert!(md.contains("### Ý tưởng\n\ncá mập\n"), "{md}");
        assert_eq!(
            plain_to_markdown("[ ] trứng\n[x] rau\nnhớ mang túi\nvề sớm"),
            "- [ ] trứng\n- [x] rau\n\nnhớ mang túi  \nvề sớm"
        );
    }

    #[test]
    fn bo_cu_doi_sang_markdown_mot_lan() {
        let dir = dir("migrate");
        let old = r#"{"groups":[],"notes":[{"id":"a","group":null,"title":"","text":"[ ] sữa\nnhớ mua","pinned":false,"created":1,"updated":1}]}"#;
        std::fs::write(dir.join("notes.json"), old).unwrap();
        let state = NotesStore::load(&dir).get();
        assert_eq!(state.format, FORMAT);
        assert_eq!(state.notes[0].text, "- [ ] sữa\n\nnhớ mua");
        // Đã ghi lại: đọc lần nữa không đổi thêm.
        assert_eq!(NotesStore::load(&dir).get(), state);
    }

    #[test]
    fn anh_ghi_chu_xuat_cung_markdown() {
        let dir = dir("images");
        let store = NotesStore::load(&dir);
        let bytes = b"attachment";
        let reference = store.store_image(bytes).unwrap();
        assert_eq!(store.store_image(bytes).unwrap(), reference);
        assert_eq!(store.read_image(&reference).unwrap(), bytes);
        assert!(store.read_image("notes-images/../notes.json").is_err());
        let note = store.add("Ảnh", None).unwrap().unwrap();
        store.patch(&note.id, |note| note.text = format!("![Ảnh]({reference})")).unwrap();

        let exported = dir.join("export");
        let markdown = exported.join("notes.md");
        store.export(&markdown).unwrap();
        assert!(std::fs::read_to_string(&markdown).unwrap().contains(&reference));
        assert_eq!(std::fs::read(exported.join(reference)).unwrap(), bytes);
    }

    #[test]
    fn mo_app_don_anh_khong_ghi_chu_nao_dung() {
        let dir = dir("prune");
        let store = NotesStore::load(&dir);
        let kept = store.store_image(b"kept").unwrap();
        let in_table = store.store_image(b"table").unwrap();
        let orphan = store.store_image(b"orphan").unwrap();
        let note = store.add("Ảnh", None).unwrap().unwrap();
        store
            .patch(&note.id, |note| note.text = format!("- [ ] ![a]({kept})\n\n| A |\n| --- |\n| ![b]({in_table}) |"))
            .unwrap();
        std::fs::write(dir.join(IMAGE_DIR).join("ghi-chu-cua-toi.txt"), "giữ").unwrap();

        NotesStore::load(&dir);
        assert!(dir.join(&kept).exists());
        assert!(dir.join(&in_table).exists());
        assert!(!dir.join(&orphan).exists());
        assert!(dir.join(IMAGE_DIR).join("ghi-chu-cua-toi.txt").exists(), "chỉ xoá file đúng dạng ảnh ghi chú");

        // notes.json hỏng: không dọn gì cả.
        std::fs::write(dir.join("notes.json"), "{hỏng").unwrap();
        NotesStore::load(&dir);
        assert!(dir.join(&kept).exists());
    }

    #[test]
    fn bo_cu_luu_tre_khong_khoi_phuc_ghi_chu_da_xoa() {
        let dir = dir("remove");
        let store = NotesStore::load(&dir);
        let kept = store.add("Giữ lại", None).unwrap().unwrap();
        let removed = store.add("Xoá đi", None).unwrap().unwrap();
        let stale = store.get();
        store.remove(&removed.id).unwrap();
        store.remove(&removed.id).unwrap();
        assert_eq!(store.save(stale).unwrap().notes, vec![kept.clone()]);
        assert_eq!(NotesStore::load(&dir).get().notes, vec![kept]);
    }
}
