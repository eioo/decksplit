//! M5 bridge-event and exit application for the live session screen.

use decksplit_core::geometry::LayoutChoice;
use decksplit_runtime::BridgeEvent;
use rune::{LiveRegion, Tx};

use crate::model::State;
use crate::session_runtime::{LiveSessionPhase, LiveSessionStage, LiveSlotStatus};
use crate::session_worker::SessionDone;

fn clean_text(raw: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (count, ch) in raw.chars().enumerate() {
        if count >= max_chars {
            break;
        }
        if ch == '\n' || ch == '\r' || ch == '\t' {
            out.push(' ');
        } else if !ch.is_control() {
            out.push(ch);
        }
    }
    out.trim().to_string()
}

fn field_str<'a>(event: &'a BridgeEvent, key: &str) -> Option<&'a str> {
    event.payload.get(key).and_then(|value| value.as_str())
}

fn field_i64(event: &BridgeEvent, key: &str) -> Option<i64> {
    event.payload.get(key).and_then(|value| value.as_i64())
}

fn phase_meta(phase: &LiveSessionPhase) -> (usize, LayoutChoice, String) {
    (phase.slots, phase.layout, phase.summary.clone())
}

pub(crate) fn set_live_failure(state: &mut State, message: String, tx: &mut Tx) {
    let message = clean_text(&message, 1200);
    let (slots, layout, summary) = state
        .live_session
        .phase
        .as_ref()
        .map(phase_meta)
        .unwrap_or((0, LayoutChoice::Automatic, String::new()));
    state.live_session.phase = Some(LiveSessionPhase {
        stage: LiveSessionStage::Failed {
            message: message.clone(),
        },
        slots,
        layout,
        summary,
    });
    state.log(format!("Play could not start — {message}"));
    tx.announce(format!("Session failed: {message}"), LiveRegion::Assertive);
    tx.focus_when_shown("session-return-lobby", true);
    tx.instant();
}

fn apply_bridge_event(state: &mut State, event: BridgeEvent) -> bool {
    let Some(position) = state
        .live_session
        .slots
        .iter()
        .position(|slot| slot.index == event.slot_index)
    else {
        return false;
    };
    let mut log_lines: Vec<String> = Vec::new();
    let mut new_warnings: Vec<String> = Vec::new();
    {
        let live = &mut state.live_session;
        let slot = &mut live.slots[position];
        match event.event.as_str() {
            "prepared" => {
                let controlify = event
                    .payload
                    .get("controlify_detected")
                    .and_then(|value| value.as_bool());
                slot.controlify = controlify;
                let mut warnings = Vec::new();
                if let Some(items) = event
                    .payload
                    .get("warnings")
                    .and_then(|value| value.as_array())
                {
                    for item in items {
                        if let Some(text) = item.as_str() {
                            let text = clean_text(text, 400);
                            if !text.is_empty() {
                                warnings.push(text);
                            }
                        }
                    }
                }
                if controlify == Some(false) && warnings.is_empty() {
                    warnings.push("Controlify not detected — launch continues.".into());
                }
                slot.warnings = warnings.clone();
                for warning in warnings {
                    if !live.warnings.contains(&warning) {
                        live.warnings.push(warning.clone());
                        new_warnings.push(warning);
                    }
                }
                let instance = field_str(&event, "instance_id").unwrap_or("instance");
                let fullscreen = field_str(&event, "fullscreen").unwrap_or("configured");
                slot.status = LiveSlotStatus::Prepared;
                log_lines.push(format!(
                    "Prepared {}: instance {instance}, {fullscreen}",
                    slot.alias
                ));
            }
            "starting" => {
                slot.status = LiveSlotStatus::Starting;
                log_lines.push(format!("Launching Prism for {}", slot.alias));
            }
            "child_started" => {
                let pid = field_i64(&event, "pid").map(|value| value as u32);
                slot.status = LiveSlotStatus::Running { pid };
                log_lines.push(format!(
                    "Prism started for {}{}",
                    slot.alias,
                    pid.map(|pid| format!(" (pid {pid})")).unwrap_or_default()
                ));
            }
            "exited" => {
                let exit_code = field_i64(&event, "exit_code").map(|value| value as i32);
                let signal = field_i64(&event, "signal").map(|value| value as i32);
                slot.status = LiveSlotStatus::Exited { exit_code, signal };
                log_lines.push(format!(
                    "{} exited (code {exit_code:?}, signal {signal:?})",
                    slot.alias
                ));
            }
            "error" => {
                let code = field_str(&event, "code").unwrap_or("error");
                let message =
                    clean_text(field_str(&event, "message").unwrap_or("Bridge error"), 400);
                slot.status = LiveSlotStatus::Failed {
                    message: message.clone(),
                };
                log_lines.push(format!(
                    "Bridge error for {} ({code}): {message}",
                    slot.alias
                ));
            }
            _ => return false,
        }
        let Some(phase) = live.phase.as_mut() else {
            return false;
        };
        if !matches!(
            phase.stage,
            LiveSessionStage::Stopping | LiveSessionStage::Failed { .. }
        ) {
            let all_running = live
                .slots
                .iter()
                .all(|slot| matches!(slot.status, LiveSlotStatus::Running { .. }));
            let any_progress = live
                .slots
                .iter()
                .any(|slot| !matches!(slot.status, LiveSlotStatus::Preparing));
            phase.stage = if all_running {
                LiveSessionStage::Running
            } else if any_progress {
                LiveSessionStage::Launching
            } else {
                LiveSessionStage::Preparing
            };
        }
    }
    for line in log_lines {
        state.log(line);
    }
    for warning in new_warnings {
        state.log(format!("Bridge warning — launch continues: {warning}"));
    }
    true
}

