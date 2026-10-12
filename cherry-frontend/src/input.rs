//! Keyboard (minifb) and gamepad (gilrs) -> pad 1's button mask; the gamepads themselves are
//! `basket_app::pads` (one port, `Ports::Assigned`).
//!
//! [`SMS_BUTTONS`] describes the seven buttons to the generic input code in the mask's bit order,
//! which is cherry-test's (`cherry_test::button_bit`): UP DOWN LEFT RIGHT 1 2 (the pad's own,
//! `cherry_core::bus::button`), then PAUSE in bit 6: the Master System's Pause button (an NMI)
//! or the Game Gear's Start. Two more bits, PAGE_PREV and PAGE_NEXT, turn the menus' pages (the
//! pad has no shoulder buttons); the game never sees them ([`ALL`]). The live layouts are
//! `ui::input::KeyMap` and `ui::input::PadMap`; the tables here are their defaults.

use crate::ui::input::{ButtonSet, KeyMap, MenuRoles, PadMap};
use gilrs::Button;
use minifb::Key;

pub const UP: u16 = 1 << 0;
pub const DOWN: u16 = 1 << 1;
pub const LEFT: u16 = 1 << 2;
pub const RIGHT: u16 = 1 << 3;
/// Button 1 (the left one; "Start" on many title screens).
pub const B1: u16 = 1 << 4;
/// Button 2.
pub const B2: u16 = 1 << 5;
/// Pause (SMS) / Start (GG).
pub const PAUSE: u16 = 1 << 6;
/// The menus' page keys (the frontend's own).
pub const PAGE_PREV: u16 = 1 << 7;
pub const PAGE_NEXT: u16 = 1 << 8;

/// Every bit the game sees.
pub const ALL: u16 = 0x7F;

/// The names cherry-test's input scripts use, in bit order, then the page keys.
pub const NAMES: [&str; 9] = ["UP", "DOWN", "LEFT", "RIGHT", "B1", "B2", "PAUSE", "PAGE_PREV", "PAGE_NEXT"];

/// The console's buttons, ordered as the mask's bits, and the ones the menus use: 1 confirms
/// (where the Fruit Basket's A sits: the bottom face button, Z), 2 backs out, the page keys turn
/// pages, PAUSE starts.
pub const SMS_BUTTONS: ButtonSet = ButtonSet {
    names: &NAMES,
    bits: &[UP, DOWN, LEFT, RIGHT, B1, B2, PAUSE, PAGE_PREV, PAGE_NEXT],
    roles: MenuRoles {
        up: UP,
        down: DOWN,
        left: LEFT,
        right: RIGHT,
        confirm: B1,
        back: B2,
        prev_page: PAGE_PREV,
        next_page: PAGE_NEXT,
        start: PAUSE,
    },
};

/// The button bit of a button name, as the generic code wants it ("1" and "2" are B1 and B2,
/// "START" is PAUSE, as in cherry-test).
pub fn bit(name: &str) -> u16 {
    let name = match name.to_ascii_uppercase().as_str() {
        "1" => "B1".to_string(),
        "2" => "B2".to_string(),
        "START" => "PAUSE".to_string(),
        n => n.to_string(),
    };
    NAMES.iter().position(|n| *n == name).map(|i| SMS_BUTTONS.bits[i]).unwrap_or(0)
}

pub fn default_keymap() -> KeyMap {
    KeyMap::new(SMS_BUTTONS, KEYBOARD_MAP)
}

pub fn default_padmap() -> PadMap {
    PadMap::new(SMS_BUTTONS, GAMEPAD_MAP)
}

/// Default keyboard layout, as Crabapple's: Z = 1, X = 2 (left to right, as on the pad), Enter =
/// PAUSE / START, arrows; Q / W turn the menus' pages.
pub const KEYBOARD_MAP: &[(Key, u16)] = &[
    (Key::Up, UP),
    (Key::Down, DOWN),
    (Key::Left, LEFT),
    (Key::Right, RIGHT),
    (Key::Z, B1),
    (Key::X, B2),
    (Key::Enter, PAUSE),
    (Key::Q, PAGE_PREV),
    (Key::W, PAGE_NEXT),
];

/// Default gamepad layout (Strawberry's and Crabapple's: South = 1, East = 2), Start = PAUSE,
/// the bumpers turn the menus' pages.
pub const GAMEPAD_MAP: &[(Button, u16)] = &[
    (Button::DPadUp, UP),
    (Button::DPadDown, DOWN),
    (Button::DPadLeft, LEFT),
    (Button::DPadRight, RIGHT),
    (Button::South, B1),
    (Button::East, B2),
    (Button::Start, PAUSE),
    (Button::LeftTrigger, PAGE_PREV),
    (Button::RightTrigger, PAGE_NEXT),
];

