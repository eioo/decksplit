//! Interactive split-screen canvas rendered from the authoritative core geometry.

use decksplit_core::ActiveSlot;
use decksplit_core::geometry::{LayoutChoice, PreviewFit, compute_layout};

use crate::lobby_view::layout::layout_controls;
use crate::model::State;
use crate::theme::icons;
use crate::ui::{
    BODY_MED, CAPTION, CAPTION_MED, PREVIEW_NAME, PREVIEW_NAME_SMALL, Ui, focusable_with, icon,
    section_title,
};
use rune::{Align, El, col, el, row, text};

const SOURCE_W: u32 = 1280;
const SOURCE_H: u32 = 800;

fn region_name(slots: usize, layout: LayoutChoice, index: usize) -> &'static str {
    match (slots, layout.resolve(slots), index) {
        (0 | 1, _, _) => "full screen",
        (2, LayoutChoice::LeftRight, 0) => "left region",
        (2, LayoutChoice::LeftRight, _) => "right region",
        (2, _, 0) => "top region",
        (2, _, _) => "bottom region",
        (3, _, 0) => "left region",
        (3, _, 1) => "top right region",
        (3, _, _) => "bottom right region",
        (4, _, 0) => "top left region",
        (4, _, 1) => "top right region",
        (4, _, 2) => "bottom left region",
        (_, _, _) => "bottom right region",
    }
}

fn region_content(slot: &ActiveSlot, index: usize, width: f32, height: f32, ui: &Ui) -> El {
    let color = crate::theme::player_color(0); // filled with actual player colour by wrapper
    let _ = color;
    let compact = width < 190.0 || height < 96.0;
    let pad = if compact { 10.0 } else { 14.0 };
    let status_color = if slot.persistent {
        ui.p.success
    } else {
        ui.p.warning
    };
    let position = format!("Player {}", index + 1);
    let name = text(slot.display_name.clone())
        .font(if compact {
            PREVIEW_NAME_SMALL
        } else {
            PREVIEW_NAME
        })
        .color(ui.p.text_primary)
        .truncate();
    let mut content = col()
        .w_full()
        .h_full()
        .justify_center()
        .padding(pad)
        .gap(if compact { 2.0 } else { 4.0 })
        .child(
            row()
                .gap(6.0)
                .center_y()
                .child(
                    text(position)
                        .font(CAPTION_MED)
                        .color(ui.p.text_secondary)
                        .truncate(),
                )
                .child(icon(
                    if slot.persistent {
                        &icons::CHECK
                    } else {
                        &icons::WARNING
                    },
                    14.0,
                    status_color,
                )),
        )
        .child(name);
    if height >= 72.0 && width >= 150.0 {
        content = content.child(
            text(slot.controller_name.clone())
                .font(CAPTION)
                .color(ui.p.text_secondary)
                .truncate(),
        );
    }
    content
}

