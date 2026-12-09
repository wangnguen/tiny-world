//! Thế giới pet sống (`world.ts`): địa hình, các pet, số ngẫu nhiên chung, con trỏ, ngày/đêm, giới hạn nói chuyện.

use super::fishing::{self, Env, FishEvent, Phase, Pond, Session};
use super::math::clamp;
use super::pet::{Facing, Goal, Pet, PetMut, PetOptions, PetState};
use super::rng::Rng;
use super::snapshot::{WorldSnapshot, SNAPSHOT_VERSION};
use super::terrain::{Bounds, Terrain};
use super::tuning as t;
use super::{Lang, Point, Rect, Remap, WindowInfo};

/// Hai màn hình lệch nhau chừng này (CSS pixel, do làm tròn DPI) vẫn tính là giáp mép.
const EDGE_SLACK: f64 = 2.0;
/// Các con chạy theo sang màn hình mới: con ở gần mép sang trước, con ở xa sang sau. Xuất hiện ngoài mép cách mép
/// `FOLLOW_SCALE` lần khoảng cách cũ tới mép (tối đa `FOLLOW_MAX` px, chạy vào mất khoảng 3 giây), hai con cách nhau
/// ít nhất `FOLLOW_GAP` lần bề ngang pet để không chồng lên nhau.
const FOLLOW_SCALE: f64 = 0.15;
const FOLLOW_MAX: f64 = 320.0;
const FOLLOW_GAP: f64 = 0.8;

#[derive(Debug, Clone)]
pub struct World {
    pub pets: Vec<Pet>,
    pub rng: Rng,
    /// Hệ số tốc độ đi/chạy của mọi pet (Settings).
    pub speed: f64,
    pub terrain: Terrain,
    /// Vùng làm việc của các màn hình khác, toạ độ của overlay này (`ScreenInfo::neighbors`).
    pub neighbors: Vec<Rect>,
    /// Con trỏ chuột (CSS pixel của overlay), `None` khi chưa biết.
    pub cursor: Option<Point>,
    /// Đang là ban đêm (theo giờ máy hoặc thời tiết thật): đi chậm hơn, buồn ngủ sớm hơn.
    pub night: bool,
    /// Người dùng đang gõ phím: không nói câu cho vui, không làm gì nổi bật.
    pub busy: bool,
    /// Cho pet nói câu cho vui (Settings): tắt thì `chat` không nói gì.
    pub chatter: bool,
    /// Im lặng (tray): không nói câu cho vui, ít tự đi lại (`QUIET_CALM`).
    pub quiet: bool,
    /// Ngôn ngữ của câu pet tự nói (chào nhau).
    pub lang: Lang,
    /// Số giây (lúc vòng lặp chạy) kể từ câu nói cho vui gần nhất của cả nhóm. Mở app thì chờ nửa `CHAT_GAP`.
    since_chat: f64,
    next_uid: u32,
    /// Bật góc câu cá (Settings): pet có khi tự ra góc trái mặt đất ngồi câu.
    pub fishing: bool,
    /// Giờ, trời, ngày âm lịch ở thành phố đã chọn: cá nào ra.
    pub fish_env: Env,
    /// Buổi câu đang diễn ra (mỗi lúc chỉ một con câu).
    pub session: Option<Session>,
    /// Chuyện trong buổi câu từ lần app đọc trước (cho pet nói, lưu sổ cá).
    pub fish_events: Vec<FishEvent>,
    /// Pet được gọi đi câu (khay, xem thử): rảnh tay là đi ngay.
    pub(super) fish_call: Option<u32>,
    /// Giỏ cá đầy: không đi câu cho tới khi người chơi bán bớt.
    pub basket_full: bool,
    /// Cỡ góc câu so với cỡ gốc: theo cỡ pet trong Cài đặt (`set_pond_scale`).
    pond_scale: f64,
    /// Việc đi bấm mở icon trên màn hình đang chờ pet xuống mặt đất để đi.
    pub(super) icon_task: Option<IconTask>,
    /// Mã các việc đi bấm icon vừa hoàn thành (pet đã chạy/nhảy chạm tới icon), để overlay thực thi lệnh mở.
    pub completed_tasks: Vec<u64>,
}

/// Một việc đi bấm mở icon trên màn hình (chế độ `OpenMode::Walk`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IconTask {
    pub id: u64,
    pub uid: u32,
    pub x: f64,
    pub y: f64,
    /// `true`: icon nằm trên Desktop phía trên mặt đất; `false`: icon dưới Taskbar.
    pub desktop: bool,
}

