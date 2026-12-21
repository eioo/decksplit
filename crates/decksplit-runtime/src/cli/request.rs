//! Build a runtime request from CLI options.

use std::path::{Path, PathBuf};

use crate::plan::{DeviceNode, RuntimeConfig, RuntimeDevice, RuntimeRequest, SlotRequest};
use decksplit_core::geometry::compute_layout;
use decksplit_platform::DeviceClass;

use super::options::CliOptions;

pub(crate) fn build_request(
    options: &CliOptions,
    out_dir: &Path,
) -> Result<RuntimeRequest, String> {
    let default_probe = std::env::current_exe()
        .map_err(|error| format!("cannot locate CLI executable: {error}"))?
        .parent()
        .ok_or_else(|| "CLI executable has no parent directory".to_string())?
        .join("decksplit-slot-probe");
    let program = options.program.clone().unwrap_or(default_probe);
    let using_probe = options.program.is_none();
    let cwd = std::env::current_dir().map_err(|error| format!("cwd: {error}"))?;
    let rects = compute_layout(options.width, options.height, options.slots, options.layout);

    let mut devices: Vec<RuntimeDevice> = options
        .devices
        .iter()
        .map(|spec| RuntimeDevice {
            class: spec.class,
            enabled: true,
            event: DeviceNode {
                host_path: spec.host.clone(),
                sandbox_path: spec.sandbox.clone(),
            },
            js_siblings: Vec::new(),
            hidraw_paths: Vec::new(),
        })
        .collect();
    for (index, path) in options.masked_hidraw.iter().enumerate() {
        devices.push(RuntimeDevice {
            class: DeviceClass::Gamepad,
            enabled: true,
            event: DeviceNode {
                host_path: PathBuf::from("/dev/null"),
                sandbox_path: PathBuf::from(format!("/dev/input/event9{index}")),
            },
            js_siblings: Vec::new(),
            hidraw_paths: vec![DeviceNode {
                host_path: PathBuf::from("/dev/null"),
                sandbox_path: path.clone(),
            }],
        });
    }

    let mut slots = Vec::with_capacity(options.slots);
    for (index, rect) in rects.iter().enumerate() {
        let mut slot = SlotRequest::new(format!("slot-{index}"), &program, &cwd);
        slot.env
            .push(("DECKSPLIT_SLOT_INDEX".into(), index.to_string()));
        slot.env
            .push(("DECKSPLIT_SLOT_WIDTH".into(), rect.w.to_string()));
        slot.env
            .push(("DECKSPLIT_SLOT_HEIGHT".into(), rect.h.to_string()));
        slot.env
            .push(("DECKSPLIT_SLOT_X".into(), rect.x.to_string()));
        slot.env
            .push(("DECKSPLIT_SLOT_Y".into(), rect.y.to_string()));
        for spec_index in 0..options.devices.len() {
            if options.devices[spec_index].slot == index {
                slot.devices.push(spec_index);
            }
        }
        if using_probe {
            let report = out_dir.join(format!("slot-{index}-report.json"));
            slot.args = vec![
                "--slot-index".into(),
                index.to_string(),
                "--panel-width".into(),
                rect.w.to_string(),
                "--panel-height".into(),
                rect.h.to_string(),
                "--x".into(),
                rect.x.to_string(),
                "--y".into(),
                rect.y.to_string(),
                "--run-ms".into(),
                options.duration_ms.to_string(),
                "--report".into(),
                report.to_string_lossy().into_owned(),
            ];
        }
        slot.args.extend(options.program_args.iter().cloned());
        slots.push(slot);
    }

    let config = RuntimeConfig {
        use_gamescope: options.display == "gamescope",
        ..RuntimeConfig::default()
    };
    let request = RuntimeRequest {
        screen_width: options.width,
        screen_height: options.height,
        layout: options.layout,
        devices,
        slots,
        config,
    };
    Ok(request)
}
