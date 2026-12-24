//! Searchable model picker and AI/OCR model selection menu.

use super::*;
use crate::catalog;
use crate::config::{Model, ModelRef, Server};

/// The listed models with each of the searched `words` in their id or in
/// the server's name for them.
pub(super) fn models_matching<'a>(
    listed: &'a [String],
    names: &'a HashMap<String, String>,
    words: &'a [String],
) -> impl Iterator<Item = &'a String> + 'a {
    listed.iter().filter(move |id| {
        let name = names.get(*id).map_or("", String::as_str);
        matches(words, &[id, name])
    })
}

/// How tall a list of models gets before it scrolls: less in a short
/// window, so its menu fits in it.
pub(super) fn model_list_height(ctx: &egui::Context) -> f32 {
    (ctx.content_rect().height() * 0.45).clamp(160.0, 320.0)
}

/// How wide a list of models is at least, for a model's name and its id
/// under it.
pub(super) const MODEL_LIST_WIDTH: f32 = 380.0;

/// How tall a model's row is with its id under its name, and with one line.
pub(super) const MODEL_ROW_TWO_LINES: f32 = 46.0;
pub(super) const MODEL_ROW_ONE_LINE: f32 = 32.0;

/// Where a model's name and id start from the row's edge, as a search
/// mode's do in the window's menu.
pub(super) const MODEL_TEXT_START: f32 = 14.0;

/// The room a chosen model's name leaves at the row's end for the tick.
pub(super) const MODEL_TICK_ROOM: f32 = 34.0;

/// One line of `text` in `font`, cut with "…" to fit `width`, the searched
/// `words` marked as in the history's list; and whether it was cut.
pub(super) fn model_line(
    ui: &Ui,
    text: &str,
    words: &[String],
    font: FontId,
    color: Color32,
    width: f32,
) -> (Arc<egui::Galley>, bool) {
    let whole = ui.fonts_mut(|f| f.layout_no_wrap(text.to_string(), font.clone(), color));
    let cut = whole.size().x > width;
    let hit = search_hit(ui.visuals().dark_mode);
    let lines = super::bidi::lines(ui, text, words, font, color, hit, width, 1, None);
    match lines.into_iter().next() {
        Some((galley, _)) => (galley, cut),
        None => (whole, false),
    }
}

