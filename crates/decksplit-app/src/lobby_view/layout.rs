//! Layout picker card and slot previews.

use decksplit_core::geometry::{LayoutChoice, SlotRect, compute_layout};

use crate::model::State;
use crate::ui::{LABEL, SMALL, TINY, Ui, badge, card, focusable, section_title};
use rune::{El, col, el, row, text};

fn mini_layout_icon(choice: LayoutChoice, slots: usize, ui: &Ui) -> El {
    let resolved = choice.resolve(slots);
    let rects = compute_layout(1280, 800, slots.clamp(1, 4), resolved);
    let mut icon = el()
        .size(26.0, 18.0)
        .radius(4.0)
        .fill(ui.p.bg)
        .border(1.0, ui.p.border);
    for (i, r) in rects.iter().enumerate() {
        let w = (r.w as f32 / 1280.0 * 26.0 - 2.0).max(3.0);
        let h = (r.h as f32 / 800.0 * 18.0 - 2.0).max(3.0);
        let x = r.x as f32 / 1280.0 * 26.0 + 1.0;
        let y = r.y as f32 / 800.0 * 18.0 + 1.0;
        icon = icon.child(el().absolute(x, y).size(w, h).radius(1.5).fill(if i == 0 {
            ui.p.accent_bright
        } else {
            ui.p.muted
        }));
    }
    icon
}

fn layout_tile(
    s: &State,
    choice: LayoutChoice,
    label: &str,
    key: &str,
    slots: usize,
    ui: &Ui,
) -> El {
    let selected = s.lobby.layout == choice;
    let supported = choice.support(slots.max(1)).is_ok();
    let fill = if selected {
        ui.p.success_bg
    } else {
        ui.p.elevated
    };
    let border = if selected { ui.p.accent } else { ui.p.border };
    let label_color = if !supported {
        ui.p.faint
    } else if selected {
        ui.p.text
    } else {
        ui.p.muted
    };

    let body = col()
        .center()
        .gap(4.0)
        .child(mini_layout_icon(choice, slots, ui))
        .child(text(label).font(LABEL).color(label_color));

    if supported {
        focusable(key, label, ui)
            .grow(1.0)
            .h(if ui.compact { 60.0 } else { 58.0 })
            .center()
            .radius(10.0)
            .fill(fill)
            .border(if selected { 1.5 } else { 1.0 }, border)
            .hover_fill(if selected {
                ui.p.success_bg
            } else {
                ui.p.hover
            })
            .press_fill(ui.p.press)
            .on_press(move |s: &mut State| s.select_layout(choice))
            .child(body)
    } else {
        el().key(key)
            .role("button")
            .label(format!(
                "{label} — unavailable: {reason}",
                reason = choice.support(slots.max(1)).err().unwrap_or("")
            ))
            .disabled(true)
            .aria_disabled(true)
            .focusable(false)
            .grow(1.0)
            .h(if ui.compact { 60.0 } else { 58.0 })
            .center()
            .radius(10.0)
            .fill(fill)
            .border(1.0, border)
            .opacity(0.55)
            .child(body)
    }
}

fn layout_preview(slots: usize, layout: LayoutChoice, ui: &Ui) -> El {
    let w = if ui.compact { 144.0 } else { 126.0 };
    let h = w * 800.0 / 1280.0;
    let rects: Vec<SlotRect> = compute_layout(1280, 800, slots, layout);
    let mut preview = el()
        .key("layout-preview")
        .size(w, h)
        .radius(8.0)
        .fill(ui.p.bg)
        .border(1.0, ui.p.border);
    if slots == 0 {
        return preview.child(
            text("No active slots")
                .font(TINY)
                .color(ui.p.faint)
                .absolute(10.0, h / 2.0 - 7.0),
        );
    }
    for (i, r) in rects.iter().enumerate() {
        let x = r.x as f32 / 1280.0 * w;
        let y = r.y as f32 / 800.0 * h;
        let rw = r.w as f32 / 1280.0 * w;
        let rh = r.h as f32 / 800.0 * h;
        preview = preview.child(
            el().absolute(x + 2.0, y + 2.0)
                .size(rw - 4.0, rh - 4.0)
                .center()
                .radius(4.0)
                .fill(if i == 0 {
                    ui.p.success_bg
                } else {
                    ui.p.elevated
                })
                .border(1.0, ui.p.accent.alpha(0.7))
                .child(
                    text(format!("{}", i + 1))
                        .font(TINY)
                        .color(ui.p.accent_bright),
                ),
        );
    }
    preview
}

pub(super) fn layout_card(s: &State, ui: &Ui) -> El {
    let slots = s.lobby.active_slot_count();
    let effective = slots.max(1);
    let choice = s.lobby.layout;
    let resolved = choice.resolve(effective);
    let rects = if slots == 0 {
        Vec::new()
    } else {
        compute_layout(1280, 800, effective, resolved)
    };
    let first = rects.first().copied();
    let resolution = first
        .map(|r| format!("{}×{} each on 1280×800", r.w, r.h))
        .unwrap_or_default();
    let resolved_label = if slots == 0 {
        "assign a controller to choose layout".to_string()
    } else if choice == LayoutChoice::Automatic && resolved != LayoutChoice::Automatic {
        format!("Automatic → {}", resolved.label())
    } else if resolved == LayoutChoice::Automatic && effective == 4 {
        "Automatic → 2×2 grid".into()
    } else if resolved == LayoutChoice::Automatic && effective == 3 {
        "Automatic → large left, two right".into()
    } else {
        resolved.label().to_string()
    };

    let tiles = row()
        .w_full()
        .gap(8.0)
        .child(layout_tile(
            s,
            LayoutChoice::TopBottom,
            "Top / bottom",
            "layout-top-bottom",
            slots,
            ui,
        ))
        .child(layout_tile(
            s,
            LayoutChoice::LeftRight,
            "Left / right",
            "layout-left-right",
            slots,
            ui,
        ))
        .child(layout_tile(
            s,
            LayoutChoice::Automatic,
            "Automatic",
            "layout-automatic",
            slots,
            ui,
        ));

    let mut info = col()
        .gap(4.0)
        .child(
            text(format!("{slots} active slot(s) · {resolved_label}"))
                .font(SMALL)
                .color(ui.p.text),
        )
        .child(text(resolution).font(SMALL).color(ui.p.muted));
    if slots >= 3 {
        let reason = if slots >= 4 {
            "Explicit 3/4-player layouts are disabled until verified on hardware."
        } else {
            "Specific 3-player layouts are disabled until verified on hardware."
        };
        info = info.child(text(reason).font(TINY).color(ui.p.warn).wrap());
    }
    if let Some(error) = &s.layout_error {
        info = info.child(text(error.clone()).font(TINY).color(ui.p.danger).wrap());
    }

    card("layout-card", ui)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(section_title("Layout", ui))
                .child(badge(
                    if slots >= 3 {
                        "Automatic verified only"
                    } else {
                        "2-player choices"
                    },
                    ui.p.muted,
                    ui.p.elevated,
                )),
        )
        .child(
            row()
                .w_full()
                .gap(12.0)
                .items_center()
                .child(
                    col()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .gap(8.0)
                        .child(tiles)
                        .child(info),
                )
                .child(layout_preview(slots, resolved, ui)),
        )
}
