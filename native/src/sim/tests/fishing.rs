//! Câu cá: ra góc trái ngồi câu, có cá, bấm giật, bị kéo đi thì thôi, tắt thì không bao giờ đi câu.

use super::*;
use crate::sim::fishing::{FishEvent, Phase, SPOT_MARGIN};
use crate::sim::world::FishCall;
use crate::sim::Remap;

fn fisher(seed: u64, x: f64) -> World {
    let mut world = group(&[x], seed, BOUNDS);
    world.set_fishing(true);
    world
}

fn seated(world: &World) -> bool {
    world.session.as_ref().is_some_and(|s| s.uid == world.pets[0].uid()) && world.pets[0].state() == PetState::Perch
}

#[test]
fn bam_di_cau_thi_pet_ra_goc_trai_ngoi_cau() {
    let mut world = fisher(1, 800.0);
    world.request_fishing();
    assert!(run_until(&mut world, 30.0, seated), "không ra tới góc câu");
    let pet = &world.pets[0];
    assert_eq!(pet.x, SPOT_MARGIN + 30.0);
    assert_eq!(pet.y, BOUNDS.floor);
    assert_eq!(pet.facing, 1);
    assert!(pet.fishing);
    let events = std::mem::take(&mut world.fish_events);
    assert_eq!(events, [FishEvent::Start { uid: pet.uid(), called: true }]);
}

#[test]
fn bam_di_cau_thi_ao_hien_ngay_luc_pet_con_dang_di() {
    let mut world = fisher(1, 1200.0);
    assert_eq!(world.request_fishing(), FishCall::Going(0));
    run(&mut world, 0.5);
    let session = world.session.as_ref().expect("chưa thấy ao lúc pet đang đi");
    assert_eq!(session.phase, Phase::Travel);
    assert!(matches!(world.pets[0].state(), PetState::Walk | PetState::Run));
    assert!(world.fisher().is_some());
    assert!(run_until(&mut world, 30.0, seated));
    assert!(matches!(world.session.as_ref().unwrap().phase, Phase::Cast | Phase::Wait { .. }));
}

#[test]
fn bam_lan_nua_thi_thoi_cau_ca_luc_dang_di_lan_luc_dang_ngoi() {
    // Đang đi ra ao: bấm lần nữa thì thôi, ao mờ đi, pet không ngồi xuống.
    let mut world = fisher(2, 1200.0);
    world.request_fishing();
    run(&mut world, 1.0);
    assert_eq!(world.request_fishing(), FishCall::Stopped(0));
    assert!(world.fisher().is_none());
    run(&mut world, 3.0);
    assert!(world.session.is_none());
    assert!(!run_until(&mut world, 20.0, seated));
    // Đang ngồi câu: bấm thì đứng dậy.
    let mut world = fisher(3, 300.0);
    world.request_fishing();
    assert!(run_until(&mut world, 30.0, seated));
    assert_eq!(world.request_fishing(), FishCall::Stopped(0));
    assert!(!world.pets[0].fishing);
    // Bấm lại thì đi câu tiếp.
    run(&mut world, 3.0);
    assert_eq!(world.request_fishing(), FishCall::Going(0));
    assert!(run_until(&mut world, 30.0, seated));
}

#[test]
fn dang_ngu_hay_dang_o_tren_cua_so_van_di_ngay() {
    let mut world = fisher(4, 900.0);
    world.pets[0].since_interaction = 1e6;
    assert!(run_until(&mut world, 120.0, |w| w.pets[0].state() == PetState::Sleep && w.session.is_none()));
    assert_eq!(world.request_fishing(), FishCall::Going(0));
    run(&mut world, 0.3);
    assert!(world.session.is_some(), "đang ngủ được gọi mà không đi ngay");
    assert!(run_until(&mut world, 30.0, seated));
}

#[test]
fn ngoi_cau_ca_buoi_roi_tu_dung_day() {
    let mut world = fisher(2, 300.0);
    world.request_fishing();
    assert!(run_until(&mut world, 30.0, seated));
    let mut events = Vec::new();
    let mut cheered = false;
    let done = run_until(&mut world, 420.0, |w| {
        cheered |= w.pets[0].state() == PetState::React;
        w.session.is_none()
    });
    events.append(&mut world.fish_events);
    assert!(done, "buổi câu không kết thúc");
    assert!(events.iter().any(|e| matches!(e, FishEvent::Caught { .. })));
    assert!(matches!(events.last(), Some(FishEvent::End { .. })));
    assert!(cheered, "được cá mà không nhảy mừng");
    assert!(!world.pets[0].fishing);
    // Câu xong thì đứng dậy đi lại như thường.
    run(&mut world, 15.0);
    assert_ne!(world.pets[0].state(), PetState::Perch);
}

#[test]
fn bam_vao_pet_luc_ca_can_thi_giat_duoc_ca() {
    let mut world = fisher(3, 200.0);
    world.request_fishing();
    assert!(run_until(&mut world, 30.0, seated));
    assert!(run_until(&mut world, 120.0, |w| w.session.as_ref().is_some_and(|s| s.biting())));
    world.fish_events.clear();
    assert!(world.fish_click(0));
    run(&mut world, 1.0);
    assert!(world.fish_events.iter().any(|e| matches!(e, FishEvent::Caught { .. })));
}

