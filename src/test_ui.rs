//! Shared UI test helpers kept outside `src/app/` so the theme guard
//! (`app::view::theme::tests::screen_code_uses_named_sizes_and_colors`) does not
//! scan test layout constants.

use eframe::egui::{self, Pos2, Rect, Ui};

/// A light-theme window with the app's fonts, style, and AccessKit enabled.
/// Runs one warm-up frame so fonts take effect immediately.
pub(crate) fn window() -> egui::Context {
    let ctx = egui::Context::default();
    crate::app::test_add_fonts(&ctx);
    crate::app::test_style(&ctx, crate::config::DarkPanels::Lighter);
    ctx.set_theme(egui::Theme::Light);
    ctx.enable_accesskit();
    frame(&ctx, egui::RawInput::default(), |_| {});
    ctx
}

/// Like [`window`], with app SVG icons registered.
pub(crate) fn window_with_icons() -> egui::Context {
    let ctx = window();
    crate::app::test_register_icons(&ctx);
    ctx
}

/// Runs one frame of `draw` with `input`, dropping textures no renderer reads.
pub(crate) fn frame(
    ctx: &egui::Context,
    input: egui::RawInput,
    draw: impl FnMut(&mut Ui),
) -> egui::FullOutput {
    let mut output = ctx.run_ui(input, draw);
    output.textures_delta.clear();
    output
}

/// Like [`frame`], with vertical item spacing zeroed like the settings column.
pub(crate) fn settings_frame(
    ctx: &egui::Context,
    input: egui::RawInput,
    mut draw: impl FnMut(&mut Ui),
) -> egui::FullOutput {
    frame(ctx, input, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        draw(ui);
    })
}

/// The screen reader's view of a frame: what has focus, and each labeled
/// node's name and bounds.
pub(crate) fn spoken(output: egui::FullOutput) -> (Option<String>, Vec<(String, Rect)>) {
    let update = output.platform_output.accesskit_update.expect("a tree");
    let named: Vec<(egui::accesskit::NodeId, String, Rect)> = update
        .nodes
        .iter()
        .filter_map(|(id, node)| {
            let bounds = node.bounds()?;
            let rect = Rect::from_min_max(
                Pos2::new(bounds.x0 as f32, bounds.y0 as f32),
                Pos2::new(bounds.x1 as f32, bounds.y1 as f32),
            );
            Some((*id, node.label()?.to_string(), rect))
        })
        .collect();
    let focused = named
        .iter()
        .find(|(id, _, _)| *id == update.focus)
        .map(|(_, name, _)| name.clone());
    let places = named.into_iter().map(|(_, name, rect)| (name, rect));
    (focused, places.collect())
}

/// Where painted text matching a substring of `words` was placed, top-to-bottom.
pub(crate) fn text_rects(output: &egui::FullOutput, words: &str) -> Vec<Rect> {
    let mut found: Vec<Rect> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text)
                if !text.galley.text().is_empty() && words.contains(text.galley.text()) =>
            {
                Some(text.galley.rect.translate(text.pos.to_vec2()))
            }
            _ => None,
        })
        .collect();
    found.sort_by(|a, b| a.top().total_cmp(&b.top()));
    found
}

/// The reading-start edge of `rect` (right in Arabic, left otherwise).
pub(crate) fn start_edge(rect: Rect) -> f32 {
    if crate::i18n::rtl() {
        rect.right()
    } else {
        rect.left()
    }
}

/// The far edge of `rect` (left in Arabic, right otherwise).
pub(crate) fn far_edge(rect: Rect) -> f32 {
    if crate::i18n::rtl() {
        rect.left()
    } else {
        rect.right()
    }
}

/// Whether two coordinates match within 0.01 points.
pub(crate) fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

/// Generates a test in English plus its isolated Arabic subprocess pair.
macro_rules! arabic_test_pair {
    ($en:ident, $rtl:ident, $ar:ident, $check:expr) => {
        #[test]
        fn $en() {
            $check();
        }

        #[test]
        fn $rtl() {
            crate::i18n::passes_in_arabic(module_path!(), stringify!($ar));
        }

        #[test]
        #[ignore = "run in a process of its own by the _right_to_left test"]
        fn $ar() {
            if crate::i18n::arabic_run() {
                $check();
            }
        }
    };
    (only_arabic: $rtl:ident, $ar:ident, $check:expr) => {
        #[test]
        fn $rtl() {
            crate::i18n::passes_in_arabic(module_path!(), stringify!($ar));
        }

        #[test]
        #[ignore = "run in a process of its own by the _right_to_left test"]
        fn $ar() {
            if crate::i18n::arabic_run() {
                $check();
            }
        }
    };
}
pub(crate) use arabic_test_pair;
