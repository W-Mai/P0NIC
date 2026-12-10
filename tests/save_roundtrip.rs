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
}