fn failure_from_done(done: &SessionDone) -> Option<String> {
    let mut failures = Vec::new();
    if let Some(error) = &done.error
        && !error.trim().is_empty()
    {
        failures.push(clean_text(error, 800));
    }
    for outcome in &done.outcomes {
        if outcome.succeeded() {
            continue;
        }
        if let Some(error) = &outcome.error {
            failures.push(clean_text(error, 300));
        } else {
            failures.push(format!(
                "slot {} ({}) exited with code {:?}, signal {:?}",
                outcome.slot_index, outcome.label, outcome.exit_code, outcome.signal
            ));
        }
    }
    if let Some(error) = &done.kwin_error {
        failures.push(format!("KWin cleanup failed: {}", clean_text(error, 300)));
    }
    (!failures.is_empty()).then(|| failures.join("; "))
}

fn apply_done(state: &mut State, done: SessionDone, tx: &mut Tx) -> bool {
    state.live_session.log_dir = Some(done.log_dir.clone());
    if let Some(message) = failure_from_done(&done) {
        let forced = done.outcomes.iter().any(|outcome| outcome.forced);
        if forced {
            state.log("Owned slot process group required forced cleanup after grace timeout");
        }
        set_live_failure(state, message, tx);
        return true;
    }
    let forced = done.outcomes.iter().any(|outcome| outcome.forced);
    if forced {
        state.log("Owned slot process group required forced cleanup after grace timeout");
    }
    state.live_session.phase = None;
    state.live_session.slots.clear();
    state.live_session.warnings.clear();
    state.live_session.log_dir = None;
    if done.cancelled
        || done
            .outcomes
            .iter()
            .any(|outcome| outcome.stopped_by_request)
    {
        state.log("Session cancelled — owned slots stopped; returned to lobby");
        tx.announce("Session cancelled; returned to lobby", LiveRegion::Polite);
    } else {
        state.log("Session finished — all slots exited; returned to lobby");
        tx.announce("Session finished; returned to lobby", LiveRegion::Polite);
    }
    tx.focus_when_shown("play", true);
    tx.instant();
    true
}

pub fn poll_session(state: &mut State, _seconds: f64, tx: &mut Tx) -> bool {
    if state.live_session.phase.is_none() {
        return false;
    }
    let (events, done) = {
        let Ok(mut inbox) = state.live_session.inbox.lock() else {
            return false;
        };
        (std::mem::take(&mut inbox.events), inbox.done.take())
    };
    let mut changed = false;
    for event in events {
        changed |= apply_bridge_event(state, event);
    }
    if let Some(done) = done {
        changed |= apply_done(state, done, tx);
    }
    if changed {
        tx.instant();
    }
    changed
}