/// One model in a list of models, `width` wide: its `name`, and under it in
/// gray its `id` when that is another text; a `note` at the end of the
/// name's line. The chosen one is tinted, edged and ticked as the search
/// modes are in the window's menu, and the searched `words` are marked.
pub(super) fn model_option(
    ui: &mut Ui,
    width: f32,
    name: &str,
    id: Option<&str>,
    note: Option<&str>,
    chosen: bool,
    words: &[String],
) -> egui::Response {
    let height = match id {
        Some(_) => MODEL_ROW_TWO_LINES,
        None => MODEL_ROW_ONE_LINE,
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let spoken: Vec<&str> = [Some(name), id, note].into_iter().flatten().collect();
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::RadioButton, true, chosen, spoken.join(", "))
    });
    if resp.gained_focus() {
        // The arrow keys move through the list; the row they reach shows,
        // at once: a key held down must not wait for a scroll.
        resp.scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
    }
    let is_lit = resp.hovered() || resp.has_focus();
    let is_pressed = resp.is_pointer_button_down_on();
    paint_option_back(ui, rect, chosen, is_lit, is_pressed);
    let v = ui.visuals();
    let p = ui.painter();
    let title = if chosen {
        text_shade(accent(), v.dark_mode)
    } else {
        v.strong_text_color()
    };
    let weak = v.weak_text_color();
    // The name's line: its middle, level with the tick.
    let name_middle = match id {
        Some(_) => rect.top() + 16.0,
        None => rect.center().y,
    };
    // From the row's end: the tick, then the note.
    let mut end = rect.right()
        - if chosen {
            MODEL_TICK_ROOM
        } else {
            MODEL_TEXT_START
        };
    if chosen {
        let tick = Rect::from_center_size(
            Pos2::new(rect.right() - 18.0, name_middle),
            Vec2::splat(14.0),
        );
        icons::paint(p, flip(rect, tick), Icon::Check, title);
    }
    if let Some(note) = note {
        let galley = ui.fonts_mut(|f| {
            f.layout_no_wrap(note.to_string(), FontId::proportional(size::SMALL), weak)
        });
        let place = Rect::from_min_size(
            Pos2::new(end - galley.size().x, name_middle - galley.size().y / 2.0),
            galley.size(),
        );
        end = place.left() - space::SMALL;
        p.galley(flip(rect, place).min, galley, weak);
    }
    let start = rect.left() + MODEL_TEXT_START;
    let font = FontId::proportional(size::BODY);
    let (name_line, name_cut) = model_line(ui, name, words, font, title, end - start);
    let place = Rect::from_min_size(
        Pos2::new(start, name_middle - name_line.size().y / 2.0),
        name_line.size(),
    );
    p.galley(flip(rect, place).min, name_line, title);
    let mut cut = name_cut;
    if let Some(id) = id {
        let font = FontId::proportional(size::SMALL);
        let width = rect.right() - MODEL_TEXT_START - start;
        let (id_line, id_cut) = model_line(ui, id, words, font, weak, width);
        let place = Rect::from_min_size(Pos2::new(start, rect.top() + 27.0), id_line.size());
        p.galley(flip(rect, place).min, id_line, weak);
        cut |= id_cut;
    }
    if let Some(cursor) = v.interact_cursor.filter(|_| resp.hovered()) {
        ui.ctx().set_cursor_icon(cursor);
    }
    // A cut name or id shows whole under the pointer.
    match (cut, id) {
        (true, Some(id)) => tip(resp, &format!("{name}\n{id}")),
        (true, None) => tip(resp, name),
        (false, _) => resp,
    }
}

/// One server's models that a search of the model menu finds: the server,
/// its models for the job, the ones it lists that aren't added yet, and its
/// names for the models it lists.
type FoundModels<'a> = (
    &'a Server,
    Vec<&'a Model>,
    Vec<&'a String>,
    &'a HashMap<String, String>,
);

/// Each server's models for the job with each of the searched `words` in
/// their name, their id, the server's name for them or the server's own
/// name; `others` has, by server, the ones it lists that aren't added yet
/// and its names for the models it lists. Servers with none are left out.
pub(super) fn models_found<'a>(
    servers: &'a [Server],
    others: &'a [(u32, Vec<String>, &'a HashMap<String, String>)],
    search: bool,
    words: &[String],
) -> Vec<FoundModels<'a>> {
    servers
        .iter()
        .filter_map(|server| {
            let (_, more, names) = others.iter().find(|(id, ..)| *id == server.id)?;
            let listed_name = |id: &str| names.get(id).map_or("", String::as_str);
            let models: Vec<&Model> = server
                .models
                .iter()
                .filter(|m| m.is_search() == search)
                .filter(|m| {
                    let label = model_label(m);
                    let texts = [&label, &m.model, listed_name(&m.model), server.label()];
                    matches(words, &texts)
                })
                .collect();
            let more: Vec<&String> = more
                .iter()
                .filter(|id| matches(words, &[id, listed_name(id), server.label()]))
                .collect();
            (!models.is_empty() || !more.is_empty()).then_some((server, models, more, *names))
        })
        .collect()
}

