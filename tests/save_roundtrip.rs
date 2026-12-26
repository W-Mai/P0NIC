//! Persistence round-trip: records and settings written by one application are
//! restored by a second application opened on the same file.

use std::fs;
use std::path::{Path, PathBuf};

use mirui::core::model::ModelHandle;
use mirui::core::persistence::PersistenceStatus;
use mirui::core::storage::{FileStorage, Storage, StorageHandle};
use mirui::core::time::mock;
use mirui::prelude::*;
use p0nic::data::{CharacterId, ItemId, WAVE_COUNT};
use p0nic::i18n::Lang;
use p0nic::install_with_storage;
use p0nic::model::Screen;
use p0nic::save;
use p0nic::sim::MetaState;

/// A save file inside a fresh directory under the system temp directory.
fn temp_save(name: &str) -> PathBuf {
    let mut dir = std::env::temp_dir();
    dir.push(format!("p0nic-save-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create the temp directory");
    dir.join("save.bin")
}

fn open(path: &Path) -> Option<StorageHandle> {
    Some(
        FileStorage::open(path)
            .expect("open the save file")
            .into_handle(),
    )
}

fn best_wave_of(save: &p0nic::save::SaveHandle, character: CharacterId) -> u16 {
    save.best_waves()[character as usize]
}

#[test]
fn records_and_language_survive_a_restart() {
    let _clock = mock::install();
    mock::set_ms(0);
    let path = temp_save("restart");
    {
        let mut app = App::headless(400, 225);
        let game = install_with_storage(&mut app, open(&path));
        let save = game.read(|state| state.save.clone());
        game.set_lang(Lang::En);
        save.record_run(CharacterId::Mage, 7, 120, false);
        save.record_run(CharacterId::Mage, 3, 40, false);
        save.record_run(CharacterId::Tank, WAVE_COUNT, 900, true);
        assert_eq!(app.persistence().status(&save), PersistenceStatus::Pending);

        // The autosave the game relies on: half a second of frames.
        mock::advance_ms(600);
        app.tick();
        assert_eq!(app.persistence().status(&save), PersistenceStatus::Clean);
        assert!(path.exists(), "autosave wrote no file");
    }
    {
        let mut app = App::headless(400, 225);
        let game = install_with_storage(&mut app, open(&path));
        let save = game.read(|state| state.save.clone());

        let mut expected = [0_u16; CharacterId::COUNT];
        expected[CharacterId::Mage as usize] = 7;
        expected[CharacterId::Tank as usize] = WAVE_COUNT as u16;
        assert_eq!(save.best_waves(), expected);
        assert_eq!(save.total_kills(), 1060);
        assert_eq!(save.runs(), 3);
        assert_eq!(save.victories(), 1);
        assert_eq!(save.lang(), Lang::En as u8);
        assert_eq!(save.volume(), 80);
        assert!(save.shake());
        // The restored language reached the I18n resource and the game model.
        assert_eq!(game.lang(), Lang::En);
    }
    let _ = fs::remove_dir_all(path.parent().expect("temp directory"));
}

#[test]
fn an_explicit_save_restores_without_a_frame() {
    let path = temp_save("explicit");
    {
        let mut app = App::headless(400, 225);
        let game = install_with_storage(&mut app, open(&path));
        let save = game.read(|state| state.save.clone());
        save.record_run(CharacterId::Ranger, 12, 77, false);
        save.set_volume(35);
        save.set_shake(false);
        save.set_transform_cine(false);
        app.persistence().save(&save).expect("explicit save");
    }
    {
        let mut app = App::headless(400, 225);
        let game = install_with_storage(&mut app, open(&path));
        let save = game.read(|state| state.save.clone());
        assert_eq!(best_wave_of(&save, CharacterId::Ranger), 12);
        assert_eq!(save.total_kills(), 77);
        assert_eq!(save.runs(), 1);
        assert_eq!(save.victories(), 0);
        assert_eq!(save.volume(), 35);
        assert!(!save.shake());
        assert!(!save.transform_cine());
        assert!(!p0nic::settings::transform_cine());
    }
    let _ = fs::remove_dir_all(path.parent().expect("temp directory"));
}

/// The title's collection screens read the live meta, so a restart has to put
/// the save's snapshot in place without a run being started.
#[test]
fn a_restart_shows_the_saved_collection_before_any_run() {
    let path = temp_save("meta");
    let mut meta = MetaState {
        runs: 4,
        wins: 1,
        ..MetaState::default()
    };
    meta.record_item(ItemId::LifeStone, 3);
    meta.ach[0] = 0b101;
    {
        let mut app = App::headless(400, 225);
        let game = install_with_storage(&mut app, open(&path));
        let save = game.read(|state| state.save.clone());
        save.update(|s| s.meta_bytes = meta.encode());
        app.persistence().save(&save).expect("explicit save");
    }
    {
        let mut app = App::headless(400, 225);
        let game = install_with_storage(&mut app, open(&path));
        assert!(matches!(game.read(|state| state.screen), Screen::Title));
        game.read(|state| {
            assert_eq!(state.sim.meta.ach, meta.ach);
            assert_eq!(state.sim.meta.runs, 4);
            assert!(
                state.sim.meta.item_discovered(ItemId::LifeStone),
                "a discovered item is in the live meta before any run"
            );
        });
    }
    let _ = fs::remove_dir_all(path.parent().expect("temp directory"));
}

#[test]
fn a_missing_file_starts_from_defaults() {
    let path = temp_save("missing");
    let mut app = App::headless(400, 225);
    let game = install_with_storage(&mut app, open(&path));
    let save = game.read(|state| state.save.clone());
    assert_eq!(save.best_waves(), [0; CharacterId::COUNT]);
    assert_eq!(save.runs(), 0);
    assert_eq!(game.lang(), Lang::Zh);
    let _ = fs::remove_dir_all(path.parent().expect("temp directory"));
}

#[test]
fn an_unreadable_save_is_set_aside_and_saving_works_again() {
    let path = temp_save("corrupt");
    let first_bytes = b"this is not valid kv bytes";
    fs::write(&path, first_bytes).expect("write an unreadable save");

    // First launch: the bad file moves aside, the session starts from
    // defaults, and saving works again.
    {
        let mut app = App::headless(400, 225);
        let game = install_with_storage(
            &mut app,
            Some(save::open_file(&path).expect("a fresh store replaces it")),
        );
        let save = game.read(|state| state.save.clone());
        assert_eq!(save.runs(), 0);
        assert_eq!(save.best_waves(), [0; CharacterId::COUNT]);
        save.record_run(CharacterId::Mage, 4, 9, false);
        app.persistence().save(&save).expect("explicit save");
    }
    let first_aside = path.with_file_name("save.bin.corrupt-0");
    assert_eq!(
        fs::read(&first_aside).expect("the set-aside file"),
        first_bytes,
        "the original bytes must stay on disk"
    );

    // A later launch reads the new file.
    {
        let mut app = App::headless(400, 225);
        let game = install_with_storage(&mut app, Some(save::open_file(&path).expect("reopen")));
        let save = game.read(|state| state.save.clone());
        assert_eq!(best_wave_of(&save, CharacterId::Mage), 4);
        assert_eq!(save.runs(), 1);
    }

    // A second bad file takes the next free name; the first one is untouched.
    let second_bytes = b"still not kv bytes";
    fs::write(&path, second_bytes).expect("corrupt it again");
    save::open_file(&path).expect("second quarantine");
    assert_eq!(
        fs::read(&first_aside).expect("first set-aside file"),
        first_bytes
    );
    assert_eq!(
        fs::read(path.with_file_name("save.bin.corrupt-1")).expect("second set-aside file"),
        second_bytes
    );

    let _ = fs::remove_dir_all(path.parent().expect("temp directory"));
}

#[test]
fn record_run_keeps_the_best_wave_and_saturates() {
    let mut app = App::headless(400, 225);
    let save = p0nic::save::install(&mut app, None);
    save.record_run(CharacterId::Mage, 7, 10, false);
    save.record_run(CharacterId::Mage, 3, 5, false);
    save.record_run(CharacterId::Mage, 9, 1, true);
    assert_eq!(best_wave_of(&save, CharacterId::Mage), 9);
    assert_eq!(best_wave_of(&save, CharacterId::Tank), 0);
    assert_eq!(save.total_kills(), 16);
    assert_eq!(save.runs(), 3);
    assert_eq!(save.victories(), 1);

    save.record_run(CharacterId::Mage, u32::MAX, u32::MAX, false);
    assert_eq!(best_wave_of(&save, CharacterId::Mage), u16::MAX);
    assert_eq!(save.total_kills(), u32::MAX);
    assert_eq!(save.runs(), 4);
}

#[test]
fn the_desktop_save_lives_in_the_user_data_directory() {
    let path = save::data_path().expect("HOME or APPDATA is set");
    assert!(path.is_absolute());
    assert!(path.ends_with("p0nic/save.bin"), "{}", path.display());
}

#[test]
fn pre_roster_save_opens_without_quarantine() {
    // Real pre-roster fixture (10 characters, meta codec v1) written by main
    // 4c94547. Copy it to a temp dir; never modify the fixture itself.
    let path = temp_save("pre-roster");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pre_roster_save.bin");
    fs::copy(&fixture, &path).expect("copy fixture");
    let mut app = App::headless(400, 225);
    let game = install_with_storage(&mut app, p0nic::save::open_file(&path).ok());
    let save = game.read(|state| state.save.clone());
    assert_eq!(save.best_waves()[CharacterId::Mage as usize], 7);
    assert_eq!(
        save.best_waves()[CharacterId::Tank as usize],
        WAVE_COUNT as u16
    );
    for c in CharacterId::ALL.iter().take(10) {
        if *c != CharacterId::Mage && *c != CharacterId::Tank {
            assert_eq!(save.best_waves()[*c as usize], 0);
        }
    }
    assert_eq!(save.total_kills(), 1060);
    assert_eq!(save.runs(), 3);
    assert_eq!(save.victories(), 1);
    assert_eq!(save.lang(), p0nic::i18n::Lang::En as u8);
    assert_eq!(save.volume(), 35);
    assert!(!save.shake());
    app.tick();
    let meta = game.read(|state| state.sim.meta);
    assert_eq!(meta.runs, 4);
    assert_eq!(meta.ach[0], 0b101);
    assert!(meta.item_discovered(ItemId::LifeStone));
    // No quarantine sidecar may appear next to the migrated save.
    let dir = path.parent().unwrap();
    let corrupt = fs::read_dir(dir).unwrap().filter_map(|e| e.ok()).any(|e| {
        e.file_name()
            .to_string_lossy()
            .contains("save.bin.corrupt-")
    });
    assert!(!corrupt, "old save was quarantined");
}

#[test]
fn a_pre_settings_save_loads_with_the_new_fields() {
    // The same real pre-roster fixture, which predates every settings field.
    let path = temp_save("pre-settings");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pre_roster_save.bin");
    fs::copy(&fixture, &path).expect("copy fixture");
    let mut app = App::headless(400, 225);
    let game = install_with_storage(&mut app, p0nic::save::open_file(&path).ok());
    let save = game.read(|state| state.save.clone());
    // The fixture predates every settings field. Its legacy `volume` never
    // reached the mix, so both levels start at full and the two new knobs
    // stay at their defaults.
    assert_eq!(save.music(), 100);
    assert_eq!(save.sfx(), 100);
    assert_eq!(save.fps_cap(), 0);
    assert_eq!(save.render_res(), 0);
    assert!(save.transform_cine());
    // The restored record reached the runtime sinks at startup.
    assert_eq!(p0nic::settings::levels(), (100, 100));
    assert_eq!(p0nic::settings::fps_cap(), 0);
    assert!(p0nic::settings::transform_cine());
    let _ = fs::remove_dir_all(path.parent().expect("temp directory"));
}

#[test]
fn a_legacy_volume_no_longer_moves_the_new_levels() {
    // A save written before the split: the `volume` byte is kept so the
    // record still loads, but nothing has ever read it into the mix.
    let path = temp_save("legacy-volume");
    {
        let mut app = App::headless(400, 225);
        let game = install_with_storage(&mut app, open(&path));
        let save = game.read(|state| state.save.clone());
        save.update(|s| s.volume = 35);
        app.persistence().save(&save).expect("explicit save");
    }
    {
        let mut app = App::headless(400, 225);
        let game = install_with_storage(&mut app, open(&path));
        let save = game.read(|state| state.save.clone());
        assert_eq!(save.volume(), 35);
        assert_eq!(save.music(), 100);
        assert_eq!(save.sfx(), 100);
    }
    let _ = fs::remove_dir_all(path.parent().expect("temp directory"));
}

#[test]
fn meta_codec_v4_roundtrips_and_decodes_legacy_v3_bytes() {
    let mut meta = MetaState {
        runs: 12,
        wins: 4,
        endings: 0b1111_1111,
        tower_best_floor: 4,
        tower_best_lap: 2,
        collectors_slain_total: 3,
        max_debt_survived: 85,
        oom_fusions_total: 19,
        ..MetaState::default()
    };
    meta.record_item(ItemId::LifeStone, 4);

    // 1. Exact v7 roundtrip (including Daily Tower + 10-run history, tainted_unlocked & Quick Deploy).
    meta.unlock_tainted(CharacterId::Allrounder);
    meta.unlock_tainted(CharacterId::Mage);
    meta.last_mode = 2;
    meta.last_character = CharacterId::Mage as u8;
    meta.last_weapon = 3;
    meta.last_danger = 2;
    meta.last_tainted = true;
    let v7 = meta.encode();
    assert_eq!(v7[0], 7);
    let dec_v7 = MetaState::decode(&v7).expect("decode v7");
    assert_eq!(dec_v7, meta);
    assert!(dec_v7.has_tainted(CharacterId::Allrounder));
    assert!(dec_v7.has_tainted(CharacterId::Mage));
    assert_eq!(dec_v7.last_mode, 2);
    assert!(dec_v7.last_tainted);

    // 2. Synthesize a legacy v6 blob by switching version byte to 6 and stripping the 13 trailing v7 bytes (history_len = 0).
    let mut v6 = v7[..v7.len() - 13].to_vec();
    v6[0] = 6;
    let dec_v6 = MetaState::decode(&v6).expect("decode v6");
    assert_eq!(dec_v6.last_mode, 2);
    assert!(dec_v6.last_tainted);
    assert_eq!(dec_v6.history_len, 0);

    // 3. Synthesize a legacy v5 blob by switching version byte to 5 and stripping the 5 trailing v6 bytes.
    let mut v5 = v6[..v6.len() - 5].to_vec();
    v5[0] = 5;
    let dec_v5 = MetaState::decode(&v5).expect("decode v5");
    assert!(dec_v5.has_tainted(CharacterId::Mage));
    assert_eq!(dec_v5.last_mode, 0);
    assert!(!dec_v5.last_tainted);

    // 3. Synthesize a legacy v4 blob by switching version byte to 4 and stripping the 4 trailing v5 bytes.
    let mut v4 = v5[..v5.len() - 4].to_vec();
    v4[0] = 4;
    let dec_v4 = MetaState::decode(&v4).expect("decode v4");
    assert_eq!(dec_v4.tower_best_floor, 4);
    assert_eq!(dec_v4.tainted_unlocked, 0);

    // 4. Synthesize a legacy v3 blob by switching version byte to 3 and stripping the 15 trailing v4+v5 bytes.
    let mut v3 = v5[..v5.len() - 15].to_vec();
    v3[0] = 3;
    let dec_v3 = MetaState::decode(&v3).expect("decode v3");
    assert_eq!(dec_v3.runs, 12);
    assert_eq!(dec_v3.wins, 4);
    assert_eq!(dec_v3.endings, 0b1111_1111);
    assert_eq!(dec_v3.tower_best_floor, 0);
    assert_eq!(dec_v3.tower_best_lap, 0);
    assert_eq!(dec_v3.collectors_slain_total, 0);
    assert_eq!(dec_v3.max_debt_survived, 0);
    assert_eq!(dec_v3.oom_fusions_total, 0);
    assert_eq!(dec_v3.tainted_unlocked, 0);

    // 5. v16 cascading encode (only when any v18 field is non-zero) & v15 backward compatibility.
    let mut v15_meta = meta;
    v15_meta.rumors_mask = 0x0015;
    let v15 = v15_meta.encode();
    assert_eq!(v15[0], 15);
    assert_eq!(MetaState::decode(&v15), Some(v15_meta));

    let mut v16_meta = v15_meta;
    v16_meta.best_endless_lap = 4;
    v16_meta.best_endless_floor = 14;
    v16_meta.best_protocol_heat = 10;
    v16_meta.best_peak_dps = 9_999;
    let v16 = v16_meta.encode();
    assert_eq!(v16[0], 16);
    assert_eq!(v16.len(), v15.len() + 7);
    let dec_v16 = MetaState::decode(&v16).expect("decode v16");
    assert_eq!(dec_v16, v16_meta);
    assert_eq!(v16_meta.hash(), v15_meta.hash());
}

#[test]
fn interrupted_first_run_restores_in_place_and_paused_without_a_final_tick() {
    use p0nic::input::{NavDir, UiAction};
    use p0nic::model::TITLE_FOCUS_QUICK;
    use p0nic::sim::RunMode;
    let _clock = mock::install();
    mock::set_ms(0);
    let path = temp_save("interrupted");
    {
        let mut app = App::headless(640, 294);
        let game = install_with_storage(&mut app, open(&path));
        assert!(!game.can_resume());
        game.set_mode(RunMode::Tower);
        game.set_run_seed(112233);
        game.start_run();
        assert!(game.can_resume());
        game.toggle_camera();
        game.update(|g| {
            g.sim.enter_tower_floor(6, 1);
            g.sim.player.materials = 923;
            g.sim.debt.pct = 47;
            g.sim.tower.rooms[1].cleared = true;
            g.sim.tower.rooms_cleared_count = 1;
            g.sim.active.charge = 3;
        });
        game.set_visible(false);
        // Drop the app before a pending profile autosave gets a frame.
    }
    {
        let mut app = App::headless(1280, 720);
        let game = install_with_storage(&mut app, open(&path));
        assert!(game.can_resume());
        assert_eq!(game.focus_index(), TITLE_FOCUS_QUICK);
        game.update(|g| {
            assert!(g.dispatch_action(UiAction::Confirm));
        });
        assert_eq!(game.screen(), Screen::Arena);
        assert!(game.paused());
        assert_eq!(game.entry_title_ms(), None);
        game.read(|g| {
            assert_eq!(g.sim.config.seed, 112233);
            assert_eq!((g.sim.tower.floor, g.sim.tower.lap), (6, 1));
            assert!(g.sim.tower.rooms[1].cleared);
            assert_eq!(g.sim.player.materials, 923);
            assert_eq!(g.sim.debt.pct, 47);
            assert_eq!(g.sim.active.charge, 3);
            assert_eq!(g.sim.meta.runs, 0);
            assert!(g.fx.rig.third_person);
            assert_eq!(g.fx.rig.blend(), Fixed::ONE);
            assert_eq!(g.input.held, 0);
        });
        let t = game.read(|g| g.sim.time);
        mock::advance_ms(1500);
        app.tick();
        assert_eq!(game.read(|g| g.sim.time), t);
        assert!(
            game.read(|g| g.fx.actor_stacks().len() > 0),
            "a paused first frame must include its actors"
        );
        for _ in 0..2 {
            game.update(|g| {
                g.dispatch_action(UiAction::Nav(NavDir::Down));
            });
        }
        assert_eq!(game.focus_index(), 2);
        game.update(|g| {
            g.dispatch_action(UiAction::Confirm);
        });
        assert_eq!(game.screen(), Screen::Title);
        assert!(game.can_resume());
        game.quick_deploy();
        assert!(game.paused());
        game.abandon();
        assert!(!game.can_resume());
    }
    let mut app = App::headless(640, 294);
    let game = install_with_storage(&mut app, open(&path));
    assert!(!game.can_resume());
    assert_eq!(game.read(|g| g.save.runs()), 0);
    fs::remove_dir_all(path.parent().unwrap()).ok();
}

#[test]
fn latest_room_survives_a_damaged_successor_and_a_new_run_drops_old_backups() {
    use p0nic::sim::RunMode;
    let _clock = mock::install();
    mock::set_ms(0);
    let path = temp_save("backup");
    {
        let mut app = App::headless(400, 225);
        let game = install_with_storage(&mut app, open(&path));
        game.set_mode(RunMode::Tower);
        game.start_run();
        game.update(|g| g.sim.enter_tower_floor(3, 0));
        mock::advance_ms(16);
        app.tick();
        game.update(|g| g.sim.enter_tower_floor(4, 0));
        game.set_focus(false);
    }
    let damage = || {
        let mut store = FileStorage::open(&path).unwrap();
        let mut bytes = store.read("potato_bro_run").unwrap().unwrap();
        bytes.truncate(bytes.len() - 8);
        store.write("potato_bro_run", &bytes).unwrap();
    };
    damage();
    {
        let mut app = App::headless(400, 225);
        let game = install_with_storage(&mut app, open(&path));
        game.quick_deploy();
        assert_eq!(game.read(|g| g.sim.tower.floor), 3);
        game.back_to_title();
        game.confirm();
        assert!(game.can_resume(), "browsing loadouts keeps the active run");
        game.set_mode(RunMode::Classic);
        game.start_run();
    }
    damage();
    let mut app = App::headless(400, 225);
    let game = install_with_storage(&mut app, open(&path));
    assert!(!game.can_resume(), "the previous run must not reappear");
    fs::remove_dir_all(path.parent().unwrap()).ok();
}

#[test]
fn revive_undoes_only_the_provisional_defeat_and_never_duplicates_history() {
    use p0nic::sim::RunMode;
    let _clock = mock::install();
    mock::set_ms(0);
    let path = temp_save("revive");
    {
        let mut app = App::headless(640, 360);
        let game = install_with_storage(&mut app, open(&path));
        game.set_mode(RunMode::Classic);
        game.start_run();
        let save = game.read(|g| g.save.clone());
        game.update(|g| {
            g.sim.kills = 11;
            g.sim.oom_fusions_count = 2;
            g.sim.player.hp = Fixed::from_int(-1000);
            g.sim.player.revives = 0;
        });
        mock::advance_ms(33);
        app.tick();
        assert!(game.aftermath().holding());
        assert_eq!(save.runs(), 1);
        assert!(!game.can_resume());
        // Even a host close on the lethal frame must preserve exactly
        // one record. Revealing the report cannot settle it again.
        game.save_progress();
        for _ in 0..55 {
            mock::advance_ms(33);
            app.tick();
        }
        assert_eq!(game.screen(), Screen::Results);
        assert_eq!(save.runs(), 1);
        assert!(!game.can_resume());
        // Spend long enough on Results for the normal autosave to finish.
        // After each subsequent transition, close with no extra host tick.
        app.persistence().save(&save).unwrap();
        game.set_lang(Lang::En);
        game.hotfix_revive();
        assert!(game.can_resume());
        assert_eq!(game.screen(), Screen::Arena);
        assert_eq!(save.runs(), 0);
        assert_eq!(save.total_kills(), 0);
        assert_eq!(game.read(|g| g.sim.meta.history_len), 0);
        assert_eq!(game.read(|g| g.sim.revives_used), 1);
        assert_eq!(game.lang(), Lang::En);
    }
    {
        let mut app = App::headless(640, 360);
        let game = install_with_storage(&mut app, open(&path));
        assert!(game.can_resume());
        assert_eq!(game.lang(), Lang::En);
        game.quick_deploy();
        assert_eq!(game.read(|g| g.sim.debt.pct), 35);
        game.toggle_pause();
        game.update(|g| {
            g.sim.kills = 17;
            g.sim.player.hp = Fixed::from_int(-1000);
            g.sim.player.revives = 0;
            g.sim.player.invuln = Fixed::ZERO;
        });
        mock::advance_ms(33);
        app.tick();
        let save = game.read(|g| g.save.clone());
        assert!(game.aftermath().holding());
        assert_eq!(save.runs(), 1);
        assert!(!game.can_resume());
        // Even a host close on the lethal frame must preserve exactly
        // one record. Revealing the report cannot settle it again.
        game.save_progress();
        for _ in 0..55 {
            mock::advance_ms(33);
            app.tick();
        }
        assert_eq!(game.screen(), Screen::Results);
        assert_eq!(save.runs(), 1);
        assert_eq!(save.total_kills(), 17);
        assert_eq!(game.read(|g| g.sim.meta.history_len), 1);
        assert_eq!(game.read(|g| g.sim.meta.oom_fusions_total), 2);
    }
    let mut app = App::headless(400, 225);
    let game = install_with_storage(&mut app, open(&path));
    assert_eq!(game.read(|g| g.sim.meta.runs), 1);
    assert_eq!(game.read(|g| g.save.total_kills()), 17);
    assert!(!game.can_resume());
    fs::remove_dir_all(path.parent().unwrap()).ok();
}

#[test]
fn shop_and_daily_resume_without_rerolling_or_restarting() {
    use p0nic::sim::{Offer, OfferKind, Phase, RunMode};
    let _clock = mock::install();
    mock::set_ms(0);
    let path = temp_save("shop");
    {
        let mut app = App::headless(400, 225);
        let game = install_with_storage(&mut app, open(&path));
        game.set_mode(RunMode::Classic);
        game.start_run();
        game.update(|g| {
            g.sim.phase = Phase::Shop;
            g.sim.offers = vec![
                Offer {
                    kind: OfferKind::Item(ItemId::LifeStone, 2),
                    price: 15,
                    locked: false,
                    sold: false
                };
                4
            ];
        });
        game.toggle_lock(2);
    }
    let seed;
    {
        let mut app = App::headless(400, 225);
        let game = install_with_storage(&mut app, open(&path));
        game.quick_deploy();
        assert!(!game.paused());
        assert_eq!(game.hud().phase, Phase::Shop);
        assert_eq!(game.selected_mode(), RunMode::Classic);
        game.read(|g| {
            assert_eq!(g.sim.offers[2].price, 15);
            assert!(g.sim.offers[2].locked);
            assert!(!g.sim.offers[1].locked);
        });
        game.abandon();
        game.back_to_title();
        game.start_daily_challenge();
        seed = game.read(|g| g.sim.config.seed);
        game.update(|g| g.sim.kills = 21);
        game.toggle_pause();
    }
    let mut app = App::headless(400, 225);
    let game = install_with_storage(&mut app, open(&path));
    game.quick_deploy();
    game.read(|g| {
        assert!(g.sim.daily_run);
        assert_eq!(g.hud.character, g.sim.config.character);
        assert_eq!(g.sim.mode, RunMode::Tower);
        assert_eq!(g.sim.config.seed, seed);
        assert_eq!(g.sim.kills, 21);
    });
    fs::remove_dir_all(path.parent().unwrap()).ok();
}

#[test]
fn full_storage_keeps_the_game_paused_until_a_real_checkpoint_succeeds() {
    use mirui::core::storage::{StorageError, WriteOutcome};
    use std::{cell::Cell, rc::Rc};

    struct Limited {
        backend: StorageHandle,
        full: Rc<Cell<bool>>,
    }
    impl Storage for Limited {
        fn read(&self, key: &str) -> Result<Option<Vec<u8>>, StorageError> {
            self.backend.read(key)
        }
        fn write(&mut self, key: &str, value: &[u8]) -> Result<WriteOutcome, StorageError> {
            if self.full.get() && key == "potato_bro_run" {
                return Err(StorageError::Capacity);
            }
            self.backend.write(key, value)
        }
        fn remove(&mut self, key: &str) -> Result<(), StorageError> {
            self.backend.remove(key)
        }
    }
    let _clock = mock::install();
    let path = temp_save("quota");
    let full = Rc::new(Cell::new(true));
    {
        let mut app = App::headless(640, 360);
        let storage = Limited {
            backend: open(&path).unwrap(),
            full: full.clone(),
        };
        let game = install_with_storage(&mut app, Some(storage.into_handle()));
        game.start_run();
        game.update(|g| g.sim.kills = 7);
        game.toggle_pause();
        game.save_to_title();
        assert!(game.checkpoint_failed());
        assert_eq!(game.screen(), Screen::Arena);
        assert!(game.paused());
        full.set(false);
        game.save_to_title();
        assert!(!game.checkpoint_failed());
        assert_eq!(game.screen(), Screen::Title);
    }
    let mut app = App::headless(640, 360);
    let game = install_with_storage(&mut app, open(&path));
    assert!(game.can_resume());
    game.quick_deploy();
    assert_eq!(game.read(|g| g.sim.kills), 7);
    fs::remove_dir_all(path.parent().unwrap()).ok();
}

#[test]
fn replacing_a_checkpoint_requires_explicit_confirmation_with_each_input_mode() {
    use mirui::input::event::input::PhysicalKey;
    use p0nic::input::{InputMode, NavDir, UiAction};
    use p0nic::model::RunChange;

    let _clock = mock::install();
    let path = temp_save("confirm");
    let mut app = App::headless(640, 294);
    let game = install_with_storage(&mut app, open(&path));
    game.set_run_seed(8080);
    game.start_run();
    game.update(|g| g.sim.kills = 41);
    game.toggle_pause();
    game.save_to_title();
    let saved = fs::read(&path).unwrap();

    // Keyboard shortcut, default selection and a title shortcut while modal.
    game.update(|g| {
        assert!(g.on_key(PhysicalKey::KeyD, true, false));
        assert_eq!(g.pending_run_change, Some(RunChange::Daily));
        assert!(g.on_key(PhysicalKey::KeyD, true, false));
        assert!(g.on_key(PhysicalKey::KeyS, true, false));
        assert!(!g.discard_selected);
        assert!(g.on_key(PhysicalKey::Enter, true, false));
        assert_eq!(g.pending_run_change, None);
        assert_eq!(g.screen, Screen::Title);
    });
    // Browsing a different loadout does not arm a destructive Enter.
    game.confirm();
    game.confirm();
    game.confirm();
    assert_eq!(game.pending_run_change(), Some(RunChange::New));
    game.update(|g| {
        assert!(g.dispatch_action(UiAction::PrimaryConfirm));
        assert_eq!(g.screen, Screen::WeaponSelect);
        assert_eq!(g.pending_run_change, None);
    });
    game.back();
    game.back();
    assert_eq!(fs::read(&path).unwrap(), saved);
    game.quick_deploy();
    assert_eq!(game.read(|g| g.sim.kills), 41);

    game.set_input_mode(InputMode::Gamepad);
    game.update(|g| {
        g.focus_index = 2;
        for action in [
            UiAction::Nav(NavDir::Right),
            UiAction::Confirm,
            UiAction::Nav(NavDir::Right),
        ] {
            assert!(g.dispatch_action(action));
        }
        assert!(g.discard_selected);
        assert_eq!(g.pending_run_change, Some(RunChange::Abandon));
        assert!(g.dispatch_action(UiAction::Back));
        assert!(g.paused);
        assert!(g.can_resume);
        assert!(!g.discard_selected);
    });
    game.save_to_title();
    game.set_input_mode(InputMode::Touch);
    game.request_run_change(RunChange::Daily);
    game.resolve_run_change(true);
    assert_eq!(game.screen(), Screen::Arena);
    assert!(game.read(|g| g.sim.daily_run));
    game.toggle_pause();
    game.request_run_change(RunChange::Abandon);
    game.resolve_run_change(true);
    assert_eq!(game.screen(), Screen::Results);
    assert!(!game.can_resume());
    fs::remove_dir_all(path.parent().unwrap()).ok();
}

#[test]
fn touch_prompt_blocks_the_title_until_a_choice_is_tapped() {
    use mirui::input::event::input::PointerKind;
    use mirui::input::event::sim::{SimCommand, SimulatedInput, sim_input_system};
    use mirui::surface::InputEvent;
    use mirui::surface::framebuf::FramebufSurface;
    use mirui::types::PhysicalRect;
    use mirui::ui::{ComputedRect, widgets::Text};
    use p0nic::input::InputMode;
    use p0nic::model::RunChange;

    let _clock = mock::install();
    mock::set_ms(0);
    let path = temp_save("tap");
    let mut app = App::new(
        FramebufSurface::builder(548, 278, |_: &[u8], _: PhysicalRect| {})
            .scale(Fixed::ONE)
            .build(),
    );
    let game = install_with_storage(&mut app, open(&path));
    app.add_system(sim_input_system::system());
    game.set_lang(Lang::En);
    game.set_input_mode(InputMode::Touch);
    game.start_run();
    game.toggle_pause();
    game.save_to_title();

    let mut tap = |prefix: &str| {
        for _ in 0..3 {
            mock::advance_ms(100);
            app.tick();
            app.render().unwrap();
        }
        let r = app
            .world
            .query::<Text>()
            .iter()
            .find_map(|(e, t)| {
                let r = app.world.get::<ComputedRect>(e)?.0;
                (r.w > Fixed::ZERO
                    && r.h > Fixed::ZERO
                    && r.y >= Fixed::ZERO
                    && r.y + r.h <= Fixed::from_int(278)
                    && t.resolve(None).starts_with(prefix))
                .then_some(r)
            })
            .unwrap_or_else(|| panic!("missing {prefix}"));
        let x = r.x + r.w / 4;
        let y = r.y + r.h / 2;
        let kind = PointerKind::Touch;
        for event in [
            InputEvent::PointerDown {
                kind,
                id: 0,
                button: mirui::input::event::input::PointerButton::Primary,
                x,
                y,
            },
            InputEvent::PointerUp {
                kind,
                id: 0,
                button: mirui::input::event::input::PointerButton::Primary,
                x,
                y,
            },
        ] {
            app.add_resource(SimulatedInput::new(vec![SimCommand::at(0, event)]));
            mock::advance_ms(16);
            app.tick();
            app.render().unwrap();
        }
        for _ in 0..2 {
            mock::advance_ms(16);
            app.tick();
            app.render().unwrap();
        }
    };

    tap("Settings");
    assert!(game.settings_ui().get().open);
    tap("Continue ·");
    assert_eq!(game.screen(), Screen::Title);
    assert!(game.settings_ui().get().open);
    game.update(|g| assert!(g.dispatch_action(p0nic::input::UiAction::Back)));
    tap("Daily Tower");
    assert_eq!(game.pending_run_change(), Some(RunChange::Daily));
    tap("Continue ·");
    assert_eq!(game.screen(), Screen::Title);
    assert_eq!(game.pending_run_change(), Some(RunChange::Daily));
    tap("Cancel");
    assert_eq!(game.pending_run_change(), None);
    tap("Continue ·");
    assert_eq!(game.screen(), Screen::Arena);
    assert!(game.paused());
    fs::remove_dir_all(path.parent().unwrap()).ok();
}

/// Cross real file boundaries throughout one game, not just at the first wave.
/// Keep an uninterrupted simulation alongside the restored one to catch drift.
#[test]
#[ignore = "plays a complete run and reinstalls the app at every shop and upgrade"]
fn repeated_restarts_match_an_uninterrupted_classic_run() {
    use p0nic::data::WeaponId;
    use p0nic::sim::{FIXED_DT, MoveInput, Phase, RunConfig, RunMode, Sim, bot_menu, bot_move};

    fn advance(sim: &mut Sim) {
        if sim.phase != Phase::Arena {
            bot_menu(sim);
        }
        let input = if sim.phase == Phase::Arena {
            bot_move(sim)
        } else {
            MoveInput {
                x: Fixed::ZERO,
                y: Fixed::ZERO,
            }
        };
        sim.step(FIXED_DT, input);
        sim.drain_events().for_each(drop);
    }
    let state = |s: &Sim| {
        (
            s.summary(),
            s.phase,
            s.wave_time,
            (s.player.x, s.player.y, s.player.hp, s.debt.pct),
            (
                s.enemies.len(),
                s.hazards.len(),
                s.projectiles.len(),
                s.pickups.len(),
            ),
            (
                s.items.len(),
                s.weapons.len(),
                s.offers.len(),
                s.choices.len(),
            ),
        )
    };
    let _clock = mock::install();
    mock::set_ms(0);
    let path = temp_save("campaign");
    let config = RunConfig {
        character: CharacterId::Allrounder,
        weapon: WeaponId::Missile,
        danger: 0,
        seed: 1,
    };
    let mut control = Sim::new(config);
    let mut steps = 0usize;
    let mut restarts = [0; 3];
    while !matches!(control.phase, Phase::Victory | Phase::Defeat) {
        let mut app = App::headless(548, 278);
        let game = install_with_storage(&mut app, open(&path));
        if steps == 0 {
            game.set_mode(RunMode::Classic);
            game.select_character(config.character);
            game.select_weapon(config.weapon);
            game.set_run_seed(config.seed);
            game.start_run();
            // Starting through Game seeds the independent shop RNG from the
            // profile. Both timelines must start with that same profile.
            control.set_meta(game.read(|g| g.sim.meta));
        } else {
            assert!(game.can_resume());
            game.quick_deploy();
            assert_eq!(game.paused(), control.phase == Phase::Arena);
            if game.paused() {
                game.toggle_pause();
            }
        }
        game.update(|g| {
            assert_eq!(state(&g.sim), state(&control), "after reload at {steps}");
            loop {
                advance(&mut g.sim);
                advance(&mut control);
                steps += 1;
                assert!(steps < 120_000, "campaign stalled");
                assert_eq!(state(&g.sim), state(&control), "step {steps}");
                match control.phase {
                    Phase::Victory | Phase::Defeat => return,
                    Phase::Arena if !steps.is_multiple_of(1103) => continue,
                    Phase::Arena => restarts[0] += 1,
                    Phase::Shop => restarts[1] += 1,
                    Phase::LevelUp => restarts[2] += 1,
                }
                g.save_progress();
                assert!(g.can_resume && !g.checkpoint_failed);
                break;
            }
        });
    }
    assert!(restarts.iter().all(|&count| count > 0));
    assert_eq!(control.phase, Phase::Victory);
    assert_eq!(control.wave, WAVE_COUNT);
    println!("{steps} steps, {restarts:?} restarts in combat, shops and upgrades");
    fs::remove_dir_all(path.parent().unwrap()).ok();
}

#[test]
fn the_audit_reward_extends_the_legacy_inventory_after_history_without_shifting_counters() {
    let mut meta = MetaState {
        runs: 23,
        wins: 2,
        daily_best_day: 20261211,
        daily_best_score: 7580,
        history_len: 1,
        ..MetaState::default()
    };
    meta.history[0].score = 12345;
    meta.record_item(ItemId::ScrapBin, 3);
    meta.record_weapon(p0nic::data::WeaponId::Missile, 4);
    let legacy = meta.encode();
    assert_eq!(legacy[0], 7);
    assert_eq!(MetaState::decode(&legacy).unwrap(), meta);
    meta.record_item(ItemId::Disclaimer, 4);
    let extended = meta.encode();
    assert_eq!(extended[0], 8);
    assert_eq!(extended.len(), legacy.len() + 7);
    assert_eq!(&extended[1..legacy.len()], &legacy[1..]);
    assert_eq!(MetaState::decode(&extended).unwrap(), meta);
    assert!(MetaState::decode(&extended[..extended.len() - 1]).is_none());
    let old = MetaState::decode(&legacy).unwrap();
    assert!(!old.item_discovered(ItemId::Disclaimer));
    assert!(old.item_discovered(ItemId::ScrapBin));
    assert_eq!(old.history[0].score, 12345);
    assert_eq!(old.daily_best_score, 7580);
}

#[test]
fn resumed_inventory_keeps_page_and_transaction_indices_past_byte_boundaries() {
    use p0nic::input::{InputMode, UiAction};
    use p0nic::sim::{ItemInst, Offer, OfferKind, Phase, RunMode};
    use p0nic::ui::shop::{ITEMS_PER_PAGE_WIDE, SHOP_FOCUS_ITEM_BASE};
    let _clock = mock::install();
    mock::set_ms(0);
    let path = temp_save("long-inventory");
    const LAST: usize = 256 * ITEMS_PER_PAGE_WIDE;
    {
        let mut app = App::headless(390, 758);
        let game = install_with_storage(&mut app, open(&path));
        game.set_mode(RunMode::Classic);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
            g.sim.phase = Phase::Shop;
            g.sim.add_tech_debt(50, false);
            g.sim.offers = vec![
                Offer {
                    kind: OfferKind::Item(ItemId::LifeStone, 1),
                    price: 5,
                    locked: false,
                    sold: false
                };
                4
            ];
            g.sim.items = vec![
                ItemInst {
                    def: ItemId::Disclaimer,
                    tier: 1
                };
                LAST - 1
            ];
            g.sim.items.push(ItemInst {
                def: ItemId::Magnet,
                tier: 3,
            });
            g.sim.items.push(ItemInst {
                def: ItemId::LifeStone,
                tier: 4,
            });
        });
        game.toggle_lock(0);
    }
    {
        let mut app = App::headless(1280, 720);
        let game = install_with_storage(&mut app, open(&path));
        game.quick_deploy();
        assert_eq!(game.hud().phase, Phase::Shop);
        assert_eq!(game.read(|g| g.sim.items.len()), LAST + 1);
        game.switch_shop_tab(1);
        game.select_owned_item(LAST);
        let refund = game.read(|g| g.sim.item_sell_value(LAST));
        let before = game.hud().materials;
        game.sell_item_at(LAST);
        game.read(|g| {
            assert_eq!(
                g.sim.items[0].def,
                ItemId::Disclaimer,
                "sale removed slot 0"
            );
            assert_eq!(g.sim.items.len(), LAST);
            assert_eq!(g.sim.items[LAST - 1].def, ItemId::Magnet);
            assert_eq!(g.sim.player.materials, before + refund);
        });
        assert_eq!(game.items().len(), LAST);
        assert_eq!(game.items().get(LAST - 1).unwrap().def, ItemId::Magnet);
        assert_eq!(game.selected_item_index(), Some(LAST - 1));
        assert_eq!(game.item_page(), 255);
        game.update(|g| {
            g.set_input_mode(InputMode::Gamepad);
            assert_eq!(g.focus_index, SHOP_FOCUS_ITEM_BASE + 11);
            assert!(g.dispatch_action(UiAction::Reroll));
        });
        assert_eq!(game.hud().debt_pct, 35, "melt must remove the selected T3");
        assert_eq!(game.items().len(), LAST - 1);
        game.save_progress();
    }
    let mut app = App::headless(710, 363);
    let game = install_with_storage(&mut app, open(&path));
    game.quick_deploy();
    assert_eq!(game.hud().phase, Phase::Shop);
    assert_eq!(game.items().len(), LAST - 1);
    assert_eq!(game.hud().debt_pct, 35);
    game.read(|g| assert!(g.sim.items.iter().all(|it| it.def == ItemId::Disclaimer)));
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn export_import_save_code_roundtrips_all_fields_and_refreshes_game() {
    use p0nic::save::Save;

    let _clock = mock::install();
    mock::set_ms(0);

    let mut meta = MetaState {
        runs: 27,
        wins: 9,
        tower_best_floor: 5,
        tower_best_lap: 2,
        collectors_slain_total: 4,
        max_debt_survived: 75,
        oom_fusions_total: 11,
        ..MetaState::default()
    };
    meta.record_item(ItemId::LifeStone, 4);
    meta.ach[0] = 0b1010_1101;
    meta.unlock_tainted(CharacterId::Mage);
    let meta_bytes = meta.encode();

    let mut src_app = App::headless(640, 360);
    let src_game = p0nic::install(&mut src_app);
    let src_save = src_game.read(|g| g.save.clone());
    src_save.update(|s| {
        s.record_run(CharacterId::Mage, 14, 321, false);
        s.record_run(CharacterId::Tank, WAVE_COUNT, 888, true);
        // Exercise extended roster tail (index >= 10).
        if let Some(&ext_char) = CharacterId::ALL.get(12) {
            s.record_run(ext_char, 19, 456, true);
        }
        s.set_lang(Lang::En as u8);
        s.set_volume(42);
        s.set_shake(false);
        s.set_dmg_numbers(false);
        s.set_transform_cine(false);
        s.set_music(65);
        s.set_sfx(35);
        s.set_fps_cap(60);
        s.set_render_res(2);
        s.meta_bytes = meta_bytes.clone();
        s.set_friendly_vfx_alpha(50);
        s.set_enemy_bullet_contrast(true);
        s.set_haptics(false);
        s.set_touch_left_handed(true);
        s.set_touch_scale(120);
        s.set_touch_opacity(70);
        s.set_touch_fixed_stick(true);
        s.set_keybinds([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]);
        s.set_ring_guide_seen(true);
    });

    let code = src_game.export_save_code();
    assert!(code.starts_with("P0N1-"), "unexpected code prefix: {code}");
    assert!(
        code.len() < 4096,
        "compressed save code should stay compact, got {} bytes",
        code.len()
    );

    // Direct Save roundtrip check.
    let decoded = Save::decode_export_code(&code).expect("decode valid export code");
    assert_eq!(decoded.best_waves(), src_save.best_waves());
    assert_eq!(decoded.total_kills, src_save.total_kills());
    assert_eq!(decoded.runs, src_save.runs());
    assert_eq!(decoded.victories, src_save.victories());
    assert_eq!(decoded.lang, Lang::En as u8);
    assert_eq!(decoded.volume, 42);
    assert!(!decoded.shake);
    assert!(!decoded.dmg_numbers);
    assert!(!decoded.transform_cine);
    assert_eq!(decoded.music, 65);
    assert_eq!(decoded.sfx, 35);
    assert_eq!(decoded.fps_cap, 60);
    assert_eq!(decoded.render_res, 2);
    assert_eq!(decoded.meta_bytes, meta_bytes);
    assert_eq!(decoded.friendly_vfx_alpha, 50);
    assert!(decoded.enemy_bullet_contrast);
    assert!(!decoded.haptics);
    assert!(decoded.touch_left_handed);
    assert_eq!(decoded.touch_scale, 120);
    assert_eq!(decoded.touch_opacity, 70);
    assert!(decoded.touch_fixed_stick);
    assert_eq!(
        decoded.keybinds,
        [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]
    );
    assert!(decoded.ring_guide_seen);

    // Import into a brand-new Game with FileStorage and verify live refresh + persistence.
    let path = temp_save("export-import");
    {
        let mut dst_app = App::headless(640, 360);
        let dst_game = install_with_storage(&mut dst_app, open(&path));
        dst_game
            .import_save_code(&format!("  {code}\n"))
            .expect("import trimmed export code");
        assert_eq!(dst_game.lang(), Lang::En);
        assert_eq!(p0nic::settings::levels(), (65, 35));
        assert!(!p0nic::settings::shake());
        assert!(!p0nic::settings::transform_cine());
        assert_eq!(p0nic::settings::fps_cap(), 60);
        assert_eq!(p0nic::settings::render_res(), 2);
        assert_eq!(p0nic::settings::friendly_vfx_alpha(), 50);
        assert!(p0nic::settings::enemy_bullet_contrast());
        assert!(!p0nic::settings::haptics());
        assert!(p0nic::settings::touch_left_handed());
        assert_eq!(p0nic::settings::touch_scale(), 120);
        assert_eq!(p0nic::settings::touch_opacity(), 70);
        assert!(p0nic::settings::touch_fixed_stick());
        assert_eq!(
            p0nic::settings::keybinds(),
            [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]
        );
        dst_game.read(|g| {
            assert_eq!(g.sim.meta, meta);
            assert_eq!(g.save.best_waves(), src_save.best_waves());
            assert_eq!(g.save.total_kills(), src_save.total_kills());
            assert!(g.save.ring_guide_seen());
        });
        let dst_save = dst_game.read(|g| g.save.clone());
        dst_app.persistence().save(&dst_save).expect("flush save");
    }
    {
        let mut reopen_app = App::headless(640, 360);
        let reopen_game = install_with_storage(&mut reopen_app, open(&path));
        assert_eq!(reopen_game.lang(), Lang::En);
        reopen_game.read(|g| {
            assert_eq!(g.sim.meta, meta);
            assert_eq!(g.save.total_kills(), src_save.total_kills());
        });
    }
    let _ = fs::remove_dir_all(path.parent().expect("temp dir"));
}

