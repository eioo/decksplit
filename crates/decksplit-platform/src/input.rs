//! App-local read-only evdev input monitoring.
//!
//! Opens event nodes read-only/nonblocking; never grabs devices, changes permissions or injects
//! global keyboard events.

use std::fs::File;
use std::io::Read;
use std::os::fd::AsRawFd;
use std::path::Path;

pub const EV_SYN: u16 = 0x00;
pub const EV_KEY: u16 = 0x01;
pub const EV_ABS: u16 = 0x03;

pub const BTN_SOUTH: u16 = 0x130;
pub const BTN_EAST: u16 = 0x131;
pub const BTN_NORTH: u16 = 0x133;
pub const BTN_WEST: u16 = 0x134;
pub const BTN_SELECT: u16 = 0x13a;
pub const BTN_START: u16 = 0x13b;
pub const ABS_X: u16 = 0x00;
pub const ABS_Y: u16 = 0x01;
pub const ABS_HAT0X: u16 = 0x10;
pub const ABS_HAT0Y: u16 = 0x11;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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

#[derive(Clone, Debug, PartialEq)]
pub enum PadSignal {
    Button { button: PadButton, pressed: bool },
    Axis { axis: PadAxis, value: f32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct PadInputEvent {
    pub live_id: String,
    pub signal: PadSignal,
}

/// Map a raw button key code/value to a logical button edge (repeat values count as held).
pub fn decode_button(code: u16, value: i32) -> Option<(PadButton, bool)> {
    let button = match code {
        BTN_SOUTH => PadButton::South,
        BTN_EAST => PadButton::East,
        BTN_NORTH => PadButton::North,
        BTN_WEST => PadButton::West,
        BTN_START => PadButton::Start,
        BTN_SELECT => PadButton::Select,
        _ => return None,
    };
    let pressed = match value {
        0 => false,
        1 | 2 => true,
        _ => return None,
    };
    Some((button, pressed))
}

fn normalize_axis(value: i32) -> f32 {
    let raw = if !(-255..=255).contains(&value) {
        value as f32 / 32767.0
    } else {
        (value as f32 - 128.0) / 127.0
    };
    raw.clamp(-1.0, 1.0)
}

/// Stateful hat-to-D-pad decoder that emits a release for the previous direction.
#[derive(Clone, Debug, Default)]
pub struct HatDecoder {
    x: i8,
    y: i8,
}

impl HatDecoder {
    /// Return `(released, pressed)` button edges for a hat axis change.
    pub fn on_hat(&mut self, axis_x: bool, value: i32) -> (Option<PadButton>, Option<PadButton>) {
        let current = if axis_x { &mut self.x } else { &mut self.y };
        let next = value.clamp(-1, 1) as i8;
        if *current == next {
            return (None, None);
        }
        let released = (*current != 0).then(|| Self::button(axis_x, *current));
        let pressed = (next != 0).then(|| Self::button(axis_x, next));
        *current = next;
        (released, pressed)
    }

    fn button(axis_x: bool, value: i8) -> PadButton {
        match (axis_x, value.is_negative()) {
            (true, true) => PadButton::DpadLeft,
            (true, false) => PadButton::DpadRight,
            (false, true) => PadButton::DpadUp,
            (false, false) => PadButton::DpadDown,
        }
    }

    /// Buttons currently held by the hat; used to emit releases for the prior direction.
    pub fn current_x(&self) -> Option<PadButton> {
        (self.x != 0).then(|| Self::button(true, self.x))
    }

    pub fn current_y(&self) -> Option<PadButton> {
        (self.y != 0).then(|| Self::button(false, self.y))
    }
}

/// Decode one evdev event into zero or more logical signals.
pub fn decode_evdev_event(
    live_id: &str,
    kind: u16,
    code: u16,
    value: i32,
    hat: &mut HatDecoder,
) -> Vec<PadInputEvent> {
    let mut out = Vec::new();
    match kind {
        EV_KEY => {
            if let Some((button, pressed)) = decode_button(code, value) {
                out.push(PadInputEvent {
                    live_id: live_id.into(),
                    signal: PadSignal::Button { button, pressed },
                });
            }
        }
        EV_ABS => match code {
            ABS_HAT0X | ABS_HAT0Y => {
                let axis_x = code == ABS_HAT0X;
                let (released, pressed) = hat.on_hat(axis_x, value);
                if let Some(button) = released {
                    out.push(PadInputEvent {
                        live_id: live_id.into(),
                        signal: PadSignal::Button {
                            button,
                            pressed: false,
                        },
                    });
                }
                if let Some(button) = pressed {
                    out.push(PadInputEvent {
                        live_id: live_id.into(),
                        signal: PadSignal::Button {
                            button,
                            pressed: true,
                        },
                    });
                }
            }
            ABS_X | ABS_Y => {
                let axis = if code == ABS_X {
                    PadAxis::LeftX
                } else {
                    PadAxis::LeftY
                };
                out.push(PadInputEvent {
                    live_id: live_id.into(),
                    signal: PadSignal::Axis {
                        axis,
                        value: normalize_axis(value),
                    },
                });
            }
            _ => {}
        },
        _ => {}
    }
    out
}

/// Read-only, nonblocking wrapper over one evdev event node.
pub struct EventReader {
    file: File,
    live_id: String,
    hat: HatDecoder,
}

impl EventReader {
    pub fn open(path: &Path, live_id: impl Into<String>) -> std::io::Result<Self> {
        let file = File::open(path)?;
        let fd = file.as_raw_fd();
        // SAFETY: `fd` is owned by `file` for the duration of the call; fcntl only adjusts flags.
        unsafe {
            let flags = libc::fcntl(fd, libc::F_GETFL);
            if flags >= 0 {
                libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
            }
        }
        Ok(Self {
            file,
            live_id: live_id.into(),
            hat: HatDecoder::default(),
        })
    }

    pub fn live_id(&self) -> &str {
        &self.live_id
    }

    pub fn fd(&self) -> std::os::fd::RawFd {
        self.file.as_raw_fd()
    }

    /// Drain available events. WouldBlock is not an error.
    pub fn read_events(&mut self) -> std::io::Result<Vec<PadInputEvent>> {
        let mut events = Vec::new();
        let mut buffer = [0u8; std::mem::size_of::<libc::input_event>()];
        loop {
            match self.file.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) if read == buffer.len() => {
                    let (type_, code, value) = bytes_to_input_event(&buffer);
                    events.extend(decode_evdev_event(
                        &self.live_id,
                        type_,
                        code,
                        value,
                        &mut self.hat,
                    ));
                }
                Ok(_) => break,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(error) => return Err(error),
            }
        }
        Ok(events)
    }
}