/// A server's name above its models in the model menu, its logo first, the
/// two lined up with the models' names.
pub(super) fn server_heading(ui: &mut Ui, width: f32, server: &Server) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, server.label()));
    let weak = ui.visuals().weak_text_color();
    let p = ui.painter();
    let logo = Rect::from_min_size(
        Pos2::new(rect.left() + MODEL_TEXT_START, rect.center().y - 7.0),
        Vec2::splat(14.0),
    );
    icons::paint_logo(p, flip(rect, logo), server.kind, weak);
    let at = Rect::from_min_size(
        Pos2::new(logo.right() + space::SMALL, rect.center().y),
        Vec2::ZERO,
    );
    paint_text(
        ui,
        p,
        flip(rect, at).min,
        start_anchor(egui::Align::Center),
        server.label(),
        FontId::proportional(size::SMALL),
        weak,
    );
}

/// Puts the model picked from the server's list in `model`, and the
/// server's name for it in `menu_name`, unless that holds a name of the
/// user's own: one other than the old model's id or the server's name for
/// it.
pub(super) fn pick_model(
    model: &mut String,
    menu_name: Option<&mut String>,
    names: &HashMap<String, String>,
    picked: &str,
) {
    if let Some(menu_name) = menu_name {
        let given = menu_name.trim();
        let own = !given.is_empty()
            && given != model.trim()
            && names.get(model.as_str()).is_none_or(|name| name != given);
        if !own {
            *menu_name = names.get(picked).cloned().unwrap_or_default();
        }
    }
    *model = picked.to_string();
}

/// A model the server lists as a row of a list of models: the server's name
/// for it with its id under it, or its id alone when the server gives no
/// name.
pub(super) fn listed_option(
    ui: &mut Ui,
    width: f32,
    id: &str,
    names: &HashMap<String, String>,
    note: Option<&str>,
    chosen: bool,
    words: &[String],
) -> egui::Response {
    match names.get(id) {
        Some(name) => model_option(ui, width, name, Some(id), note, chosen, words),
        None => model_option(ui, width, id, None, note, chosen, words),
    }
}

/// The model's name on the server: typed, or picked from what it lists,
/// found with a search of the list's ids and names. A model picked from
/// the list gives `menu_name` the server's name for it (see `pick_model`).
/// The list's button takes its room from the field, so the two are as wide
/// as the field alone and the control stays where it was when the list
/// comes.
pub(super) fn model_field(
    ui: &mut Ui,
    model: &mut String,
    menu_name: Option<&mut String>,
    listed: &[String],
    names: &HashMap<String, String>,
    default: Option<&str>,
) {
    let mut width = 280.0;
    let mut picked = None;
    if !listed.is_empty() {
        let b = icons::icon_button_ex(
            ui,
            Icon::Dropdown,
            &t!("settings-server-models"),
            Vec2::splat(28.0),
            11.0,
            None,
            None,
        );
        width -= b.rect.width() + ui.spacing().item_spacing.x;
        let opened = b.clicked();
        egui::Popup::menu(&b)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(MODEL_LIST_WIDTH);
                ui.spacing_mut().item_spacing.y = menus::ROW_GAP;
                let (field, words) = menu_search_words(
                    ui,
                    b.id.with("search"),
                    opened,
                    &t!("settings-model-search"),
                    MODEL_LIST_WIDTH,
                );
                ui.add_space(space::TINY);
                let shown: Vec<&String> =
                    models_matching(listed, names, &words).take(300).collect();
                if enter_in(ui, &field) {
                    picked = shown.first().map(|id| (*id).clone());
                }
                let most = model_list_height(ui.ctx());
                steady_list(ui, b.id.with("list"), opened, most, |ui| {
                    if shown.is_empty() {
                        nothing_matches(ui, MODEL_LIST_WIDTH, &t!("settings-model-none-match"));
                    }
                    let width = ui.available_width();
                    for id in shown {
                        let chosen = *id == *model;
                        let row = listed_option(ui, width, id, names, None, chosen, &words);
                        if opened && chosen {
                            // The menu opens at the chosen row, not on its
                            // way to it.
                            let at_once = egui::style::ScrollAnimation::none();
                            row.scroll_to_me_animation(Some(egui::Align::Center), at_once);
                        }
                        if row.clicked() {
                            picked = Some(id.clone());
                        }
                    }
                });
                if picked.is_some() {
                    ui.close();
                }
            });
    }
    if let Some(id) = picked {
        pick_model(model, menu_name, names, &id);
    }
    let hint = match default {
        Some(name) if !name.is_empty() => t!(
            "settings-server-default-hint",
            model = super::bidi::isolate(name)
        ),
        _ => t!("settings-server-default"),
    };
    let field = ui.add(
        Field::singleline(model)
            .hint_text(txt(&hint, size::BODY, None))
            .desired_width(width),
    );
    set_name(&field, &row_title(ui));
}

