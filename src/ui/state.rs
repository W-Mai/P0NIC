//! Per-[`Game`](crate::model::Game) UI runtime state.
//!
//! Storing per-instance [`Signal`]s and transient UI state on the `Game` model
//! instead of `thread_local!` statics gives complete multi-`App` isolation
//! while keeping UI-only updates off `Game::revision`.

use std::cell::{Cell, RefCell};

use mirui::prelude::*;

use crate::sim::RunMode;
use crate::ui::achievements::AchievementBanner;
use crate::ui::arena::CombatFeedback;
use crate::ui::circuit::RingDrag;
use crate::ui::codex::MetaUi;
use crate::ui::sandbox::SandboxDrawerUi;
use crate::ui::settings::{SaveTransferStatus, SettingsUi};
use crate::ui::shop::ShopHoverTracker;

pub(crate) struct UiState {
    pub(crate) meta: Signal<MetaUi>,
    pub(crate) settings: Signal<SettingsUi>,
    pub(crate) save_transfer_status: Signal<SaveTransferStatus>,
    pub(crate) shop_tab: Signal<u8>,
    pub(crate) shop_hover: Signal<Option<u8>>,
    pub(crate) shop_hover_tracker: RefCell<ShopHoverTracker>,
    pub(crate) pause_compact_tab: Signal<u8>,
    pub(crate) pause_abandon_armed: Signal<bool>,
    pub(crate) sandbox_drawer_ui: Signal<SandboxDrawerUi>,
    pub(crate) char_kpi_hint: Signal<(Option<u8>, Option<u8>)>,
    pub(crate) title_hover_driven_quit: Cell<bool>,
    pub(crate) title_mode_hover: Signal<Option<RunMode>>,
    pub(crate) title_row_slide: Signal<[Fixed; 9]>,
    pub(crate) combat_feedback: Signal<CombatFeedback>,
    pub(crate) achievement_banner: RefCell<AchievementBanner>,
    pub(crate) pending_ring_drop: Cell<Option<RingDrag>>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            meta: Signal::new(MetaUi::default()),
            settings: Signal::new(SettingsUi::default()),
            save_transfer_status: Signal::new(SaveTransferStatus::Idle),
            shop_tab: Signal::new(0),
            shop_hover: Signal::new(None),
            shop_hover_tracker: RefCell::new(ShopHoverTracker::default()),
            pause_compact_tab: Signal::new(0),
            pause_abandon_armed: Signal::new(false),
            sandbox_drawer_ui: Signal::new(SandboxDrawerUi::default()),
            char_kpi_hint: Signal::new((None, None)),
            title_hover_driven_quit: Cell::new(false),
            title_mode_hover: Signal::new(None),
            title_row_slide: Signal::new([Fixed::ZERO; 9]),
            combat_feedback: Signal::new(CombatFeedback::default()),
            achievement_banner: RefCell::new(AchievementBanner::default()),
            pending_ring_drop: Cell::new(None),
        }
    }
}