#[test]
fn keo_pet_di_thi_thoi_cau() {
    let mut world = fisher(4, 200.0);
    world.request_fishing();
    assert!(run_until(&mut world, 30.0, seated));
    // Chờ ao hiện hẳn rồi mới kéo (kéo ngay lúc vừa ngồi thì ao chưa kịp hiện, mờ hết luôn).
    run(&mut world, 2.0);
    drop_at(&mut world, 0, 600.0, 400.0, 0.0, 0.0);
    world.step(DT);
    assert!(!world.pets[0].fishing);
    assert!(world.session.as_ref().is_some_and(|s| s.phase == Phase::End));
    assert!(world.fish_events.iter().any(|e| matches!(e, FishEvent::End { .. })));
    run(&mut world, 3.0);
    assert!(world.session.is_none(), "ao không mờ hết");
}

#[test]
fn tat_cau_ca_thi_khong_bao_gio_tu_di_cau() {
    let mut world = group(&[500.0], 5, BOUNDS);
    assert_eq!(world.request_fishing(), FishCall::Off(0));
    simulate(&mut world, 1800.0, |w, _| assert!(w.session.is_none()));
}

#[test]
fn bat_cau_ca_nhung_khong_goi_thi_khong_tu_di_cau() {
    // Pet chỉ đi câu khi người chơi gọi (khay): để lâu, qua cả lúc buồn ngủ, vẫn không con nào tự ra ao.
    for seed in 1..=5 {
        let mut world = fisher(seed, 600.0);
        assert!(!run_until(&mut world, 1800.0, |w| w.session.is_some() || w.fisher().is_some()));
    }
}

#[test]
fn doi_dpi_luc_dang_cau_thi_van_cau_tiep() {
    // 100% → 150%, rồi 150% → 200%: toạ độ CSS nhỏ lại còn 2/3, rồi 3/4; pet vẫn ngồi câu, ao theo mặt đất mới.
    let mut world = fisher(6, 200.0);
    world.request_fishing();
    assert!(run_until(&mut world, 30.0, seated));
    for scale in [2.0 / 3.0, 0.75] {
        let b = world.bounds();
        let bounds = Bounds { left: b.left * scale, right: b.right * scale, top: b.top * scale, floor: b.floor * scale };
        world.set_screen(bounds, Vec::new(), Some(Remap { scale, x: 0.0, y: 0.0 }));
        let session = world.session.as_ref().unwrap();
        assert_ne!(session.phase, Phase::End);
        assert_eq!(session.pond.floor, bounds.floor);
        run(&mut world, 2.0);
        assert!(world.pets[0].fishing, "{scale}");
        assert_ne!(world.session.as_ref().unwrap().phase, Phase::End);
    }
}

#[test]
fn doi_co_pet_luc_dang_cau_thi_ao_to_nho_theo() {
    let mut world = fisher(6, 200.0);
    world.request_fishing();
    assert!(run_until(&mut world, 30.0, seated));
    let width = world.session.as_ref().unwrap().pond;
    let width = width.right - width.left;
    for k in [2.0, 0.5, 1.0] {
        world.set_pond_scale(k);
        let session = world.session.as_ref().unwrap();
        assert_ne!(session.phase, Phase::End);
        assert_eq!(session.pond.scale, k);
        assert!((session.pond.right - session.pond.left - width * k).abs() < 1e-6, "{k}");
        assert_eq!(world.pets[0].x, session.spot);
        run(&mut world, 2.0);
        assert!(world.pets[0].fishing, "{k}");
    }
}

#[test]
fn mat_dat_doi_thi_ao_theo_mat_dat_moi() {
    let mut world = fisher(6, 200.0);
    world.request_fishing();
    assert!(run_until(&mut world, 30.0, seated));
    let floor = 660.0;
    world.set_screen(Bounds { floor, ..BOUNDS }, Vec::new(), None);
    let session = world.session.as_ref().unwrap();
    assert_eq!(session.pond.floor, floor);
    assert_eq!(world.pets[0].y, floor);
    run(&mut world, 1.0);
    assert!(world.pets[0].fishing);
}

#[test]
fn gio_day_thi_khong_di_cau_ban_bot_thi_di_duoc() {
    let mut world = fisher(7, 500.0);
    world.basket_full = true;
    assert_eq!(world.request_fishing(), FishCall::Full(0));
    simulate(&mut world, 1800.0, |w, _| assert!(w.session.is_none(), "giỏ đầy mà vẫn đi câu"));
    world.basket_full = false;
    assert_eq!(world.request_fishing(), FishCall::Going(0));
}

#[test]
fn dang_o_tren_hay_dang_leo_cua_so_duoc_goi_thi_van_ra_ao() {
    for seed in 1..=20 {
        let mut world = fisher(seed, 500.0);
        world.set_windows(vec![win(1, 350.0, 300.0, 400.0, 400.0)], &[]);
        stand_on(&mut world, 0, 500.0, 300.0);
        run(&mut world, f64::from(seed as u32) * 0.7);
        let before = world.pets[0].state();
        assert_eq!(world.request_fishing(), FishCall::Going(0));
        assert!(run_until(&mut world, 60.0, seated), "seed {seed}: đang {before:?} trên cửa sổ, được gọi mà không ra ao (đang {:?}, gọi {:?})", world.pets[0].state(), world.fisher());
    }
}


#[test]
fn con_duoc_goi_di_cau_bi_bo_thi_khay_khong_ket_o_thoi_cau_ca() {
    let mut world = group(&[300.0, 700.0], 5, BOUNDS);
    world.set_fishing(true);
    world.pets[0].since_interaction = 1e6;
    world.pets[1].since_interaction = 1e6;
    assert!(run_until(&mut world, 120.0, |w| w.pets.iter().all(|p| p.state() == PetState::Sleep)));
    let FishCall::Going(i) = world.request_fishing() else { panic!("không gọi được con nào") };
    let id = world.pets[i].id.clone();
    world.session = None;
    world.remove(&id);
    assert_eq!(world.fisher(), None);
    assert!(matches!(world.request_fishing(), FishCall::Going(_)));
}
