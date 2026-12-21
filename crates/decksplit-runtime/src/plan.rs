//! Pure runtime plan extraction from PartyDeck's proven Gamescope/Bubblewrap launch contract.
//!
//! Source reference: PartyDeck `v0.8.7-f` (`ref/partydeck/src/launch.rs`, commit
//! `f5168d47f6254d04127fbbcc4d5fd385e44bf24b`, MIT). This module keeps the command ordering,
//! environment and device-masking behavior that can be tested without launching a game. General
//! launcher UI, Proton/UMU, Goldberg emulation, Steam runtime wrappers, handler overlays and
//! arbitrary shell interpolation are intentionally excluded.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use decksplit_core::geometry::{LayoutChoice, SlotRect, compute_layout};
use decksplit_platform::DeviceClass;

pub use crate::error::RuntimeError;
pub use crate::validate::{find_executable, is_executable, select_bwrap, validate_plan};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PadFilter {
    All,
    #[default]
    NoSteamInput,
    OnlySteamInput,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayBackend {
    /// Gamescope nested display per slot, matching PartyDeck's proven launch path.
    Gamescope,
    /// Explicit local test mode: Bubblewrap only, no nested display. Useful on hosts without
    /// Gamescope; panel dimensions are reported as configured metadata, not created displays.
    DirectBwrap,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeConfig {
    pub use_gamescope: bool,
    pub gamescope: PathBuf,
    pub bwrap: PathBuf,
    pub kbm_support: bool,
    pub gamescope_sdl_backend: bool,
    pub gamescope_force_grab_cursor: bool,
    pub pad_filter: PadFilter,
    pub appdir: Option<PathBuf>,
    pub sdl_dynamic_api: Option<PathBuf>,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            use_gamescope: true,
            gamescope: PathBuf::from("gamescope"),
            bwrap: PathBuf::from("bwrap"),
            kbm_support: true,
            gamescope_sdl_backend: true,
            gamescope_force_grab_cursor: false,
            pad_filter: PadFilter::NoSteamInput,
            appdir: None,
            sdl_dynamic_api: None,
        }
    }
}

/// One device node as seen by the host and inside the sandbox. Production uses identical paths;
/// local harmless tests can bind a synthetic host regular file to an ephemeral `/dev/input/...`
/// destination without touching real host device nodes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceNode {
    pub host_path: PathBuf,
    pub sandbox_path: PathBuf,
}

