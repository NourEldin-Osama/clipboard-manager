//! Settings, Appearance: theme, accent, layout and density.

use super::*;

/// How big an accent colour's swatch is.
const SWATCH: f32 = 24.0;

pub(super) fn appearance_page(ui: &mut Ui, d: &mut Config) {
    let def = Config::default();
    section(ui, &t!("settings-look"), |ui| {
        setting_for(
            ui,
            &t!("settings-theme"),
            &t!("settings-theme-hint"),
            "",
            &mut d.theme,
            def.theme,
            |ui, theme| {
                segmented(
                    ui,
                    theme,
                    &[
                        (Theme::System, t!("settings-theme-system")),
                        (Theme::Light, t!("settings-theme-light")),
                        (Theme::Dark, t!("settings-theme-dark")),
                    ],
                )
            },
        );
        // Only the dark theme has panels to choose: the row shows while the
        // theme in effect is dark, chosen or the system's.
        if ui.visuals().dark_mode {
            setting_for(
                ui,
                &t!("settings-dark-panels"),
                &t!("settings-dark-panels-hint"),
                "",
                &mut d.dark_panels,
                def.dark_panels,
                |ui, panels| {
                    segmented(
                        ui,
                        panels,
                        &[
                            (DarkPanels::Darker, t!("settings-dark-panels-darker")),
                            (DarkPanels::Lighter, t!("settings-dark-panels-lighter")),
                        ],
                    )
                },
            );
        }
        setting_for(
            ui,
            &t!("settings-accent"),
            &t!("settings-accent-hint"),
            "",
            &mut d.accent,
            def.accent,
            |ui, chosen| {
                // One strip, the colours from its reading start, so the
                // keyboard reaches them in reading order too.
                let gap = ui.spacing().item_spacing.x;
                let count = ACCENTS.len() as f32;
                let strip_size = Vec2::new(count * SWATCH + (count - 1.0) * gap, SWATCH);
                let (strip, _) = ui.allocate_exact_size(strip_size, Sense::hover());
                for (i, c) in ACCENTS.iter().enumerate() {
                    let at = strip.min + Vec2::new(i as f32 * (SWATCH + gap), 0.0);
                    let rect = flip(strip, Rect::from_min_size(at, Vec2::splat(SWATCH)));
                    let r = ui.interact(rect, egui::Id::unique(("accent", i)), Sense::click());
                    let name = accent_name(i);
                    let selected = *chosen == i;
                    r.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, &name)
                    });
                    ui.painter().circle_filled(rect.center(), 10.0, *c);
                    if selected {
                        ui.painter()
                            .circle_stroke(rect.center(), 12.0, Stroke::new(2.0, *c));
                    }
                    if tip(r, &name).clicked() {
                        *chosen = i;
                    }
                }
            },
        );
        setting_for(
            ui,
            &t!("settings-code-colors"),
            &t!("settings-code-colors-hint"),
            "",
            &mut d.code_colors,
            def.code_colors,
            toggle,
        );
    });
    section(ui, &t!("settings-list"), |ui| {
        setting_for(
            ui,
            &t!("settings-layout"),
            &t!("settings-layout-hint"),
            "",
            &mut d.view,
            def.view,
            |ui, view| {
                let options: Vec<(ViewMode, String)> =
                    ViewMode::ALL.iter().map(|v| (*v, v.label())).collect();
                segmented(ui, view, &options)
            },
        );
        setting_for(
            ui,
            &t!("settings-density"),
            &t!("settings-density-hint"),
            "",
            &mut d.density,
            def.density,
            |ui, density| {
                segmented(
                    ui,
                    density,
                    &[
                        (Density::Comfortable, t!("settings-density-comfortable")),
                        (Density::Compact, t!("settings-density-compact")),
                    ],
                )
            },
        );
        setting_for(
            ui,
            &t!("settings-card-height"),
            &t!("settings-card-height-hint"),
            "",
            &mut d.card_height,
            def.card_height,
            |ui, height| {
                segmented(
                    ui,
                    height,
                    &[
                        (CardHeight::Same, t!("settings-card-height-same")),
                        (CardHeight::Fit, t!("settings-card-height-fit")),
                    ],
                )
            },
        );
        setting_for(
            ui,
            &t!("settings-pinned-on-top"),
            &t!("settings-pinned-on-top-hint"),
            "",
            &mut d.pinned_first,
            def.pinned_first,
            toggle,
        );
        setting_for(
            ui,
            &t!("settings-group-by-day"),
            &t!("settings-group-by-day-hint"),
            "",
            &mut d.group_by_date,
            def.group_by_date,
            toggle,
        );
    });
}