impl App {
    /// The menu that picks the model in use for searching or for reading,
    /// grouped by server; picking one applies it.
    pub(in crate::app::settings) fn model_menu(
        &mut self,
        ui: &mut Ui,
        d: &mut Config,
        search: bool,
    ) {
        let chosen = if search { d.search_model } else { d.read_model };
        let current = chosen
            .and_then(|at| d.model(at))
            .filter(|(_, m)| m.is_search() == search)
            .map(|(server, m)| {
                t!(
                    "settings-model-on-server",
                    model = super::bidi::isolate(&model_label(m)),
                    server = server_in_sentence(server)
                )
            })
            .unwrap_or_else(|| t!("settings-model-choose"));
        let mut picked = None;
        let mut add = false;
        let line = if search {
            t!("settings-search-model-hint")
        } else {
            t!("settings-read-model-hint")
        };
        let in_use = chosen
            .and_then(|at| d.server(at.server))
            .map(|server| server.kind);
        // Models a saved server has that aren't added to it yet (D67): the
        // ones whose names say they do the job, or all of them.
        let mut added: Option<(u32, String)> = None;
        let show_all_id = egui::Id::unique(("model-menu-show-all", search));
        let show_all = ui
            .ctx()
            .data(|data| data.get_temp::<bool>(show_all_id))
            .unwrap_or(false);
        let fits = |id: &str| {
            if show_all {
                true
            } else if search {
                catalog::is_search_model(id)
            } else {
                catalog::is_reading_model(id)
            }
        };
        // The servers' names for the models they list.
        let no_names = HashMap::new();
        let others: Vec<(u32, Vec<String>, &HashMap<String, String>)> = d
            .servers
            .iter()
            .map(|server| {
                let more = self
                    .settings
                    .server_lists
                    .models(server)
                    .iter()
                    .filter(|id| fits(id))
                    .filter(|id| {
                        !server
                            .models
                            .iter()
                            .any(|m| m.model.eq_ignore_ascii_case(id))
                    })
                    .cloned()
                    .collect();
                let names = self
                    .settings
                    .server_lists
                    .names(server)
                    .unwrap_or(&no_names);
                (server.id, more, names)
            })
            .collect();
        plain_setting(ui, &t!("settings-model"), &line, "", |ui| {
            let strong = ui.visuals().strong_text_color();
            // The server's logo inside the menu, before the model's name.
            let shown = txt(&current, size::BODY, None);
            field_look(ui);
            let salt = if search { "search-model" } else { "read-model" };
            // The menu's own id, as the menu makes it from `salt`.
            let menu_id = ui.make_persistent_id(egui::IdSalt::new(salt));
            let opened = !egui::ComboBox::is_open(ui.ctx(), menu_id);
            let menu = egui::ComboBox::from_id_salt(salt).icon(menu_arrow);
            let menu = match in_use {
                Some(kind) => {
                    let logo = egui::Atom::paint(Vec2::splat(18.0), move |ui, args| {
                        icons::paint_logo(ui.painter(), args.rect, kind, strong)
                    });
                    menu.selected_text((logo, shown))
                }
                None => menu.selected_text(shown),
            };
            let menu = menu
                .width(MENU_WIDTH)
                // The list scrolls under the search field, not the whole menu.
                .height(f32::INFINITY)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show_ui(ui, |ui| {
                    let width = ui.available_width().max(MODEL_LIST_WIDTH);
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = menus::ROW_GAP;
                    let (field, words) = menu_search_words(
                        ui,
                        menu_id.with("search"),
                        opened,
                        &t!("settings-model-search"),
                        width,
                    );
                    ui.add_space(space::TINY);
                    let found = models_found(&d.servers, &others, search, &words);
                    // Enter takes the first model found.
                    if enter_in(ui, &field) {
                        if let Some((server, models, more, _)) = found.first() {
                            match models.first() {
                                Some(m) => {
                                    picked = Some(ModelRef {
                                        server: server.id,
                                        model: m.id,
                                    })
                                }
                                None => added = more.first().map(|id| (server.id, id.to_string())),
                            }
                        }
                    }
                    let most = model_list_height(ui.ctx());
                    steady_list(ui, menu_id.with("list"), opened, most, |ui| {
                        if found.is_empty() {
                            nothing_matches(ui, width, &t!("settings-model-none-match"));
                        }
                        let width = ui.available_width();
                        for (index, (server, models, more, names)) in found.iter().enumerate() {
                            if index > 0 {
                                ui.add_space(space::SMALL);
                            }
                            server_heading(ui, width, server);
                            for m in models {
                                let at = ModelRef {
                                    server: server.id,
                                    model: m.id,
                                };
                                let label = model_label(m);
                                let id = Some(m.model.trim())
                                    .filter(|id| !id.is_empty() && *id != label);
                                let is_chosen = chosen == Some(at);
                                let row =
                                    model_option(ui, width, &label, id, None, is_chosen, &words);
                                if opened && is_chosen {
                                    let at_once = egui::style::ScrollAnimation::none();
                                    row.scroll_to_me_animation(Some(egui::Align::Center), at_once);
                                }
                                if row.clicked() {
                                    picked = Some(at);
                                }
                            }
                            // The ones it lists that aren't added yet, marked so.
                            let note = t!("settings-model-on-server-only");
                            for id in more {
                                let row =
                                    listed_option(ui, width, id, names, Some(&note), false, &words);
                                if row.clicked() {
                                    added = Some((server.id, id.to_string()));
                                }
                            }
                        }
                    });
                    divider(ui);
                    // Names don't always tell: every model the servers list.
                    let text = if show_all {
                        t!("settings-model-show-fitting")
                    } else {
                        t!("settings-model-show-all")
                    };
                    let row = icons::menu_item(ui, Icon::List, &text);
                    row.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::CheckBox, true, show_all, &text)
                    });
                    if row.clicked() {
                        ui.ctx()
                            .data_mut(|data| data.insert_temp(show_all_id, !show_all));
                    }
                    let text = t!("settings-model-add-server");
                    let row = icons::menu_item(ui, Icon::Add, &text);
                    row.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &text));
                    add = row.clicked();
                    if picked.is_some() || added.is_some() || add {
                        ui.close();
                    }
                });
            set_choice_name(&menu.response, &row_title(ui), &current);
        });
        if let Some((server, id)) = added {
            let name = others
                .iter()
                .find(|(listed_by, ..)| *listed_by == server)
                .and_then(|(.., names)| names.get(&id))
                .cloned()
                .unwrap_or_default();
            picked = add_model(d, server, &id, &name, search);
        }
        match picked {
            Some(at) if search => d.search_model = Some(at),
            Some(at) => d.read_model = Some(at),
            None => {}
        }
        if add {
            self.add_server(d);
        }
    }

    /// Whether a saved server lists any model, which its model menu offers
    /// (D67).
    pub(in crate::app::settings) fn servers_list_models(&self, d: &Config) -> bool {
        d.servers
            .iter()
            .any(|server| !self.settings.server_lists.models(server).is_empty())
    }
}
