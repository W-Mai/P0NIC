//! Keyboard / lifecycle input. Global `on_event` callbacks forward into the
//! `Game` model; held movement keys accumulate into `InputState`, which the
//! step system reads each frame.

use mirui::core::model::ModelHandle;
use mirui::input::event::input::{Key, PhysicalKey};
use mirui::input::event::lifecycle::{HostFocusChanged, HostVisibilityChanged};
use mirui::prelude::*;

use crate::model::Game;
use crate::sim::MoveInput;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveControl {
    Up,
    Down,
    Left,
    Right,
}

impl MoveControl {
    fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// Held camera turn, for the third-person view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnControl {
    Left,
    Right,
}

impl TurnControl {
    fn bit(self) -> u8 {
        1 << (self as u8 + 4)
    }
}

/// Non-observed input latch. Movement is a normalized key vector; the stats
/// panel toggle and host focus/visibility live here too.
#[derive(Clone, Copy, Debug)]
pub struct InputState {
    pub held: u8,
    pub focused: bool,
    pub suspended: bool,
    /// Pointer position in logical pixels, and whether it is over the surface.
    pub pointer: [Fixed; 2],
    pub pointer_present: bool,
}

impl Default for InputState {
    fn default() -> Self {
        Self {
            held: 0,
            focused: true,
            suspended: false,
            pointer: [Fixed::ZERO; 2],
            pointer_present: false,
        }
    }
}

impl InputState {
    pub fn set_move(&mut self, control: MoveControl, pressed: bool) {
        if pressed {
            self.held |= control.bit();
        } else {
            self.held &= !control.bit();
        }
    }

    pub fn set_turn(&mut self, control: TurnControl, pressed: bool) {
        if pressed {
            self.held |= control.bit();
        } else {
            self.held &= !control.bit();
        }
    }

    /// -1, 0 or +1: which way the camera is being turned.
    pub fn turn_input(&self) -> i8 {
        i8::from(self.held & TurnControl::Right.bit() != 0)
            - i8::from(self.held & TurnControl::Left.bit() != 0)
    }

    pub fn clear(&mut self) {
        self.held = 0;
    }

    pub fn set_pointer(&mut self, x: Fixed, y: Fixed, present: bool) {
        self.pointer = [x, y];
        self.pointer_present = present;
    }

    pub fn move_input(&self) -> MoveInput {
        let x = i8::from(self.held & MoveControl::Right.bit() != 0)
            - i8::from(self.held & MoveControl::Left.bit() != 0);
        // The arena camera renders larger sim `y` toward the top of the screen
        // (world z is its forward axis), so "up" is +y and "down" is -y.
        let y = i8::from(self.held & MoveControl::Up.bit() != 0)
            - i8::from(self.held & MoveControl::Down.bit() != 0);
        let (mut fx, mut fy) = (Fixed::from_int(i32::from(x)), Fixed::from_int(i32::from(y)));
        let len = (fx * fx + fy * fy).sqrt();
        if len > Fixed::ONE {
            fx = fx / len;
            fy = fy / len;
        }
        MoveInput { x: fx, y: fy }
    }
}

#[event]
pub fn key(event: event!(Key), game: model!(Game)) -> bool {
    if event.pressed && event.repeat != Some(true) {
        game.update(|g| g.skip_cine());
    }
    let Some(key) = event.physical else {
        return false;
    };
    let mut handled = false;
    game.update(|game| {
        handled = game.on_key(key, event.pressed, event.repeat == Some(true));
    });
    handled
}

#[event]
pub fn focus(event: event!(HostFocusChanged), game: model!(Game)) {
    game.set_focus(event.focused);
}

#[event]
pub fn visibility(event: event!(HostVisibilityChanged), game: model!(Game)) {
    game.set_visible(event.visible);
}

/// Map a physical key to a movement control, if it is one.
pub fn move_control(key: PhysicalKey) -> Option<MoveControl> {
    match key {
        PhysicalKey::ArrowUp | PhysicalKey::KeyW => Some(MoveControl::Up),
        PhysicalKey::ArrowDown | PhysicalKey::KeyS => Some(MoveControl::Down),
        PhysicalKey::ArrowLeft | PhysicalKey::KeyA => Some(MoveControl::Left),
        PhysicalKey::ArrowRight | PhysicalKey::KeyD => Some(MoveControl::Right),
        _ => None,
    }
}

/// Map a physical key to a camera turn, if it is one.
pub fn turn_control(key: PhysicalKey) -> Option<TurnControl> {
    match key {
        PhysicalKey::KeyQ => Some(TurnControl::Left),
        PhysicalKey::KeyE => Some(TurnControl::Right),
        _ => None,
    }
}