/// Kết quả của Đi câu cá trong khay, cho app cho pet thứ `i` nói.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FishCall {
    /// Câu cá đang tắt trong Cài đặt.
    Off(usize),
    /// Giỏ cá đầy, phải bán bớt đã.
    Full(usize),
    /// Pet đi câu.
    Going(usize),
    /// Đang câu hoặc đang đi ra ao: thôi câu.
    Stopped(usize),
    /// Không có pet nào đi được.
    Nobody,
}

impl World {
    pub fn new(bounds: Bounds, seed: u64) -> Self {
        Self {
            pets: Vec::new(),
            rng: Rng::new(seed),
            speed: 1.0,
            terrain: Terrain::empty(bounds),
            neighbors: Vec::new(),
            cursor: None,
            night: false,
            busy: false,
            chatter: true,
            quiet: false,
            lang: Lang::Vi,
            since_chat: t::CHAT_GAP / 2.0,
            next_uid: 1,
            fishing: false,
            fish_env: Env::default(),
            session: None,
            fish_events: Vec::new(),
            fish_call: None,
            basket_full: false,
            pond_scale: 1.0,
            icon_task: None,
            completed_tasks: Vec::new(),
        }
    }

    pub fn bounds(&self) -> Bounds {
        self.terrain.bounds
    }

