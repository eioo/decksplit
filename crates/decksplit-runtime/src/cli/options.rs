//! CLI argument parsing for the M4 runtime adapter.

use std::path::PathBuf;

use decksplit_core::geometry::LayoutChoice;
use decksplit_platform::DeviceClass;

pub(crate) struct CliOptions {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) layout: LayoutChoice,
    pub(crate) slots: usize,
    pub(crate) display: String,
    pub(crate) program: Option<PathBuf>,
    pub(crate) program_args: Vec<String>,
    pub(crate) devices: Vec<DeviceSpec>,
    pub(crate) masked_hidraw: Vec<PathBuf>,
    pub(crate) duration_ms: u64,
    pub(crate) spawn_delay_ms: u64,
    pub(crate) grace_ms: u64,
    pub(crate) kill_ms: u64,
    pub(crate) wait_ms: u64,
    pub(crate) cancel_after_ms: u64,
    pub(crate) out: Option<PathBuf>,
    pub(crate) enable_kwin: bool,
    pub(crate) dry_run: bool,
}

pub(crate) struct DeviceSpec {
    pub(crate) slot: usize,
    pub(crate) class: DeviceClass,
    pub(crate) host: PathBuf,
    pub(crate) sandbox: PathBuf,
}

fn usage() -> &'static str {
    "decksplit-runtime-cli [OPTIONS]\n\
     --screen WxH                 screen size (default 1280x800)\n\
     --layout NAME                top-bottom | left-right | automatic (default top-bottom)\n\
     --slots N                    1..4 slots (default 2)\n\
     --display NAME               gamescope | direct (default gamescope)\n\
     --program PATH               slot program (default sibling decksplit-slot-probe)\n\
     --program-arg VALUE          extra argument for custom program (repeatable)\n\
     --device SLOT:CLASS:HOST[:SANDBOX]  assign device (repeatable)\n\
     --mask-hidraw PATH           add masked hidraw path for isolation testing (repeatable)\n\
     --duration-ms N              probe run duration (default 150)\n\
     --spawn-delay-ms N           delay between slot starts (default 50)\n\
     --grace-ms N                 SIGTERM grace timeout (default 1500)\n\
     --kill-ms N                  SIGKILL timeout (default 1000)\n\
     --wait-ms N                  max wait before stop; 0 waits until exit (default 0)\n\
     --cancel-after-ms N          stop session after N ms for cancellation tests (default 0)\n\
     --out DIR                    logs/reports/manifest directory\n\
     --enable-kwin                load KWin split-screen script explicitly (off by default)\n\
     --dry-run                    print sanitized plan and exit\n\
     --help"
}

fn parse_screen(raw: &str) -> Result<(u32, u32), String> {
    let (width, height) = raw
        .split_once('x')
        .ok_or_else(|| "--screen must be WxH".to_string())?;
    let width: u32 = width
        .parse()
        .map_err(|_| "--screen width must be an integer".to_string())?;
    let height: u32 = height
        .parse()
        .map_err(|_| "--screen height must be an integer".to_string())?;
    if width == 0 || height == 0 {
        return Err("--screen values must be non-zero".into());
    }
    Ok((width, height))
}

fn parse_layout(raw: &str) -> Result<LayoutChoice, String> {
    match raw {
        "top-bottom" | "horizontal" => Ok(LayoutChoice::TopBottom),
        "left-right" | "vertical" => Ok(LayoutChoice::LeftRight),
        "automatic" | "auto" => Ok(LayoutChoice::Automatic),
        other => Err(format!("unknown layout: {other}")),
    }
}

fn parse_class(raw: &str) -> Result<DeviceClass, String> {
    match raw {
        "gamepad" => Ok(DeviceClass::Gamepad),
        "keyboard" => Ok(DeviceClass::Keyboard),
        "mouse" => Ok(DeviceClass::Mouse),
        "other" => Ok(DeviceClass::Other),
        other => Err(format!("unknown device class: {other}")),
    }
}

