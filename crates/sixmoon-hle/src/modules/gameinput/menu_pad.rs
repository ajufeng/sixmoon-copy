//! Observe the focused slot-zero pad for F1 and route button edges to its open menu.
//!
//! The keyboard's F1 or F4 opens the menu (both sticks clicked together too, only with
//! `SIXMOON_MENU_PAD=1`: in the game the two are a move of its own). While it is open: the d-pad or the left stick picks and changes (held,
//! it repeats), A is Enter, B is Esc, X deletes a letter of the cheats' search, Y swaps the
//! whole menu and the cheats panel, LB and RB turn the tabs (1.2.4).
use std::time::{Duration, Instant};
use sixmoon_gpu::SettingsPadMode;

use super::{A, B, DOWN, LEFT, LEFT_SHOULDER, LEFT_STICK, PadState, RIGHT, RIGHT_SHOULDER, RIGHT_STICK, UP, X, Y};

const STICKS: u32 = LEFT_STICK | RIGHT_STICK;
const DIRECTIONS: u32 = UP | DOWN | LEFT | RIGHT;
const NAVIGATION: u32 = DIRECTIONS | A | B | X | Y | LEFT_SHOULDER | RIGHT_SHOULDER;
const CHORD_WINDOW: Duration = Duration::from_millis(250);
/// The menu's own codes for a pad (`sixmoon_gpu`'s `PAD_TOGGLE`, `PAD_SWAP`).
const TOGGLE: u16 = 0x2001;
const SWAP: u16 = 0x2002;
/// How far the left stick is pushed before it counts as the d-pad.
const STICK_PUSH: f32 = 0.6;
/// A direction held repeats after this, then this often.
const REPEAT_AFTER: Duration = Duration::from_millis(400);
const REPEAT_EVERY: Duration = Duration::from_millis(90);

/// The directions the left stick is pushed to.
fn stick_directions(pad: &PadState) -> u32 {
    let mut d = 0;
    if pad.left_y > STICK_PUSH {
        d |= UP;
    }
    if pad.left_y < -STICK_PUSH {
        d |= DOWN;
    }
    if pad.left_x < -STICK_PUSH {
        d |= LEFT;
    }
    if pad.left_x > STICK_PUSH {
        d |= RIGHT;
    }
    d
}

/// The key one navigation button stands for (none for two at once).
fn key_of(buttons: u32) -> Option<u16> {
    Some(match buttons {
        UP => 0x26,             // VK_UP
        DOWN => 0x28,           // VK_DOWN
        LEFT => 0x25,           // VK_LEFT
        RIGHT => 0x27,          // VK_RIGHT
        A => 0x0d,              // VK_RETURN
        B => 0x1b,              // VK_ESCAPE
        X => 0x08,              // VK_BACK
        Y => SWAP,
        LEFT_SHOULDER => 0x21,  // VK_PRIOR
        RIGHT_SHOULDER => 0x22, // VK_NEXT
        _ => return None,
    })
}

#[derive(Default)]
pub(super) struct MenuPad {
    previous: Option<u32>,
    chord_armed: bool,
    first_click: Option<Instant>,
    captured: u32,
    /// The directions the left stick was pushed to at the last sample (the menu open).
    stick: u32,
    /// The direction held, and when it repeats next.
    held: Option<(u32, Instant)>,
}

impl MenuPad {
    /// Cancel outstanding actions and forget edges on disconnect, owner change or focus loss.
    pub(super) fn disconnected(&mut self, notify: impl FnOnce(Option<u16>)) {
        if self.previous.take().is_some() {
            notify(None);
        }
        self.captured = 0;
        self.stick = 0;
        self.held = None;
    }

    // Time qualifies only the overlay shortcut. Each stick bit passes through on every sample.
    fn shortcut(&mut self, sticks: u32, previous: u32, clock: impl Fn() -> Instant) -> bool {
        if sticks == 0 {
            self.chord_armed = true;
            self.first_click = None;
        } else if self.chord_armed && sticks != previous {
            if sticks != STICKS {
                self.first_click = Some(clock());
            } else {
                self.chord_armed = false;
                return self.first_click.is_none_or(|first| {
                    clock().saturating_duration_since(first) <= CHORD_WINDOW
                });
            }
        }
        false
    }

    pub(super) fn filter(
        &mut self,
        pad: &mut Option<PadState>,
        mode: SettingsPadMode,
        context: impl FnOnce() -> (bool, bool, bool),
        clock: impl Fn() -> Instant,
        notify: impl FnOnce(Option<u16>),
    ) {
        if mode == SettingsPadMode::Off {
            return;
        }
        let Some(pad) = pad else {
            self.disconnected(notify);
            return;
        };
        let (focused, open, pending) = context();
        if !focused {
            self.disconnected(notify);
            return;
        }
        let buttons = pad.buttons;
        let sticks = buttons & STICKS;
        // The left stick as the d-pad, while the menu is open (its reading still goes on as it is).
        let stick = if open { stick_directions(pad) } else { 0 };
        let previous_stick = std::mem::replace(&mut self.stick, stick);
        let Some(previous) = self.previous.replace(buttons) else {
            self.first_click = None;
            self.chord_armed = sticks == 0;
            return;
        };
        let navigation = (buttons & NAVIGATION) | stick;
        let pressed_buttons = buttons & !previous & NAVIGATION;
        let pressed = pressed_buttons | (stick & !previous_stick);
        self.captured &= buttons;
        if self.held.is_some_and(|(bits, _)| bits != navigation) || !open || pending {
            self.held = None;
        }
        if mode == SettingsPadMode::StickShortcut && self.shortcut(sticks, previous & STICKS, &clock) {
            notify(Some(TOGGLE));
        } else if open && !pending && pressed != 0 {
            self.captured |= pressed_buttons;
            // Settings can be saved immediately. Require a single navigation button.
            if let Some(key) = key_of(navigation) {
                if navigation & DIRECTIONS != 0 {
                    self.held = Some((navigation, clock() + REPEAT_AFTER));
                }
                notify(Some(key));
            }
        } else if let Some((bits, due)) = self.held {
            // A direction held down: again, every so often (a long list, a number).
            let now = clock();
            if now >= due {
                self.held = Some((bits, now + REPEAT_EVERY));
                if let Some(key) = key_of(bits) {
                    notify(Some(key));
                }
            }
        }
        pad.buttons &= !self.captured;
    }
}

#[cfg(test)]
mod tests;