    /// Pet thứ `i`, kèm cả thế giới để làm gì đó với nó.
    pub fn pet(&mut self, i: usize) -> PetMut<'_> {
        PetMut { w: self, i }
    }

    /// Chỗ của pet `uid` trong `pets`, `None` nếu đã bị bỏ.
    pub fn index_of(&self, uid: u32) -> Option<usize> {
        self.pets.iter().position(|pet| pet.uid() == uid)
    }

    /// Hệ số tốc độ đi, chạy, leo: Settings, ban đêm chậm hơn.
    pub fn pace(&self) -> f64 {
        self.speed * if self.night { t::NIGHT_PACE } else { 1.0 }
    }

    /// Thêm pet đứng trên mặt đất; `x` bị kẹp lại để cả con nằm trong màn hình. Trả về chỗ của nó trong `pets`.
    pub fn spawn(&mut self, options: PetOptions) -> usize {
        let b = self.bounds();
        let half = options.width / 2.0;
        let x = clamp(options.x, b.left + half, b.right - half);
        // State đầu tiên không chạy `enter`, nên tự chọn thời lượng đứng.
        let planned = self.rng.range(t::IDLE_TIME.0, t::IDLE_TIME.1);
        let mut pet = Pet::new(options, x, b.floor, self.next_uid, planned);
        self.next_uid += 1;
        // Con mới vào nhóm: tính chung đồng hồ "không đụng tới" với cả nhóm (`step`).
        if let Some(peer) = self.pets.first() {
            pet.since_interaction = peer.since_interaction;
        }
        self.pets.push(pet);
        self.pets.len() - 1
    }

    /// Bỏ pet `id` (bớt nhân vật trong Settings).
    pub fn remove(&mut self, id: &str) {
        if let Some(index) = self.pets.iter().position(|pet| pet.id == id) {
            let pet = self.pets.remove(index);
            // Con được gọi đi câu bị bỏ: thôi gọi, không thì khay cứ hiện Thôi câu cá mà không con nào đi.
            if self.fish_call == Some(pet.uid()) {
                self.fish_call = None;
            }
        }
    }

    /// Chỉ có một con thì được tự đi sang màn hình khác. Cả nhóm dùng chung một overlay, nên có từ 2 con trở lên thì
    /// chỉ sang khi bị kéo hoặc ném, các con còn lại chạy theo (`PetMut::join_from`).
    pub fn wander(&self) -> bool {
        self.pets.len() < 2
    }

    /// Người dùng click ở chỗ khác trên màn hình: các con đang ngủ đều thức dậy.
    pub fn wake_all(&mut self) {
        for i in 0..self.pets.len() {
            self.pet(i).wake();
        }
    }

    /// Pet thứ `i` nói một câu cho vui: cả nhóm `CHAT_GAP` giây mới nói một câu (tối đa 4 câu mỗi giờ), không nói lúc
    /// người dùng đang gõ phím, lúc pet đang ngủ hay đang biến mất, lúc tắt `chatter`, lúc Im lặng. Trả về `true` nếu
    /// đã nói.
    pub fn chat(&mut self, i: usize, text: &str) -> bool {
        if !self.chatter || self.quiet || self.busy || self.since_chat < t::CHAT_GAP {
            return false;
        }
        let pet = &mut self.pets[i];
        if pet.state() == PetState::Sleep {
            return false;
        }
        self.since_chat = 0.0;
        pet.say(text, t::SPEECH_TIME);
        true
    }

    /// Cửa sổ trên màn hình vừa đổi (xếp từ trên xuống theo thứ tự chồng): dựng lại địa hình, pet đang đứng trên cửa
    /// sổ nào thì đi theo cửa sổ đó. Pet phản ứng với cửa sổ bị kéo lại gần và cửa sổ vừa bị đóng hẳn (`closed`, kèm
    /// khung lúc còn hiện).
    pub fn set_windows(&mut self, windows: Vec<WindowInfo>, closed: &[WindowInfo]) {
        let terrain = Terrain::new(self.bounds(), windows.clone());
        let before = std::mem::replace(&mut self.terrain, terrain);
        for i in 0..self.pets.len() {
            self.pet(i).follow();
            for w in &windows {
                // Lệch dưới 1 pixel là do làm tròn (đổi DPI), không phải bị kéo.
                if let Some(old) = before.window(w.id) {
                    if (old.x - w.rect.x).abs() >= 1.0 || (old.y - w.rect.y).abs() >= 1.0 {
                        self.pet(i).window_moved(w.id, &old, &w.rect);
                    }
                }
            }
            for w in closed {
                self.pet(i).window_closed(w.id, &w.rect);
            }
        }
    }

    /// Overlay vừa sang màn hình khác, hoặc màn hình đổi độ phân giải, DPI, taskbar. `remap` đổi toạ độ cũ (pet, cửa
    /// sổ, con trỏ) sang toạ độ mới; danh sách cửa sổ theo toạ độ mới sẽ tới ngay sau đó.
    pub fn set_screen(&mut self, bounds: Bounds, neighbors: Vec<Rect>, remap: Option<Remap>) {
        let map = |r: Rect| match remap {
            Some(m) => Rect { x: r.x * m.scale + m.x, y: r.y * m.scale + m.y, width: r.width * m.scale, height: r.height * m.scale },
            None => r,
        };
        let windows = self.terrain.windows.iter().map(|w| WindowInfo { id: w.id, rect: map(w.rect) }).collect();
        self.terrain = Terrain::new(bounds, windows);
        self.neighbors = neighbors;
        if let (Some(m), Some(cursor)) = (remap, self.cursor) {
            self.cursor = Some(Point { x: cursor.x * m.scale + m.x, y: cursor.y * m.scale + m.y });
        }
        if let Some(m) = remap {
            for i in 0..self.pets.len() {
                self.pet(i).remap(&m);
            }
        }
        // Overlay sang màn hình khác theo một con (bị kéo, ném sang): con nào còn nằm ngoài màn hình mới (ở màn hình
        // cũ) thì chạy theo, vào từ mép phía màn hình cũ. Màn hình đổi tại chỗ (DPI, taskbar) thì pet vẫn nằm trong
        // màn hình, chỉ đứng lên mặt đất mới.
        let mut followers: Vec<(usize, Facing, f64)> = Vec::new();
        for i in 0..self.pets.len() {
            let pet = &self.pets[i];
            let away = if remap.is_some() && pet.crossing.is_none() && pet.state() != PetState::Dragged {
                self.outside(pet)
            } else {
                None
            };
            match away {
                Some((side, distance)) => followers.push((i, side, distance)),
                None => self.pet(i).rebound(),
            }
        }
        // Chỉ thôi câu khi chính con đang câu nằm ngoài màn hình mới (overlay sang màn hình khác). Đổi DPI, độ phân
        // giải, taskbar tại chỗ thì vẫn câu tiếp, ao theo toạ độ mới.
        let fisher = self.session.as_ref().filter(|s| s.phase != Phase::End).map(|s| s.uid);
        let left = fisher.is_some_and(|uid| followers.iter().any(|&(i, _, _)| self.pets[i].uid() == uid));
        self.relayout_fishing(left);
        followers.sort_by(|a, b| a.2.total_cmp(&b.2));
        let mut behind = [f64::NEG_INFINITY; 2];
        for (i, side, distance) in followers {
            let slot = usize::from(side > 0);
            let at = (distance * FOLLOW_SCALE).min(FOLLOW_MAX).max(behind[slot] + self.pets[i].width * FOLLOW_GAP);
            self.pet(i).join_from(side, at);
            behind[slot] = at;
        }
    }

    /// Pet nằm ngoài màn hình về phía nào (-1: bên trái, 1: bên phải) và cách mép đó bao xa; `None` nếu vẫn ở trong.
    fn outside(&self, pet: &Pet) -> Option<(Facing, f64)> {
        let b = self.bounds();
        if pet.x < b.left {
            return Some((-1, b.left - pet.x));
        }
        if pet.x > b.right {
            return Some((1, pet.x - b.right));
        }
        None
    }

    /// Chỉ đổi các màn hình bên cạnh pet đi sang được (màn hình đang có app toàn màn hình thì bỏ ra), giữ nguyên địa hình.
    pub fn set_neighbors(&mut self, neighbors: Vec<Rect>) {
        self.neighbors = neighbors;
    }

    /// Mép `side` của màn hình có giáp màn hình khác ở độ cao `y` không: pet đi hoặc bay sang được.
    pub fn exit(&self, side: Facing, y: f64) -> bool {
        let b = self.bounds();
        self.neighbors.iter().any(|n| {
            let edge = if side > 0 { n.x - b.right } else { b.left - (n.x + n.width) };
            edge.abs() <= EDGE_SLACK && y >= n.y && y < n.y + n.height
        })
    }

    /// Con trỏ vừa di chuyển (CSS pixel của overlay).
    pub fn move_cursor(&mut self, x: f64, y: f64) {
        self.cursor = Some(Point { x, y });
    }

    /// Các cửa sổ đang che một phần pet thứ `i` (pet đứng trên cửa sổ nằm dưới chúng).
    pub fn occluders(&self, i: usize) -> Vec<Rect> {
        let pet = &self.pets[i];
        let Some(mount) = pet.mount else {
            return Vec::new();
        };
        let left = pet.x - pet.width;
        let right = pet.x + pet.width;
        let top = pet.y - pet.height * 1.5;
        let bottom = pet.y + 1.0;
        (self.terrain.above(mount.id).iter())
            .filter(|r| r.x < right && r.x + r.width > left && r.y < bottom && r.y + r.height > top)
            .copied()
            .collect()
    }

    /// Mọi pet đều đang ngủ, không con nào đang nói: không có gì chuyển động, overlay có thể dừng vòng lặp vẽ.
    pub fn resting(&self) -> bool {
        self.pets.iter().all(|pet| pet.state() == PetState::Sleep && pet.speech.is_none())
    }

    pub fn step(&mut self, dt: f64) {
        self.since_chat += dt;
        for i in 0..self.pets.len() {
            self.pet(i).step(dt);
        }
        self.step_fishing(dt);
        // Đồng hồ "không đụng tới" tính chung cả nhóm: click, kéo con nào cũng tính, nên cả nhóm cùng buồn ngủ và lần
        // lượt đi ngủ. Cả nhóm ngủ thì overlay dừng hẳn vòng lặp vẽ (`resting`).
        if self.pets.len() < 2 {
            return;
        }
        let since = self.pets.iter().map(|pet| pet.since_interaction).fold(f64::INFINITY, f64::min);
        for pet in &mut self.pets {
            pet.since_interaction = since;
        }
    }

    // Câu cá.

    /// Pet đang câu, đang đi ra ao, hoặc đã được gọi đi câu (khay đổi thành Thôi câu cá).
    pub fn fisher(&self) -> Option<u32> {
        self.session
            .as_ref()
            .filter(|s| s.phase != Phase::End)
            .map(|s| s.uid)
            .or(self.fish_call.filter(|&uid| self.index_of(uid).is_some()))
    }

    /// Con nên đi câu: con đang đứng, đi lại dưới đất trước, rồi con đang làm gì đó dưới đất, con ở trên cửa sổ, con
    /// đang ngủ. Không lấy con đang bị kéo hay đang nghe chat.
    fn fish_candidate(&self) -> Option<usize> {
        (self.pets.iter().enumerate())
            .filter_map(|(i, p)| {
                let rank = match p.state() {
                    PetState::Dragged => return None,
                    _ if p.listening.is_some() => return None,
                    PetState::Sleep => 3,
                    _ if p.mount.is_some() => 2,
                    PetState::Idle | PetState::Walk | PetState::Run => 0,
                    _ => 1,
                };
                Some((rank, i))
            })
            .min()
            .map(|(_, i)| i)
    }

    /// Ao vừa có đột biến: nên nhắc người chơi đi câu (đang bật câu cá, giỏ còn chỗ, chưa ai câu). Pet không tự đi.
    pub fn fishing_idle(&self) -> bool {
        self.fishing && !self.basket_full && self.fisher().is_none()
    }

    /// Chỗ ngồi câu và ao cho pet rộng `width` (góc trái mặt đất).
    pub fn fish_layout(&self, width: f64) -> (f64, Pond) {
        let b = self.bounds();
        fishing::layout(b.left, b.right, b.floor, width, self.pond_scale)
    }

    /// Đổi cỡ góc câu theo cỡ pet (Cài đặt, 0.5–2), gọi sau khi pet đã đổi cỡ: buổi câu đang diễn ra dời ao, chỗ ngồi
    /// theo cỡ mới.
    pub fn set_pond_scale(&mut self, scale: f64) {
        self.pond_scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
        self.relayout_fishing(false);
    }

    /// Bật, tắt câu cá (Settings). Tắt thì buổi đang câu mờ dần, pet đứng dậy.
    pub fn set_fishing(&mut self, on: bool) {
        self.fishing = on;
        if !on {
            self.end_fishing();
        }
    }

    /// Khay: Đi câu cá / Thôi câu cá. Chưa ai câu thì gọi một con đi ngay (đang ngủ thì dậy, đang ở trên cửa sổ thì
    /// xuống trước); đang câu hay đang đi ra ao thì thôi.
    pub fn request_fishing(&mut self) -> FishCall {
        if let Some(uid) = self.fisher() {
            self.end_fishing();
            return self.index_of(uid).map_or(FishCall::Nobody, FishCall::Stopped);
        }
        self.call_fishing()
    }

    /// Gọi một con đi câu ngay (khay, Xem thử đột biến); đã có con đang câu hay đang đi thì thôi (`Nobody`).
    pub fn call_fishing(&mut self) -> FishCall {
        if self.fisher().is_some() {
            return FishCall::Nobody;
        }
        let Some(i) = self.fish_candidate() else {
            return FishCall::Nobody;
        };
        if !self.fishing {
            return FishCall::Off(i);
        }
        if self.basket_full {
            return FishCall::Full(i);
        }
        self.fish_call = Some(self.pets[i].uid());
        self.pet(i).heed_call();
        FishCall::Going(i)
    }

    /// Người dùng bấm vào pet thứ `i`: đang câu thì giật cần (cá đang cắn) hoặc làm cá sợ. Trả về `true` nếu đã xử
    /// lý, `false` thì pet phản ứng như bị chọc.
    pub fn fish_click(&mut self, i: usize) -> bool {
        let uid = self.pets[i].uid();
        match self.session.as_mut().filter(|s| s.uid == uid && s.phase != Phase::End) {
            Some(session) => session.click(&mut self.rng, &mut self.fish_events),
            None => false,
        }
    }

    /// Người dùng bấm vào ao ở `x`: thả câu vào đó (trúng bóng cá thì con đó bơi lại); đang kéo co, cá đang cắn thì
    /// như bấm vào pet.
    pub fn fish_pond(&mut self, x: f64) -> bool {
        match self.session.as_mut().filter(|s| !matches!(s.phase, Phase::End | Phase::Travel)) {
            Some(session) => {
                session.press_pond(x, &mut self.rng, &mut self.fish_events);
                true
            }
            None => false,
        }
    }

    /// Thôi câu: ao mờ dần, pet đứng dậy (đang đi ra ao thì thôi đi).
    pub fn end_fishing(&mut self) {
        self.fish_call = None;
        let Some(session) = self.session.as_mut().filter(|s| s.phase != Phase::End) else {
            return;
        };
        session.stop();
        let uid = session.uid;
        if let Some(i) = self.index_of(uid) {
            let pet = &mut self.pets[i];
            pet.fishing = false;
            if matches!(pet.goal, Some(Goal::Fish { .. })) {
                pet.goal = None;
                pet.planned = 0.0;
            }
        }
        self.fish_events.push(FishEvent::End { uid });
    }

    /// Mặt đất đổi chỗ (taskbar tự ẩn, DPI): ao và chỗ ngồi theo mặt đất mới. `moved`: con đang câu đã ra ngoài màn
    /// hình mới (overlay sang màn hình khác), thôi câu.
    fn relayout_fishing(&mut self, moved: bool) {
        let Some(uid) = self.session.as_ref().map(|s| s.uid) else {
            return;
        };
        let Some(i) = self.index_of(uid).filter(|_| !moved) else {
            self.end_fishing();
            return;
        };
        let (spot, pond) = self.fish_layout(self.pets[i].width);
        if let Some(session) = &mut self.session {
            session.relayout(spot, pond);
        }
        if self.pets[i].fishing && self.pets[i].mount.is_none() {
            self.pets[i].x = spot;
        }
    }

    fn step_fishing(&mut self, dt: f64) {
        let Some(uid) = self.session.as_ref().map(|s| s.uid) else {
            return;
        };
        let fisher = self.index_of(uid);
        let travel = self.session.as_ref().is_some_and(|s| s.phase == Phase::Travel);
        // Pet bị kéo đi, rơi, đi chỗ khác, đi mãi không tới: thôi câu.
        let seated = fisher.is_some_and(|i| {
            let pet = &self.pets[i];
            if travel {
                return matches!(pet.goal, Some(Goal::Fish { .. })) && matches!(pet.state(), PetState::Walk | PetState::Run);
            }
            let spot = self.session.as_ref().map_or(pet.x, |s| s.spot);
            pet.fishing
                && pet.mount.is_none()
                && (pet.x - spot).abs() < 2.0
                && matches!(pet.state(), PetState::Perch | PetState::React | PetState::Idle)
        });
        if !seated {
            self.end_fishing();
        }
        let Some(mut session) = self.session.take() else {
            return;
        };
        let before = (session.phase, self.fish_events.len());
        session.step(dt, &mut self.rng, &self.fish_env, &mut self.fish_events);
        let caught = self.fish_events[before.1..].iter().find_map(|e| match e {
            FishEvent::Caught { catch, .. } => Some(*catch),
            _ => None,
        });
        let ended = session.phase == Phase::End && before.0 != Phase::End;
        let done = session.done();
        if !done {
            self.session = Some(session);
        }
        if let Some(i) = fisher.filter(|_| seated) {
            // Được cá: nhảy lên mừng (cá hiếm thì nhảy thêm), rồi lại ngồi cầm cần (`hop`).
            if let Some(catch) = caught {
                let tier = fishing::TABLE.fish[catch.species].tier;
                let hops = u32::from(matches!(tier, fishing::Tier::Epic | fishing::Tier::Legend));
                self.pet(i).cheer_catch(hops);
            }
            if ended {
                self.pets[i].fishing = false;
                self.fish_events.push(FishEvent::End { uid });
                    }
        }
    }

    pub fn snapshot(&self) -> WorldSnapshot {
        WorldSnapshot { version: SNAPSHOT_VERSION, pets: self.pets.iter().map(Pet::snapshot).collect() }
    }

    /// Giao cho một pet rảnh nhất chạy (hoặc bật nhảy) tới vị trí icon `(x, y)` để mở ứng dụng / trang web.
    /// Trả về chỉ số của pet được giao việc; `None` nếu không có pet nào rảnh (tất cả đang bị kéo).
    pub fn send_to_icon(&mut self, id: u64, x: f64, y: f64, desktop: bool) -> Option<usize> {
        let i = (self.pets.iter().enumerate())
            .filter_map(|(i, p)| {
                let rank = match p.state() {
                    PetState::Dragged => return None,
                    _ if p.fishing => 4,
                    _ if p.listening.is_some() => 3,
                    PetState::Sleep => 2,
                    _ if p.mount.is_some() => 1,
                    PetState::Idle | PetState::Walk | PetState::Run => 0,
                    _ => 1,
                };
                Some((rank, i))
            })
            .min()
            .map(|(_, i)| i)?;

        if let Some(prev) = self.icon_task.take() {
            self.completed_tasks.push(prev.id);
        }
        self.icon_task = Some(IconTask {
            id,
            uid: self.pets[i].uid(),
            x,
            y,
            desktop,
        });
        self.pet(i).heed_icon_task();
        Some(i)
    }

    /// Con `uid` đang chạy đi mở app, trang web (việc giao).
    pub fn on_icon_task(&self, uid: u32) -> bool {
        self.icon_task.as_ref().is_some_and(|task| task.uid == uid)
    }
}