#[test]
fn export_code_rejects_tamper_bad_prefix_oversized_and_corrupt_meta_without_mutating_save() {
    use p0nic::save::{Save, SaveImportError};

    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(400, 225);
    let game = p0nic::install(&mut app);
    let save = game.read(|g| g.save.clone());
    save.record_run(CharacterId::Mage, 11, 222, true);
    game.set_lang(Lang::En);
    let baseline_code = game.export_save_code();
    let baseline_kills = save.total_kills();
    let baseline_runs = save.runs();

    // 1. Bad prefix / empty / invalid base64 -> InvalidFormat.
    for bad in ["", "P0N1-", "P0N2-AAAA", "garbage", "P0N1-!!!not-b64!!!"] {
        assert_eq!(
            game.import_save_code(bad),
            Err(SaveImportError::InvalidFormat),
            "expected InvalidFormat for {bad:?}"
        );
    }

    // 2. Oversized (> 64 KB) -> InvalidFormat.
    let huge = format!("P0N1-{}", "A".repeat(65 * 1024));
    assert_eq!(
        game.import_save_code(&huge),
        Err(SaveImportError::InvalidFormat)
    );

    // 3. Single-bit tamper in the payload section -> BadChecksum.
    let mut tampered = baseline_code.as_bytes().to_vec();
    let idx = tampered.len() - 6;
    tampered[idx] = if tampered[idx] == b'A' { b'B' } else { b'A' };
    let tampered_str = String::from_utf8(tampered).unwrap();
    assert_eq!(
        game.import_save_code(&tampered_str),
        Err(SaveImportError::BadChecksum)
    );

    // 4. Corrupt non-empty meta_bytes inside an otherwise valid checksummed code -> DecodeFailed.
    let mut corrupt_save = Save::default();
    corrupt_save.meta_bytes = vec![0xFF, 0xDE, 0xAD, 0xBE, 0xEF];
    let corrupt_code = corrupt_save.export_code();
    assert_eq!(
        Save::decode_export_code(&corrupt_code).err(),
        Some(SaveImportError::DecodeFailed)
    );
    assert_eq!(
        game.import_save_code(&corrupt_code),
        Err(SaveImportError::DecodeFailed)
    );

    // 5. Unsupported envelope version -> UnsupportedVersion.
    // b"P0NS" + ver(99) + 4 dummy crc bytes = 9 bytes -> base64url "UDBOU2MAAAAA".
    assert_eq!(
        Save::decode_export_code("P0N1-UDBOU2MAAAAA").err(),
        Some(SaveImportError::UnsupportedVersion)
    );
    assert_eq!(
        game.import_save_code("P0N1-UDBOU2MAAAAA"),
        Err(SaveImportError::UnsupportedVersion)
    );

    // 5. Current save, language, and meta remain completely untouched after all rejections.
    assert_eq!(save.total_kills(), baseline_kills);
    assert_eq!(save.runs(), baseline_runs);
    assert_eq!(game.lang(), Lang::En);
    assert_eq!(game.export_save_code(), baseline_code);
}

#[test]
fn start_run_preserves_corrupt_meta_bytes_on_disk() {
    let _clock = mock::install();
    mock::set_ms(0);
    let path = temp_save("corrupt-meta-start-run");
    let corrupt_blob = vec![0xFE, 0xCA, 0x13, 0x37, 0x99, 0x42];
    {
        let mut app = App::headless(640, 360);
        let game = install_with_storage(&mut app, open(&path));
        let save = game.read(|g| g.save.clone());
        save.update(|s| s.meta_bytes = corrupt_blob.clone());
        app.persistence().save(&save).expect("persist corrupt meta");
    }
    {
        let mut app = App::headless(640, 360);
        let game = install_with_storage(&mut app, open(&path));
        let save = game.read(|g| g.save.clone());
        assert_eq!(save.read(|s| s.meta_bytes.clone()), corrupt_blob);
        game.start_run();
        assert_eq!(
            save.read(|s| s.meta_bytes.clone()),
            corrupt_blob,
            "start_run must never overwrite undecodable meta_bytes with defaults"
        );
        game.read(|g| {
            assert_eq!(g.sim.meta.runs, 0, "in-memory fallback starts cleanly");
        });
    }
    let _ = fs::remove_dir_all(path.parent().expect("temp dir"));
}