fn bytes_to_input_event(bytes: &[u8]) -> (u16, u16, i32) {
    let type_ = u16::from_ne_bytes([bytes[16], bytes[17]]);
    let code = u16::from_ne_bytes([bytes[18], bytes[19]]);
    let value = i32::from_ne_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    (type_, code, value)
}

/// Open a read-only nonblocking reader for a discovered controller if its node is accessible.
pub fn open_event_reader(path: &Path, live_id: &str) -> Option<EventReader> {
    EventReader::open(path, live_id).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_buttons_hats_and_axes_without_grabbing() {
        assert_eq!(decode_button(BTN_SOUTH, 1), Some((PadButton::South, true)));
        assert_eq!(decode_button(BTN_EAST, 0), Some((PadButton::East, false)));
        assert!(decode_button(0x999, 1).is_none());

        let mut hat = HatDecoder::default();
        let events = decode_evdev_event("event1", EV_ABS, ABS_HAT0X, 1, &mut hat);
        assert!(matches!(
            events.as_slice(),
            [PadInputEvent {
                signal: PadSignal::Button {
                    button: PadButton::DpadRight,
                    pressed: true
                },
                ..
            }]
        ));
        let events = decode_evdev_event("event1", EV_ABS, ABS_HAT0X, 0, &mut hat);
        assert!(matches!(
            events.as_slice(),
            [PadInputEvent {
                signal: PadSignal::Button {
                    button: PadButton::DpadRight,
                    pressed: false
                },
                ..
            }]
        ));
        let events = decode_evdev_event("event1", EV_ABS, ABS_HAT0X, 0, &mut hat);
        assert!(events.is_empty());
        let events = decode_evdev_event("event1", EV_ABS, ABS_X, 255, &mut hat);
        assert!(matches!(
            events.as_slice(),
            [PadInputEvent {
                signal: PadSignal::Axis { axis: PadAxis::LeftX, value },
                ..
            }] if *value > 0.9
        ));
        let events = decode_evdev_event("event1", EV_ABS, ABS_Y, 0, &mut hat);
        assert!(matches!(
            events.as_slice(),
            [PadInputEvent {
                signal: PadSignal::Axis { axis: PadAxis::LeftY, value },
                ..
            }] if *value < -0.9
        ));
    }
}