/// The controller route to the pause menu: the Guide button, or Select (Back), which the
/// Master System's pad does not have, so the game never needs it. The game does not see either.
#[derive(Debug, Default)]
pub struct PadPause;

impl PadPause {
    /// `pad_pressed`: pad buttons that went down this frame. True when the pause menu should
    /// toggle.
    pub fn update(&mut self, pad_pressed: &[Button], _mask: u16, _now: std::time::Instant) -> bool {
        pad_pressed.iter().any(|b| matches!(b, Button::Mode | Button::Select))
    }
}

/// Drop simultaneous opposite directions (possible when keyboard and pad disagree); the pad's
/// rocker cannot report them and some games misbehave.
pub fn sanitize(mask: u16) -> u16 {
    let mut m = mask & ALL;
    if m & (LEFT | RIGHT) == (LEFT | RIGHT) {
        m &= !(LEFT | RIGHT);
    }
    if m & (UP | DOWN) == (UP | DOWN) {
        m &= !(UP | DOWN);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use basket_app::pads::stick_to_dpad;

    const ROLES: &MenuRoles = &SMS_BUTTONS.roles;

    #[test]
    fn pad_pause_is_guide_or_select() {
        let now = std::time::Instant::now();
        let mut p = PadPause;
        assert!(p.update(&[Button::Mode], 0, now));
        assert!(p.update(&[Button::Select], 0, now));
        assert!(!p.update(&[Button::Start], PAUSE, now), "Start is the console's PAUSE");
        assert!(!p.update(&[], 0, now));
    }

    #[test]
    fn the_set_is_cherry_tests_bit_order() {
        assert_eq!(SMS_BUTTONS.names.len(), SMS_BUTTONS.bits.len());
        for (n, b) in SMS_BUTTONS.names.iter().zip(SMS_BUTTONS.bits) {
            assert_eq!(bit(n), *b, "{n}");
            if b & ALL != 0 {
                assert_eq!(cherry_test::button_bit(n), Some(*b), "{n}: as cherry-test's input scripts name it");
            }
        }
        assert!(SMS_BUTTONS.bits.iter().enumerate().all(|(i, b)| *b == 1 << i), "the mask's bit order");
        assert_eq!(SMS_BUTTONS.bits.iter().fold(0, |m, b| m | b) & ALL, ALL);
        assert_eq!((PAGE_PREV | PAGE_NEXT) & ALL, 0, "the page keys never reach the game");
        assert_eq!((bit("1"), bit("2"), bit("start"), bit("nonsense")), (B1, B2, PAUSE, 0));
        // the pad bits are the core's
        use cherry_core::bus::button;
        assert_eq!(
            [UP, DOWN, LEFT, RIGHT, B1, B2].map(|b| b as u8),
            [button::UP, button::DOWN, button::LEFT, button::RIGHT, button::B1, button::B2]
        );
    }

    #[test]
    fn default_maps_match_the_tables_and_never_take_a_hotkey() {
        let m = default_keymap();
        for (k, b) in [(Key::Z, B1), (Key::X, B2), (Key::Enter, PAUSE), (Key::Up, UP)] {
            assert_eq!(m.key_for(b), k);
        }
        assert_eq!(m.mask(|k| matches!(k, Key::Z | Key::Left)), B1 | LEFT);
        for k in &m.keys {
            assert!(!crate::debug_ui::HOTKEYS.iter().any(|(h, _)| h == k), "{k:?} is a hotkey");
        }
        let p = default_padmap();
        assert_eq!((p.button_for(B1), p.button_for(B2), p.button_for(PAUSE)), (Button::South, Button::East, Button::Start));
        // the menus: 1 confirms, 2 backs out, Q / W page, PAUSE starts
        let acts = crate::ui::input::actions(&m, &[Key::Z, Key::X, Key::Q, Key::W, Key::Enter], &[Key::Up], 0, 0);
        use crate::ui::input::Action::*;
        assert_eq!(acts, vec![Up, Confirm, Back, PrevPage, NextPage, Start]);
    }

    #[test]
    fn stick_mapping() {
        assert_eq!(stick_to_dpad(0.0, 0.0, 0.5, ROLES), 0);
        assert_eq!(stick_to_dpad(1.0, 0.0, 0.5, ROLES), RIGHT);
        assert_eq!(stick_to_dpad(-0.6, 0.9, 0.5, ROLES), LEFT | UP);
        assert_eq!(stick_to_dpad(0.0, -1.0, 0.5, ROLES), DOWN);
    }

    #[test]
    fn sanitize_opposites() {
        assert_eq!(sanitize(LEFT | RIGHT | B1), B1);
        assert_eq!(sanitize(UP | DOWN | LEFT), LEFT);
        assert_eq!(sanitize(0xFFFF), ALL & !(LEFT | RIGHT | UP | DOWN));
    }
}