impl DeviceNode {
    pub fn same(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        Self {
            host_path: path.clone(),
            sandbox_path: path,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeDevice {
    pub class: DeviceClass,
    pub enabled: bool,
    pub event: DeviceNode,
    pub js_siblings: Vec<DeviceNode>,
    pub hidraw_paths: Vec<DeviceNode>,
}

#[derive(Clone, Debug)]
pub struct SlotRequest {
    pub label: String,
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    /// Indices into `RuntimeRequest::devices`; only these gamepads are exposed to this slot.
    pub devices: Vec<usize>,
    /// Extra environment pairs; duplicates replace earlier values in place.
    pub env: Vec<(String, String)>,
    pub monitor: usize,
    /// Optional private HOME (profile isolation direction); not used by M4 harmless tests.
    pub home_dir: Option<PathBuf>,
}

impl SlotRequest {
    pub fn new(
        label: impl Into<String>,
        program: impl Into<PathBuf>,
        cwd: impl Into<PathBuf>,
    ) -> Self {
        Self {
            label: label.into(),
            program: program.into(),
            args: Vec::new(),
            cwd: cwd.into(),
            devices: Vec::new(),
            env: Vec::new(),
            monitor: 0,
            home_dir: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct RuntimeRequest {
    pub screen_width: u32,
    pub screen_height: u32,
    pub layout: LayoutChoice,
    pub devices: Vec<RuntimeDevice>,
    pub slots: Vec<SlotRequest>,
    pub config: RuntimeConfig,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedSlot {
    pub index: usize,
    pub label: String,
    pub rect: SlotRect,
    pub monitor: usize,
    pub program: PathBuf,
    pub slot_program: PathBuf,
    pub args: Vec<OsString>,
    pub env: Vec<(String, String)>,
    pub cwd: PathBuf,
    pub assigned_devices: Vec<usize>,
}

impl PlannedSlot {
    pub fn argv_strings(&self) -> Vec<String> {
        let mut out = vec![self.program.to_string_lossy().into_owned()];
        out.extend(
            self.args
                .iter()
                .map(|arg| arg.to_string_lossy().into_owned()),
        );
        out
    }

    pub fn env_value(&self, key: &str) -> Option<&str> {
        self.env
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    }
}

#[derive(Clone, Debug)]
pub struct RuntimePlan {
    pub screen_width: u32,
    pub screen_height: u32,
    pub layout: LayoutChoice,
    pub display: DisplayBackend,
    pub gamescope: Option<PathBuf>,
    pub bwrap: PathBuf,
    pub slots: Vec<PlannedSlot>,
    pub devices: Vec<RuntimeDevice>,
}

fn set_env(env: &mut Vec<(String, String)>, key: &str, value: impl Into<String>) {
    let value = value.into();
    if let Some((_, existing)) = env.iter_mut().find(|(name, _)| name == key) {
        *existing = value;
    } else {
        env.push((key.to_string(), value));
    }
}

fn push_arg(args: &mut Vec<OsString>, value: &str) {
    args.push(OsString::from(value));
}

fn push_os_arg(args: &mut Vec<OsString>, value: &Path) {
    args.push(value.as_os_str().to_owned());
}

fn push_bwrap_args(
    args: &mut Vec<OsString>,
    slot: &SlotRequest,
    devices: &[RuntimeDevice],
    config: &RuntimeConfig,
) {
    push_arg(args, "--die-with-parent");
    push_arg(args, "--dev-bind");
    push_arg(args, "/");
    push_arg(args, "/");
    push_arg(args, "--tmpfs");
    push_arg(args, "/tmp");

    if let Some(appdir) = &config.appdir {
        push_arg(args, "--bind");
        push_os_arg(args, appdir);
        push_os_arg(args, appdir);
    }

    // Only expose this slot's assigned gamepads; other input devices are masked exactly like
    // PartyDeck's compatibility isolation, not advertised as a complete security sandbox.
    push_arg(args, "--tmpfs");
    push_arg(args, "/dev/input");
    for (index, device) in devices.iter().enumerate() {
        let mask = !device.enabled
            || (!slot.devices.contains(&index) && device.class == DeviceClass::Gamepad);
        if mask {
            for hidraw in &device.hidraw_paths {
                push_arg(args, "--bind");
                push_arg(args, "/dev/null");
                push_os_arg(args, &hidraw.sandbox_path);
            }
            continue;
        }
        push_arg(args, "--dev-bind");
        push_os_arg(args, &device.event.host_path);
        push_os_arg(args, &device.event.sandbox_path);
        for js in &device.js_siblings {
            push_arg(args, "--dev-bind");
            push_os_arg(args, &js.host_path);
            push_os_arg(args, &js.sandbox_path);
        }
    }

    if config.appdir.is_some() {
        push_arg(args, "--unsetenv");
        push_arg(args, "VK_DRIVER_FILES");
    }

    push_os_arg(args, &slot.program);
    for arg in &slot.args {
        args.push(OsString::from(arg));
    }
}

/// Build a deterministic runtime plan. Pure: no filesystem, PATH or process access.
pub fn build_plan(request: &RuntimeRequest) -> Result<RuntimePlan, RuntimeError> {
    let slot_count = request.slots.len();
    if slot_count == 0 {
        return Err(RuntimeError::Geometry(
            "at least one slot is required".into(),
        ));
    }
    request
        .layout
        .support(slot_count)
        .map_err(|reason| RuntimeError::Geometry(reason.to_string()))?;
    if request.screen_width == 0 || request.screen_height == 0 {
        return Err(RuntimeError::Geometry("screen must be non-zero".into()));
    }
    let rects = compute_layout(
        request.screen_width,
        request.screen_height,
        slot_count,
        request.layout,
    );
    if rects.len() != slot_count {
        return Err(RuntimeError::Geometry(
            "geometry did not return one rectangle per slot".into(),
        ));
    }

    let mut planned_slots = Vec::with_capacity(slot_count);
    for (index, (slot, rect)) in request.slots.iter().zip(rects.iter().copied()).enumerate() {
        for device_index in &slot.devices {
            if *device_index >= request.devices.len() {
                return Err(RuntimeError::Geometry(format!(
                    "slot {index} references unknown device index {device_index}"
                )));
            }
        }
        if rect.w <= 0 || rect.h <= 0 {
            return Err(RuntimeError::Geometry(format!(
                "slot {index} has empty panel {}x{}",
                rect.w, rect.h
            )));
        }

        let mut env = Vec::new();
        set_env(&mut env, "SDL_VIDEODRIVER", "x11");
        set_env(&mut env, "SDL_JOYSTICK_HIDAPI", "0");
        set_env(&mut env, "ENABLE_GAMESCOPE_WSI", "0");
        if let Some(api) = &request.config.sdl_dynamic_api {
            set_env(&mut env, "SDL_DYNAMIC_API", api.to_string_lossy());
        }
        if request.config.pad_filter != PadFilter::NoSteamInput {
            set_env(
                &mut env,
                "SDL_GAMECONTROLLER_ALLOW_STEAM_VIRTUAL_GAMEPAD",
                "1",
            );
        }
        if request.config.pad_filter == PadFilter::OnlySteamInput {
            // PartyDeck's ignore list is large; M4 keeps the switch contract and accepts an
            // explicit list only when supplied by the caller in future runtime work.
            set_env(&mut env, "SDL_GAMECONTROLLER_IGNORE_DEVICES", "");
        }
        if let Some(home) = &slot.home_dir {
            set_env(&mut env, "HOME", home.to_string_lossy());
        }
        for (key, value) in &slot.env {
            set_env(&mut env, key, value.clone());
        }

        let mut args: Vec<OsString> = Vec::new();
        let program = if request.config.use_gamescope {
            push_arg(&mut args, "-W");
            push_arg(&mut args, &rect.w.to_string());
            push_arg(&mut args, "-H");
            push_arg(&mut args, &rect.h.to_string());
            if request.config.gamescope_force_grab_cursor {
                push_arg(&mut args, "--force-grab-cursor");
            }
            if request.config.gamescope_sdl_backend {
                push_arg(&mut args, "--backend=sdl");
                push_arg(&mut args, &format!("--display-index={}", slot.monitor));
            }
            if request.config.kbm_support {
                let mut has_keyboard = false;
                let mut has_mouse = false;
                let mut held = String::new();
                for device_index in &slot.devices {
                    let device = &request.devices[*device_index];
                    match device.class {
                        DeviceClass::Keyboard => {
                            has_keyboard = true;
                            held.push_str(&device.event.sandbox_path.to_string_lossy());
                            held.push(',');
                        }
                        DeviceClass::Mouse => {
                            has_mouse = true;
                            held.push_str(&device.event.sandbox_path.to_string_lossy());
                            held.push(',');
                        }
                        _ => {}
                    }
                }
                if has_keyboard {
                    push_arg(&mut args, "--backend-disable-keyboard");
                }
                if has_mouse {
                    push_arg(&mut args, "--backend-disable-mouse");
                }
                if !held.is_empty() {
                    push_arg(&mut args, &format!("--libinput-hold-dev={held}"));
                    push_arg(&mut args, "--grab");
                }
            }
            push_arg(&mut args, "--");
            push_os_arg(&mut args, &request.config.bwrap);
            push_bwrap_args(&mut args, slot, &request.devices, &request.config);
            request.config.gamescope.clone()
        } else {
            push_bwrap_args(&mut args, slot, &request.devices, &request.config);
            request.config.bwrap.clone()
        };

        planned_slots.push(PlannedSlot {
            index,
            label: slot.label.clone(),
            rect,
            monitor: slot.monitor,
            program,
            slot_program: slot.program.clone(),
            args,
            env,
            cwd: slot.cwd.clone(),
            assigned_devices: slot.devices.clone(),
        });
    }

    Ok(RuntimePlan {
        screen_width: request.screen_width,
        screen_height: request.screen_height,
        layout: request.layout,
        display: if request.config.use_gamescope {
            DisplayBackend::Gamescope
        } else {
            DisplayBackend::DirectBwrap
        },
        gamescope: request
            .config
            .use_gamescope
            .then(|| request.config.gamescope.clone()),
        bwrap: request.config.bwrap.clone(),
        slots: planned_slots,
        devices: request.devices.clone(),
    })
}

/// Sanitized human summary safe for logs: no command paths, device nodes or environment values.
pub fn sanitized_summary(plan: &RuntimePlan) -> String {
    let display = match plan.display {
        DisplayBackend::Gamescope => "gamescope+bwrap",
        DisplayBackend::DirectBwrap => "direct-bwrap-test",
    };
    let mut lines = vec![format!(
        "screen={}x{} layout={:?} backend={display} slots={}",
        plan.screen_width,
        plan.screen_height,
        plan.layout,
        plan.slots.len()
    )];
    for slot in &plan.slots {
        let env_keys: Vec<&str> = slot.env.iter().map(|(key, _)| key.as_str()).collect();
        let masked = plan
            .devices
            .iter()
            .enumerate()
            .filter(|(index, device)| {
                !device.enabled
                    || (!slot.assigned_devices.contains(index)
                        && device.class == DeviceClass::Gamepad)
            })
            .count();
        lines.push(format!(
            "slot[{}] label={} panel={}x{} at={},{} assigned_gamepads={} masked_devices={} env_keys=[{}]",
            slot.index,
            slot.label,
            slot.rect.w,
            slot.rect.h,
            slot.rect.x,
            slot.rect.y,
            slot.assigned_devices.len(),
            masked,
            env_keys.join(",")
        ));
    }
    lines.join("\n")
}
