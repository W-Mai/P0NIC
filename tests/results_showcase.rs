//! The results screen shows the run: the hero as its items left it, and one
//! model per weapon and item it collected. Both are gone once it leaves.

use mirui::core::model::ModelHandle;
use mirui::core::time::mock;
use mirui::prelude::{App, RendererFactory, Surface};
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::{Fixed, PhysicalRect};
use p0nic::data::{ItemId, WeaponId};
use p0nic::install;
use p0nic::model::Autoplay;
use p0nic::sim::{ItemInst, WeaponInst};
use p0nic::view::arena::stage::portrait_mounted;
use p0nic::view::menu::mounted_cards;

fn flush(_: &[u8], _area: PhysicalRect) {}

/// A few frames, so layout settles and the stages reconcile.
fn settle<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>) {
    for _ in 0..8 {
        mock::advance_ms(16);
        app.tick();
    }
}

fn weapon(def: WeaponId) -> WeaponInst {
    WeaponInst {
        def,
        tier: 2,
        ring_slot: 0,
        cooldown: Fixed::ZERO,
        cooldown_total: Fixed::ONE,
        aim: Fixed::ZERO,
        swing: Fixed::ZERO,
        swing_dir: Fixed::ZERO,
        idle_angle: Fixed::ZERO,
    }
}

#[test]
fn results_show_the_dressed_hero_and_what_the_run_collected() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::new(FramebufSurface::with_scale(
        1280,
        720,
        Fixed::ONE,
        flush as fn(&[u8], PhysicalRect),
    ));
    let game = install(&mut app);
    game.select_weapon(WeaponId::Missile);
    game.set_mode(p0nic::sim::RunMode::Classic);
    game.confirm();
    game.confirm();
    game.confirm();
    game.set_autoplay(Autoplay::Off);
    game.update(|state| {
        state.sim.weapons.clear();
        for def in [WeaponId::Missile, WeaponId::FireStrike] {
            state.sim.weapons.push(weapon(def));
        }
        for (def, tier) in [
            (ItemId::FireSeed, 0),
            (ItemId::LieFlat, 0),
            (ItemId::Magnet, 0),
        ] {
            state.sim.items.push(ItemInst { def, tier });
        }
    });
    settle(&mut app);
    assert_eq!(mounted_cards(), 0, "the arena shows no collected cells");
    assert_eq!(portrait_mounted(), 0, "the arena shows no portrait");

    game.abandon();
    settle(&mut app);
    assert!(
        portrait_mounted() >= 2,
        "the portrait holds the body and its shadow"
    );
    assert_eq!(
        mounted_cards(),
        5,
        "one model per weapon and item the run held"
    );

    game.back_to_title();
    settle(&mut app);
    assert_eq!(mounted_cards(), 0, "the cells leave with the screen");
    assert_eq!(portrait_mounted(), 0, "the portrait leaves with the screen");
}
