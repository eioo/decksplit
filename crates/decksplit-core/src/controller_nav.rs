//! Pure app-level controller navigation state machine (deadzone, held-repeat, button edges).
//!
//! The app maps emitted actions to focus/modal actions; no global input events are injected.

use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PadButton {
    South,
    East,
    North,
    West,
    Start,
    Select,
    DpadUp,
    DpadDown,
    DpadLeft,
    DpadRight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PadAxis {
    LeftX,
    LeftY,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PadInput {
    Button { button: PadButton, pressed: bool },
    Axis { axis: PadAxis, value: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavAction {
    /// Move focus to the next focusable control in the current modal/root scope.
    FocusNext,
    /// Move focus to the previous focusable control in the current modal/root scope.
    FocusPrevious,
    /// Activate the focused semantic control.
    Confirm,
    /// Close/cancel the top modal, or stop a simulated session when none is open.
    Back,
    /// Refresh the catalog/controller snapshot in main or pack-picker context.
    Refresh,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavConfig {
    pub deadzone: f32,
    pub repeat_delay: f64,
    pub repeat_interval: f64,
}

impl Default for NavConfig {
    fn default() -> Self {
        Self {
            deadzone: 0.55,
            repeat_delay: 0.40,
            repeat_interval: 0.14,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct NavUpdate {
    /// True only for a newly pressed button edge (not held/auto-repeat).
    pub new_press: Option<PadButton>,
    pub actions: Vec<NavAction>,
}

#[derive(Clone, Debug)]
pub struct ControllerNav {
    config: NavConfig,
    held: BTreeSet<PadButton>,
    x: f32,
    y: f32,
    stick_direction: Option<NavAction>,
    next_repeat: Option<f64>,
}

impl ControllerNav {
    pub fn new(config: NavConfig) -> Self {
        Self {
            config,
            held: BTreeSet::new(),
            x: 0.0,
            y: 0.0,
            stick_direction: None,
            next_repeat: None,
        }
    }

    pub fn default_nav() -> Self {
        Self::new(NavConfig::default())
    }

    pub fn button_held(&self, button: PadButton) -> bool {
        self.held.contains(&button)
    }

    pub fn stick_active(&self) -> bool {
        self.stick_direction.is_some()
    }

    pub fn on_input(&mut self, input: PadInput, now: f64) -> NavUpdate {
        match input {
            PadInput::Button { button, pressed } => self.on_button(button, pressed, now),
            PadInput::Axis { axis, value } => self.on_axis(axis, value, now),
        }
    }

    fn on_button(&mut self, button: PadButton, pressed: bool, now: f64) -> NavUpdate {
        if !pressed {
            self.held.remove(&button);
            if dpad_action(button).is_some() && !self.held.iter().any(|b| dpad_action(*b).is_some())
            {
                self.next_repeat = None;
            }
            return NavUpdate {
                new_press: None,
                actions: Vec::new(),
            };
        }
        if !self.held.insert(button) {
            // Held/auto-repeat press: no second edge and no navigation burst.
            return NavUpdate {
                new_press: None,
                actions: Vec::new(),
            };
        }
        let action = match button {
            PadButton::South => Some(NavAction::Confirm),
            PadButton::East => Some(NavAction::Back),
            PadButton::West => Some(NavAction::Refresh),
            other => dpad_action(other),
        };
        if dpad_action(button).is_some() {
            self.next_repeat = Some(now + self.config.repeat_delay);
        }
        NavUpdate {
            new_press: Some(button),
            actions: action.into_iter().collect(),
        }
    }

    fn on_axis(&mut self, axis: PadAxis, value: f32, now: f64) -> NavUpdate {
        match axis {
            PadAxis::LeftX => self.x = value.clamp(-1.0, 1.0),
            PadAxis::LeftY => self.y = value.clamp(-1.0, 1.0),
        }
        let direction = stick_direction(self.x, self.y, self.config.deadzone);
        let mut actions = Vec::new();
        if direction != self.stick_direction {
            self.stick_direction = direction;
            if let Some(action) = direction {
                actions.push(action);
                self.next_repeat = Some(now + self.config.repeat_delay);
            } else if !self.held.iter().any(|b| dpad_action(*b).is_some()) {
                self.next_repeat = None;
            }
        }
        NavUpdate {
            new_press: None,
            actions,
        }
    }

    /// Periodic repeat tick for a held stick/d-pad. Returns at most one action per tick.
    pub fn tick(&mut self, now: f64) -> Option<NavAction> {
        let next = self.next_repeat?;
        if now < next {
            return None;
        }
        let action = if let Some(button) = self
            .held
            .iter()
            .copied()
            .find(|b| dpad_action(*b).is_some())
        {
            dpad_action(button)
        } else {
            self.stick_direction
        }?;
        self.next_repeat = Some(now + self.config.repeat_interval);
        Some(action)
    }

    /// Reset held state (for example when the app loses focus), without emitting actions.
    /// Next repeat deadline, if a held direction is still repeating.
    pub fn next_repeat_at(&self) -> Option<f64> {
        self.next_repeat
    }

    /// Reset held state (for example when the app loses focus), without emitting actions.
    pub fn reset(&mut self) {
        self.held.clear();
        self.x = 0.0;
        self.y = 0.0;
        self.stick_direction = None;
        self.next_repeat = None;
    }
}

impl Default for ControllerNav {
    fn default() -> Self {
        Self::default_nav()
    }
}

fn dpad_action(button: PadButton) -> Option<NavAction> {
    match button {
        PadButton::DpadUp | PadButton::DpadLeft => Some(NavAction::FocusPrevious),
        PadButton::DpadDown | PadButton::DpadRight => Some(NavAction::FocusNext),
        _ => None,
    }
}

fn stick_direction(x: f32, y: f32, deadzone: f32) -> Option<NavAction> {
    if x.abs().max(y.abs()) < deadzone {
        return None;
    }
    if x.abs() >= y.abs() {
        if x > 0.0 {
            Some(NavAction::FocusNext)
        } else {
            Some(NavAction::FocusPrevious)
        }
    } else if y > 0.0 {
        Some(NavAction::FocusNext)
    } else {
        Some(NavAction::FocusPrevious)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn button(button: PadButton, pressed: bool) -> PadInput {
        PadInput::Button { button, pressed }
    }

    #[test]
    fn button_edges_emit_once_and_ignore_held_repeats() {
        let mut nav = ControllerNav::default_nav();
        let update = nav.on_input(button(PadButton::South, true), 0.0);
        assert_eq!(update.new_press, Some(PadButton::South));
        assert_eq!(update.actions, vec![NavAction::Confirm]);
        let repeat = nav.on_input(button(PadButton::South, true), 0.1);
        assert!(repeat.new_press.is_none());
        assert!(repeat.actions.is_empty());
        assert!(
            nav.on_input(button(PadButton::South, false), 0.2)
                .actions
                .is_empty()
        );
        assert_eq!(
            nav.on_input(button(PadButton::South, true), 0.3).actions,
            vec![NavAction::Confirm]
        );
    }

    #[test]
    fn back_and_refresh_edges_map_to_actions() {
        let mut nav = ControllerNav::default_nav();
        assert_eq!(
            nav.on_input(button(PadButton::East, true), 0.0).actions,
            vec![NavAction::Back]
        );
        assert_eq!(
            nav.on_input(button(PadButton::West, true), 0.1).actions,
            vec![NavAction::Refresh]
        );
    }

    #[test]
    fn stick_deadzone_and_held_repeat_are_deterministic() {
        let mut nav = ControllerNav::new(NavConfig {
            deadzone: 0.5,
            repeat_delay: 0.4,
            repeat_interval: 0.15,
        });
        let below = nav.on_input(
            PadInput::Axis {
                axis: PadAxis::LeftX,
                value: 0.49,
            },
            0.0,
        );
        assert!(below.actions.is_empty());
        assert!(!nav.stick_active());
        let enter = nav.on_input(
            PadInput::Axis {
                axis: PadAxis::LeftX,
                value: 0.8,
            },
            0.1,
        );
        assert_eq!(enter.actions, vec![NavAction::FocusNext]);
        assert_eq!(nav.tick(0.25), None);
        assert_eq!(nav.tick(0.5), Some(NavAction::FocusNext));
        assert_eq!(nav.tick(0.6), None);
        assert_eq!(nav.tick(0.65), Some(NavAction::FocusNext));
        assert_eq!(nav.tick(0.85), Some(NavAction::FocusNext));
        let neutral = nav.on_input(
            PadInput::Axis {
                axis: PadAxis::LeftX,
                value: 0.2,
            },
            0.9,
        );
        assert!(neutral.actions.is_empty());
        assert_eq!(nav.tick(2.0), None);
    }

    #[test]
    fn opposite_stick_direction_emits_new_direction() {
        let mut nav = ControllerNav::default_nav();
        assert_eq!(
            nav.on_input(
                PadInput::Axis {
                    axis: PadAxis::LeftX,
                    value: 0.9,
                },
                0.0
            )
            .actions,
            vec![NavAction::FocusNext]
        );
        assert_eq!(
            nav.on_input(
                PadInput::Axis {
                    axis: PadAxis::LeftX,
                    value: -0.9,
                },
                0.1
            )
            .actions,
            vec![NavAction::FocusPrevious]
        );
    }

    #[test]
    fn dpad_repeats_after_delay_and_stops_on_release() {
        let mut nav = ControllerNav::new(NavConfig {
            deadzone: 0.5,
            repeat_delay: 0.4,
            repeat_interval: 0.15,
        });
        assert_eq!(
            nav.on_input(button(PadButton::DpadDown, true), 0.0).actions,
            vec![NavAction::FocusNext]
        );
        assert_eq!(nav.tick(0.1), None);
        assert_eq!(nav.tick(0.4), Some(NavAction::FocusNext));
        nav.on_input(button(PadButton::DpadDown, false), 0.45);
        assert_eq!(nav.tick(1.0), None);
    }
}