fn parse_device_spec(
    raw: &str,
    slots: usize,
    next_sandbox_event: &mut u32,
) -> Result<DeviceSpec, String> {
    let parts: Vec<&str> = raw.splitn(4, ':').collect();
    if parts.len() < 3 {
        return Err("--device must be SLOT:CLASS:HOST[:SANDBOX]".into());
    }
    let slot: usize = parts[0]
        .parse()
        .map_err(|_| "--device slot must be an integer".to_string())?;
    if slot >= slots {
        return Err(format!(
            "--device slot {slot} out of range for {slots} slots"
        ));
    }
    let class = parse_class(parts[1])?;
    let host = PathBuf::from(parts[2]);
    let sandbox = if parts.len() >= 4 && !parts[3].is_empty() {
        PathBuf::from(parts[3])
    } else {
        let path = PathBuf::from(format!("/dev/input/event{}", *next_sandbox_event));
        *next_sandbox_event += 1;
        path
    };
    Ok(DeviceSpec {
        slot,
        class,
        host,
        sandbox,
    })
}

pub(crate) fn parse_args() -> Result<CliOptions, String> {
    let mut options = CliOptions {
        width: 1280,
        height: 800,
        layout: LayoutChoice::TopBottom,
        slots: 2,
        display: "gamescope".into(),
        program: None,
        program_args: Vec::new(),
        devices: Vec::new(),
        masked_hidraw: Vec::new(),
        duration_ms: 150,
        spawn_delay_ms: 50,
        grace_ms: 1500,
        kill_ms: 1000,
        wait_ms: 0,
        cancel_after_ms: 0,
        out: None,
        enable_kwin: false,
        dry_run: false,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = |name: &str| {
            args.next()
                .ok_or_else(|| format!("missing value for {name}"))
        };
        match arg.as_str() {
            "--screen" => {
                let (width, height) = parse_screen(&value("--screen")?)?;
                options.width = width;
                options.height = height;
            }
            "--layout" => options.layout = parse_layout(&value("--layout")?)?,
            "--slots" => {
                options.slots = value("--slots")?
                    .parse()
                    .map_err(|_| "--slots must be an integer".to_string())?;
            }
            "--display" => {
                let display = value("--display")?;
                if display != "gamescope" && display != "direct" {
                    return Err("--display must be gamescope or direct".into());
                }
                options.display = display;
            }
            "--program" => options.program = Some(PathBuf::from(value("--program")?)),
            "--program-arg" => options.program_args.push(value("--program-arg")?),
            "--device" => {
                let _ = value("--device")?;
            }
            "--mask-hidraw" => options
                .masked_hidraw
                .push(PathBuf::from(value("--mask-hidraw")?)),
            "--duration-ms" => {
                options.duration_ms = value("--duration-ms")?
                    .parse()
                    .map_err(|_| "--duration-ms must be an integer".to_string())?;
            }
            "--spawn-delay-ms" => {
                options.spawn_delay_ms = value("--spawn-delay-ms")?
                    .parse()
                    .map_err(|_| "--spawn-delay-ms must be an integer".to_string())?;
            }
            "--grace-ms" => {
                options.grace_ms = value("--grace-ms")?
                    .parse()
                    .map_err(|_| "--grace-ms must be an integer".to_string())?;
            }
            "--kill-ms" => {
                options.kill_ms = value("--kill-ms")?
                    .parse()
                    .map_err(|_| "--kill-ms must be an integer".to_string())?;
            }
            "--wait-ms" => {
                options.wait_ms = value("--wait-ms")?
                    .parse()
                    .map_err(|_| "--wait-ms must be an integer".to_string())?;
            }
            "--cancel-after-ms" => {
                options.cancel_after_ms = value("--cancel-after-ms")?
                    .parse()
                    .map_err(|_| "--cancel-after-ms must be an integer".to_string())?;
            }
            "--out" => options.out = Some(PathBuf::from(value("--out")?)),
            "--enable-kwin" => options.enable_kwin = true,
            "--dry-run" => options.dry_run = true,
            "--help" | "-h" => {
                println!("{}", usage());
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    if options.slots == 0 || options.slots > 4 {
        return Err("--slots must be between 1 and 4".into());
    }
    options
        .layout
        .support(options.slots)
        .map_err(|reason| reason.to_string())?;

    // Reparse --device specs now that slots is known. The placeholder pass above is replaced by
    // scanning raw args again to preserve order and values exactly.
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    options.devices.clear();
    let mut next_event = 41u32;
    let mut index = 0;
    while index < raw_args.len() {
        if raw_args[index] == "--device" {
            let raw = raw_args
                .get(index + 1)
                .ok_or_else(|| "missing value for --device".to_string())?;
            options
                .devices
                .push(parse_device_spec(raw, options.slots, &mut next_event)?);
            index += 2;
        } else {
            index += 1;
        }
    }
    Ok(options)
}