/// Render the actual display proportions as a dark bezel plus exact mapped slot regions.
pub fn preview_canvas(s: &State, ui: &Ui, screen_w: f32, interactive: bool) -> El {
    let screen_h = screen_w * SOURCE_H as f32 / SOURCE_W as f32;
    let bezel = if ui.comfortable() { 12.0 } else { 10.0 };
    let frame_key = if interactive {
        "preview-frame"
    } else {
        "session-layout-preview"
    };
    let screen_key = if interactive {
        "preview-screen"
    } else {
        "session-screen"
    };
    let active = s.lobby.active_slots();
    let slots = active.len();

    let mut screen = el()
        .key(screen_key)
        .size(screen_w, screen_h)
        .radius(6.0)
        .fill(ui.p.preview_frame);

    if slots == 0 {
        screen = screen.child(
            col()
                .absolute(0.0, 0.0)
                .size(screen_w, screen_h)
                .center()
                .padding(18.0)
                .gap(6.0)
                .child(icon(&icons::CONTROLLER, 26.0, ui.p.text_muted))
                .child(
                    text("No active players")
                        .font(BODY_MED)
                        .color(ui.p.text_secondary),
                )
                .child(
                    text("Add a player with a controller to see the split-screen preview.")
                        .font(CAPTION)
                        .color(ui.p.text_muted)
                        .align(Align::Center)
                        .max_w(screen_w - 48.0)
                        .wrap(),
                ),
        );
    } else {
        let rects = compute_layout(SOURCE_W, SOURCE_H, slots, s.lobby.layout.resolve(slots));
        let fit = PreviewFit::fit(SOURCE_W, SOURCE_H, screen_w, screen_h);
        for (index, (rect, slot)) in rects.iter().zip(active.iter()).enumerate() {
            let mapped = fit.map_rect(*rect);
            let color = s.player_color(&slot.player_id);
            let highlight =
                interactive && s.focused_preview_player.as_deref() == Some(slot.player_id.as_str());
            let label = format!(
                "Player {}, {}, {}, {} — {}",
                index + 1,
                slot.display_name,
                slot.controller_name,
                if slot.persistent {
                    "connected"
                } else {
                    "session only"
                },
                region_name(slots, s.lobby.layout, index)
            );
            let mut region = if interactive {
                let player_id = slot.player_id.clone();
                let opener = format!("preview.region:{}", slot.player_id);
                let id_for_focus = slot.player_id.clone();
                focusable_with(
                    el(),
                    format!("preview.region:{}", slot.player_id),
                    label,
                    ui,
                )
                .absolute(mapped.x, mapped.y)
                .size(mapped.w, mapped.h)
                .fill(color.tint)
                .hover_fill(color.avatar)
                .press_fill(color.avatar)
                .border(
                    if highlight { 1.5 } else { 1.0 },
                    if highlight {
                        color.accent
                    } else {
                        ui.p.preview_frame
                    },
                )
                .chain_on_focus_change(move |s: &mut State, focused, _| {
                    if focused {
                        s.focused_preview_player = Some(id_for_focus.clone());
                    } else if s.focused_preview_player.as_deref() == Some(id_for_focus.as_str()) {
                        s.focused_preview_player = None;
                    }
                })
                .on_press(move |s: &mut State| s.open_player_details(&player_id, opener.clone()))
            } else {
                el().key(format!("session.region:{}", slot.player_id))
                    .absolute(mapped.x, mapped.y)
                    .size(mapped.w, mapped.h)
                    .fill(color.tint)
                    .border(1.0, ui.p.preview_frame)
            };
            region = region.child(region_content(slot, index, mapped.w, mapped.h, ui));
            screen = screen.child(region);
        }
        // Shared domain boundaries drawn as thin 1px overlays: never fake per-region gutters.
        let mut lines: Vec<El> = Vec::new();
        match (slots, s.lobby.layout.resolve(slots)) {
            (2 | 4, _) => {
                let boundary_x = rects[0].right();
                let boundary_y = rects[0].bottom();
                if slots == 4 {
                    let x = fit.origin_x + boundary_x as f32 * fit.scale;
                    lines.push(
                        el().absolute(x - 0.5, fit.origin_y)
                            .size(1.0, fit.height)
                            .fill(ui.p.preview_frame),
                    );
                }
                let y = fit.origin_y + boundary_y as f32 * fit.scale;
                lines.push(
                    el().absolute(fit.origin_x, y - 0.5)
                        .size(fit.width, 1.0)
                        .fill(ui.p.preview_frame),
                );
            }
            (3, _) => {
                let x = fit.origin_x + rects[0].right() as f32 * fit.scale;
                lines.push(
                    el().absolute(x - 0.5, fit.origin_y)
                        .size(1.0, fit.height)
                        .fill(ui.p.preview_frame),
                );
                let y = fit.origin_y + rects[1].bottom() as f32 * fit.scale;
                lines.push(
                    el().absolute(x, y - 0.5)
                        .size(screen_w - x, 1.0)
                        .fill(ui.p.preview_frame),
                );
            }
            _ => {}
        }
        for line in lines {
            screen = screen.child(line);
        }
    }

    col()
        .key(frame_key)
        .size(screen_w + 2.0 * bezel, screen_h + 2.0 * bezel)
        .padding(bezel)
        .radius(12.0)
        .fill(ui.p.surface_raised)
        .border(1.0, ui.p.separator)
        .child(screen)
}

pub fn preview_section(s: &State, ui: &Ui) -> El {
    let screen_w = ui
        .preview_screen_w
        .min(ui.preview_column_width() - 24.0)
        .max(260.0);
    let heading = row()
        .w_full()
        .center_y()
        .justify_between()
        .gap(12.0)
        .child(section_title("Your split screen", ui))
        .child(
            text("1280 × 800")
                .key("preview-source")
                .font(CAPTION_MED)
                .color(ui.p.text_secondary),
        );
    col()
        .key("preview-section")
        .w_full()
        .gap(ui.section_gap)
        .child(heading)
        .child(
            row()
                .w_full()
                .justify_center()
                .child(preview_canvas(s, ui, screen_w, true)),
        )
        .child(layout_controls(s, ui))
}
