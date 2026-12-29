//! The top bar: search field, search mode, filters, programs, sort and tags.

use super::*;

impl App {
    pub(super) fn top_bar(&mut self, ui: &mut Ui) {
        let fill = ui.visuals().panel_fill;
        egui::Panel::top("top")
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .inner_margin(Margin {
                        left: space::LARGE as i8,
                        right: space::LARGE as i8,
                        top: space::MEDIUM as i8,
                        bottom: space::TINY as i8,
                    })
                    .fill(fill),
            )
            .show(ui, |ui| {
                // The search field takes the room the buttons at the far end
                // used last time, less its outline (up to 1.5 px on each
                // side). When their width changes, a second pass of the same
                // frame lays the bar out again. Where that room is too small
                // for the field (a window narrowed below its least width or
                // zoomed in), the buttons keep their row and the field takes
                // the whole row under them.
                let gap = ui.spacing().item_spacing.x;
                let outline = 2.0 * SEARCH_FOCUS_EDGE;
                let room = ui.available_width() - outline;
                let beside = room - self.top_actions_w - gap;
                let meaning_off = matches!(self.backend, BackendState::Off);
                let label = effective_mode_label(self.cfg.search_mode, meaning_off);
                let stacked = beside < search_field_least(ui, &label);
                let searching = !self.list.query.trim().is_empty();
                let found = searching.then_some(self.results.len());
                row(ui, |ui| {
                    if !stacked {
                        self.search_field(ui, beside, found);
                    }
                    let used = far(ui, |ui| {
                        // On the button background of the controls beside it.
                        let fill = Some(ui.visuals().widgets.inactive.weak_bg_fill);
                        let size = Vec2::splat(34.0);
                        let name = t!("top-settings");
                        if icons::icon_button_ex(ui, Icon::Settings, &name, size, 16.0, fill, None)
                            .clicked()
                        {
                            self.open_settings(SettingsPage::General);
                        }
                        // Add with its word, so it is not a bare icon.
                        let import = word_button(ui, Icon::Add, &t!("top-add"));
                        let import = tip(import, &t!("top-add-files-tip"));
                        egui::Popup::menu(&import).show(|ui| {
                            ui.set_width(MENU_W);
                            let icon = Some(MenuIcon::Glyph(Icon::Edit));
                            let new_text = t!("top-new-text");
                            if menu_entry(ui, &new_text, "Ctrl+N", None, icon).clicked() {
                                self.open_new_text(false);
                            }
                            divider(ui);
                            if icons::menu_item(ui, Icon::File, &t!("top-add-files")).clicked() {
                                if let Some(f) = rfd::FileDialog::new().pick_files() {
                                    self.run(Command::Import(f));
                                }
                                self.after_dialog();
                            }
                            if icons::menu_item(ui, Icon::Folder, &t!("top-add-folder")).clicked() {
                                if let Some(f) = rfd::FileDialog::new().pick_folder() {
                                    self.run(Command::Import(vec![f]));
                                }
                                self.after_dialog();
                            }
                        });
                        self.view_switch(ui);
                        ui.min_rect().width()
                    });
                    if (used - self.top_actions_w).abs() > 0.5 {
                        self.top_actions_w = used;
                        ui.ctx()
                            .request_discard("the top bar's buttons changed width");
                    }
                });
                if stacked {
                    ui.add_space(space::SMALL);
                    row(ui, |ui| self.search_field(ui, room, found));
                }
                self.active_inline_filter_pills(ui);
                ui.add_space(space::TINY);
                self.filter_chips(ui);
            });
    }

    /// The layout controls: Grid or List, and the details pane's button.
    /// The view key still steps through Grid, List and Detail.
    fn view_switch(&mut self, ui: &mut Ui) {
        let open = self.pane_shown();
        let shown = match layout_controls(ui, self.cfg.view, open, &self.cfg.keys) {
            Some(LayoutClick::Grid) => layout_chosen(true, open),
            Some(LayoutClick::List) => layout_chosen(false, open),
            Some(LayoutClick::Pane) => pane_clicked(self.cfg.view, open),
            None => return,
        };
        self.show_layout(shown);
    }

    /// `found`: how many results the search has, shown quietly in the
    /// field's end, so nothing under it moves while typing. A field too
    /// narrow for it and the typed words leaves it out.
    pub(super) fn search_field(&mut self, ui: &mut Ui, width: f32, found: Option<usize>) {
        let found = found.map(|count| t!("top-results", count = count));
        let found_width = found.as_ref().map_or(0.0, |found| {
            let font = FontId::proportional(size::SMALL);
            let line = line_galley(ui, found, font, Color32::PLACEHOLDER);
            line.size().x + ui.spacing().item_spacing.x
        });
        let mode = effective_mode_label(
            self.cfg.search_mode,
            matches!(self.backend, BackendState::Off),
        );
        let count_fits = search_field_least(ui, &mode) + found_width <= width;
        let found = found.filter(|_| count_fits);
        let found_width = if count_fits { found_width } else { 0.0 };
        let focused_before = ui
            .memory(|m| m.focused())
            .is_some_and(|id| id == search_id());
        let bg = theme::search_fill(ui.visuals().dark_mode);
        let out = Frame::new()
            .fill(bg)
            .corner_radius(CornerRadius::same(radius::MEDIUM))
            // Room for the edge painted below: the same with the keyboard and
            // without, so nothing under the field moves.
            .stroke(Stroke::new(SEARCH_FOCUS_EDGE, Color32::TRANSPARENT))
            .inner_margin(if i18n::rtl() {
                Margin {
                    left: SEARCH_END_ROOM as i8,
                    right: space::MEDIUM as i8,
                    top: 0,
                    bottom: 0,
                }
            } else {
                Margin {
                    left: space::MEDIUM as i8,
                    right: SEARCH_END_ROOM as i8,
                    top: 0,
                    bottom: 0,
                }
            })
            .show(ui, |ui| {
                ui.set_width(width - space::MEDIUM - SEARCH_END_ROOM);
                ui.set_height(SEARCH_HEIGHT);
                ui.with_layout(row_layout(), |ui| {
                    icons::glyph(
                        ui,
                        Icon::Search,
                        SEARCH_ICON,
                        ui.visuals().weak_text_color(),
                    );
                    let hint = match &self.backend {
                        BackendState::Ready { images: true, .. } => t!("search-hint-images"),
                        BackendState::Ready { .. } => t!("search-hint-meaning"),
                        _ => t!("search-hint"),
                    };
                    let in_popup = ui.ctx().viewport_id() != egui::ViewportId::ROOT;
                    let text_width =
                        (ui.available_width() - found_width - search_buttons_width(ui, &mode))
                            .max(SEARCH_TEXT_LEAST);
                    // The popup, and a narrow window, show the short hint;
                    // screen readers still read the long one.
                    let shown_hint = if in_popup || !hint_fits(ui, &hint, text_width) {
                        t!("search-hint-short")
                    } else {
                        hint.clone()
                    };
                    // Arabic shows in reading order, with the cursor where
                    // typing goes (`Field`).
                    let te = Field::singleline(&mut self.list.query)
                        .id(search_id())
                        .frame(Frame::NONE)
                        .hint_text(txt(
                            &shown_hint,
                            size::LARGE,
                            Some(ui.visuals().weak_text_color()),
                        ))
                        .font(FontId::proportional(size::LARGE))
                        .align(if i18n::rtl() {
                            Align2::RIGHT_CENTER
                        } else {
                            Align2::LEFT_CENTER
                        })
                        .text_color(ui.visuals().text_color())
                        .desired_width(text_width);
                    let resp = ui.add(te);
                    set_name(&resp, hint.trim_end_matches('…'));
                    // While the popup is open, its search field takes the
                    // keyboard, not the full window's: the popup's first
                    // frame may come after the full window's.
                    if (in_popup || !self.win.is_popup_open())
                        && self.focus_search.swap(false, Ordering::SeqCst)
                    {
                        resp.request_focus();
                    }
                    if resp.changed() {
                        self.query_changed = Some(Instant::now());
                        self.dirty = true;
                        // New words: the selection goes to their best match.
                        self.list.auto_selected = self.list.selected;
                    }
                    far(ui, |ui| {
                        // Search mode, quiet until needed.
                        let mode = self.cfg.search_mode;
                        let meaning_off = matches!(self.backend, BackendState::Off);
                        let non_default = !meaning_off && mode != SearchMode::Hybrid;
                        let label = effective_mode_label(mode, meaning_off);
                        let b = mode_button(ui, &label, non_default);
                        egui::Popup::menu(&b).show(|ui| {
                            let width = mode_menu_width(ui);
                            ui.set_width(width);
                            ui.spacing_mut().item_spacing.y = menus::ROW_GAP;
                            for m in MODES {
                                if mode_option(ui, m, mode == m, width).clicked() {
                                    self.cfg.search_mode = m;
                                    self.save_config();
                                    self.query_changed = Some(Instant::now() - QUERY_DEBOUNCE);
                                    self.dirty = true;
                                }
                            }
                            // The choices stay, but without search by
                            // meaning each finds the words only.
                            if matches!(self.backend, BackendState::Off) {
                                divider(ui);
                                let weak = ui.visuals().weak_text_color();
                                let note = t!("settings-search-mode-meaning-off");
                                let set_up = t!("list-set-up-meaning");
                                Frame::new().inner_margin(MODE_NOTE_MARGIN).show(ui, |ui| {
                                    let font = FontId::proportional(size::SMALL);
                                    bidi::paragraph(ui, &note, font, weak);
                                    row(ui, |ui| {
                                        let link = ui.link(txt(&set_up, size::SMALL, None));
                                        if link.clicked() {
                                            self.open_settings(SettingsPage::Search);
                                        }
                                    });
                                });
                            }
                        });
                        if !self.list.query.is_empty()
                            && icon_button_ex(
                                ui,
                                Icon::Close,
                                &t!("search-clear"),
                                Vec2::splat(CLEAR_BUTTON),
                                SMALL_CLOSE_CROSS,
                                None,
                                None,
                            )
                            .clicked()
                        {
                            self.clear_search();
                        }
                        if let Some(found) = &found {
                            lbl(ui, found, size::SMALL, ui.visuals().weak_text_color());
                        }
                    });
                });
            });
        // A thin edge while it is not in use, so it still reads as a field.
        let edge = if focused_before {
            Stroke::new(SEARCH_FOCUS_EDGE, accent())
        } else {
            Stroke::new(1.0, line_color(ui.visuals().dark_mode))
        };
        ui.painter().rect_stroke(
            out.response.rect,
            CornerRadius::same(radius::MEDIUM),
            edge,
            egui::StrokeKind::Inside,
        );
    }

    /// Empties the search field, which lists everything again.
    pub(super) fn clear_search(&mut self) {
        self.list.query.clear();
        self.list.query_vec = None;
        self.dirty = true;
    }

    /// Shows removable rounded pills for inline filters parsed out of the
    /// query box (`is:*`, `@app`, `#tag`), in both the main window and popup.
    pub(super) fn active_inline_filter_pills(&mut self, ui: &mut Ui) {
        let tokens = self.list.parsed_query().tokens.clone();
        if tokens.is_empty() {
            return;
        }
        ui.add_space(space::TINY);
        let mut remove_token = None;
        row_wrapped(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(FILTER_GAP);
            let dark = ui.visuals().dark_mode;
            let shade = text_shade(accent(), dark);
            let fill = chosen_pill(accent(), dark);
            let (start, end) = (pill_room::SMALL.x as i8, space::TINY as i8);
            let (left, right) = if i18n::rtl() {
                (end, start)
            } else {
                (start, end)
            };
            for (idx, (kind, raw)) in tokens.iter().enumerate() {
                let icon = match kind {
                    crate::search::InlineFilter::Kind(f) => filter_icon(*f, true),
                    crate::search::InlineFilter::Tag(_) => Icon::Tag,
                    crate::search::InlineFilter::App(_) => Icon::AppGeneric,
                };
                Frame::new()
                    .fill(fill)
                    .corner_radius(CornerRadius::same(radius::ROUND))
                    .inner_margin(Margin {
                        left,
                        right,
                        top: pill_room::SMALL.y as i8,
                        bottom: pill_room::SMALL.y as i8,
                    })
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = space::TINY;
                        icons::glyph(ui, icon, size::SMALL, shade);
                        lbl(ui, raw, size::SMALL, shade);
                        if icons::reaching_button(
                            ui,
                            egui::Id::unique(("inline-filter-rm", idx, raw)),
                            (Icon::Close, SMALL_CLOSE_CROSS),
                            &t!("filter-inline-remove"),
                            (size::CONTROL, space::TINY),
                            Some(shade),
                        )
                        .clicked()
                        {
                            remove_token = Some(raw.clone());
                        }
                    });
            }
        });
        if let Some(tok) = remove_token {
            self.list.query = crate::search::strip_inline_token(&self.list.query, &tok);
            self.list.query_vec = None;
            self.query_changed = Some(Instant::now() - QUERY_DEBOUNCE);
            self.dirty = true;
        }
    }

    /// The kind chips, the programs and the tags, wrapping onto more rows
    /// when the window is narrow; Sort by stays at the far end of the first
    /// row, in the room it took in the last frame.
    pub(super) fn filter_chips(&mut self, ui: &mut Ui) {
        let whole = ui.available_rect_before_wrap();
        // As tall as the chips' first row, so Sort by sits on its line.
        let text_height = ui.fonts_mut(|f| f.row_height(&FontId::proportional(size::CONTROL)));
        let first_row = icons::pill_height(text_height).max(ui.spacing().interact_size.y);
        let (chips_room, end_room) = filter_rooms(whole, self.filter_end_w, first_row);
        let mut chips = filter_chips_ui(ui, chips_room);
        self.chips(&mut chips);
        let mut end = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(end_room)
                .layout(far_layout()),
        );
        end.add_space(space::TINY);
        self.sort_menu(&mut end);
        // The room of the wider of the two orders, browsing and searching, so
        // the filters keep their places when a search starts.
        let end_width = [self.cfg.sort, self.cfg.search_sort]
            .map(|order| space::TINY + sort_button_width(ui, order))
            .into_iter()
            .fold(end.min_rect().width(), f32::max);
        ui.advance_cursor_after_rect(chips.min_rect().union(end.min_rect()));
        if (end_width - self.filter_end_w).abs() > 0.5 {
            self.filter_end_w = end_width;
            ui.ctx().request_discard("Sort by changed width");
        }
    }

    /// The chips of `filter_chips`, in `ui`'s wrapping row.
    fn chips(&mut self, ui: &mut Ui) {
        const DIMMED: f32 = 0.45;
        for f in Filter::ALL {
            let total = self.library.items().iter().filter(|i| f.accepts(i)).count();
            let selected = self.list.filter == f;
            // Empty categories add noise; keep them out unless selected.
            if total == 0 && f != Filter::All && !selected {
                continue;
            }
            // A filter counts what choosing it would show, with the tag
            // and programs chosen, and one with none is dimmed (D96).
            let folded = self.weaker_folded();
            let n = self
                .filter_counts
                .as_ref()
                .map_or(total, |c| c.kind(f, folded));
            let dim = n == 0 && !selected;
            let (fg, weak) = if selected {
                let shade = text_shade(accent(), ui.visuals().dark_mode);
                (shade, shade)
            } else {
                (ui.visuals().text_color(), ui.visuals().weak_text_color())
            };
            let chip_job = |count: usize| {
                pill_job(
                    &f.label(),
                    size::CONTROL,
                    fg,
                    Some((count.to_string(), weak)),
                )
            };
            // The room of its whole number, so the filters after it stay in
            // place while a search shows fewer.
            let chip_room = icons::pill_width(ui, chip_job(total));
            let symbol = resting_filter_color(f, ui.visuals().dark_mode);
            // Dimmed in this row itself: a child row of its own would place
            // the chip without wrapping it onto the next row.
            let opacity = ui.opacity();
            if dim {
                ui.multiply_opacity(DIMMED);
            }
            let pill = icons::filter_pill(
                ui,
                filter_icon(f, selected),
                chip_job(n),
                accent(),
                selected,
                symbol,
                chip_room,
            );
            ui.set_opacity(opacity);
            if pill.clicked() {
                self.list.filter = f;
                self.dirty = true;
            }
        }
        self.program_menu(ui);
        self.tag_chips(ui);
    }

    /// "Sort by" button and menu. Best match is offered only while searching.
    pub(super) fn sort_menu(&mut self, ui: &mut Ui) {
        let current = self.sort();
        let chosen = current.label();
        let b = mode_button(ui, &chosen, false);
        set_choice_name(&b, &t!("top-sort-by"), &chosen);
        let b = tip(b, &t!("top-sort-by"));
        let searching = !self.list.query.trim().is_empty();
        let mut pick = None;
        egui::Popup::menu(&b).show(|ui| {
            ui.set_width(MENU_W);
            let weak = ui.visuals().weak_text_color();
            row(ui, |ui| {
                ui.add_space(space::MEDIUM);
                lbl(ui, &t!("top-sort-by-heading"), size::SMALL, weak);
            });
            for s in SortOrder::ALL {
                if s == SortOrder::BestMatch && !searching {
                    continue;
                }
                if check_row(ui, &s.label(), s == current).clicked() {
                    pick = Some(s);
                }
            }
        });
        if let Some(s) = pick {
            self.set_sort(s);
        }
    }

    /// The menu of the programs the copies came from, after the kind chips:
    /// pick one or several to list only their copies. A search at its top
    /// finds a program by its own name or its file name. Left out while no
    /// copy has a program.
    fn program_menu(&mut self, ui: &mut Ui) {
        if !self.library.items().iter().any(|it| it.app.is_some()) {
            return;
        }
        ui.add_space(space::SMALL);
        let chosen_icon;
        let (label, lead) = match self.list.program_filter.as_slice() {
            [] => (t!("filter-programs-all"), Lead::Icon(Icon::AppGeneric)),
            [key] => {
                let key = key.clone();
                let (name, icon) = self.program_name_and_icon(&key);
                chosen_icon = icon;
                let lead = match &chosen_icon {
                    Some(texture) => Lead::Texture(texture),
                    None => Lead::Icon(Icon::AppGeneric),
                };
                (name, lead)
            }
            keys => (
                t!("filter-programs-count", count = keys.len()),
                Lead::Icon(Icon::AppGeneric),
            ),
        };
        let chosen = !self.list.program_filter.is_empty();
        let button = lead_mode_button(ui, Some(lead), &label, chosen);
        set_choice_name(&button, &t!("filter-programs"), &label);
        let button = tip(button, &t!("filter-programs-tip"));
        let opened = button.clicked();
        let mut toggled = None;
        let mut every = false;
        egui::Popup::menu(&button)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(PROGRAM_MENU_WIDTH);
                ui.spacing_mut().item_spacing.y = menus::ROW_GAP;
                let (field, words) = menu_search_words(
                    ui,
                    button.id.with("search"),
                    opened,
                    &t!("filter-programs-search"),
                    PROGRAM_MENU_WIDTH,
                );
                ui.add_space(space::TINY);
                let choices = self.program_choices();
                let shown: Vec<&ProgramChoice> = choices
                    .iter()
                    .filter(|p| matches(&words, &[&p.name, &p.file]))
                    .collect();
                if enter_in(ui, &field) {
                    toggled = shown.first().map(|p| p.key.clone());
                }
                if shown.is_empty() {
                    let none = t!("filter-programs-none-match");
                    nothing_matches(ui, PROGRAM_MENU_WIDTH, &none);
                }
                // The list keeps its height while the search narrows it, so
                // the menu stays on its side of the button (D94).
                let list_id = button.id.with("list");
                steady_list(ui, list_id, opened, PROGRAM_LIST_HEIGHT, |ui| {
                    if words.is_empty()
                        && check_row(
                            ui,
                            &t!("filter-programs-all"),
                            self.list.program_filter.is_empty(),
                        )
                        .clicked()
                    {
                        every = true;
                    }
                    for p in shown {
                        let picked = self.list.program_filter.contains(&p.key);
                        let row = ui
                            .scope(|ui| {
                                // A program choosing would show
                                // nothing of is dimmed, as the chips are.
                                if p.count == 0 && !picked {
                                    ui.multiply_opacity(0.45);
                                }
                                let count = p.count.to_string();
                                program_row(ui, &p.name, p.icon.as_ref(), &count, Some(picked))
                            })
                            .inner;
                        if row.clicked() {
                            toggled = Some(p.key.clone());
                        }
                    }
                });
            });
        if every {
            self.list.program_filter.clear();
            self.dirty = true;
        }
        if let Some(key) = toggled {
            match self.list.program_filter.iter().position(|k| *k == key) {
                Some(at) => {
                    self.list.program_filter.remove(at);
                }
                None => self.list.program_filter.push(key),
            }
            self.dirty = true;
        }
    }

    /// The programs the copies came from, for the menu of programs, each
    /// with what choosing it would show: the most first, and the copies with
    /// no program last.
    fn program_choices(&mut self) -> Vec<ProgramChoice> {
        let folded = self.weaker_folded();
        let mut found: Vec<ProgramChoice> = Vec::new();
        let mut at: std::collections::HashMap<String, usize> = Default::default();
        let mut tried_paths: std::collections::HashSet<&std::path::Path> = Default::default();
        // Walk newest-first so updated Store/MSIX apps pick their current
        // executable path first, and keep checking distinct paths on older
        // copies only while an entry still lacks an icon.
        for it in self.library.items().iter().rev() {
            let key = crate::search::program_key(it);
            if let Some(&index) = at.get(&key) {
                found[index].count += 1;
                if found[index].icon.is_none() {
                    if let Some(path) = it.program.as_deref() {
                        if tried_paths.insert(path) {
                            if let Some(program) =
                                self.programs.get_for(it.app.as_deref(), Some(path))
                            {
                                if let Some(icon) = &program.icon {
                                    found[index].icon = Some(icon.clone());
                                    if !found[index].file.is_empty() {
                                        found[index].name = program.name.clone();
                                    }
                                }
                            }
                        }
                    }
                }
                continue;
            }
            let file = it.app.clone().unwrap_or_default();
            if let Some(path) = it.program.as_deref() {
                tried_paths.insert(path);
            }
            let program = if file.is_empty() {
                None
            } else {
                self.programs
                    .get_for(it.app.as_deref(), it.program.as_deref())
            };
            let name = if file.is_empty() {
                t!("filter-program-none")
            } else {
                crate::app::programs::shown_name(&file, program)
            };
            let icon = program.and_then(|p| p.icon.clone());
            at.insert(key.clone(), found.len());
            found.push(ProgramChoice {
                key,
                file,
                name,
                icon,
                count: 1,
            });
        }
        if let Some(counts) = &self.filter_counts {
            for p in &mut found {
                p.count = counts.program(&p.key, folded);
            }
        }
        order_choices(&mut found);
        found
    }

    /// The own name and icon of the program `key` (a `program_key`), for the
    /// menu's button while it is the only one picked.
    fn program_name_and_icon(&mut self, key: &str) -> (String, Option<TextureHandle>) {
        if key.is_empty() {
            return (t!("filter-program-none"), None);
        }
        // Fast path: once an icon is loaded for this program key, return in
        // O(1) without scanning the history on every frame.
        if let Some(program) = self.programs.get_by_file(key) {
            return (program.name.clone(), program.icon.clone());
        }
        // Also avoid rescanning the entire history every frame once we have
        // confirmed all paths for this program finished loading without an icon,
        // while keeping the proper display name.
        if let Some(name) = self.programs.cached_iconless_name(key) {
            return (name, None);
        }
        let mut fallback_app: Option<String> = None;
        let mut fallback_name: Option<String> = None;
        let mut any_pending = false;
        let mut tried_paths: std::collections::HashSet<&std::path::Path> = Default::default();
        for it in self.library.items().iter().rev() {
            let Some(app) = it.app.as_deref() else {
                continue;
            };
            let matches_key = if app.is_ascii() && key.is_ascii() {
                app.eq_ignore_ascii_case(key)
            } else {
                app.to_lowercase() == key
            };
            if !matches_key {
                continue;
            }
            if fallback_app.is_none() {
                fallback_app = Some(app.to_string());
            }
            let Some(path) = it.program.as_deref() else {
                continue;
            };
            if !tried_paths.insert(path) {
                continue;
            }
            if let Some(program) = self.programs.get_for(Some(app), Some(path)) {
                if let Some(icon) = program.icon.clone() {
                    return (program.name.clone(), Some(icon));
                }
                if fallback_name.is_none() {
                    fallback_name = Some(program.name.clone());
                }
            } else if self.programs.is_path_pending(path) {
                any_pending = true;
            }
        }
        let name = fallback_name.unwrap_or_else(|| match fallback_app.as_deref() {
            Some(app) => crate::app::programs::tidy(app),
            None => t!("filter-program-none"),
        });
        if !any_pending {
            self.programs.mark_iconless(key, name.clone());
        }
        (name, None)
    }

    /// The most used tags as filters after the kind chips; as many as fit on
    /// one row alongside "+N tags", and the rest in that menu.
    pub(super) fn tag_chips(&mut self, ui: &mut Ui) {
        const DIMMED: f32 = 0.45;
        let tags = self.library.all_tags();
        if tags.is_empty() {
            return;
        }
        let mut clicked: Option<String> = None;
        let mut delete: Option<String> = None;
        let active = self.list.tag_filter.clone();
        let is_active = |t: &str| active.as_deref().is_some_and(|a| a.eq_ignore_ascii_case(t));
        let active_idx = tags.iter().position(|(t, _)| is_active(t));
        // A tag counts what choosing it would show (D96).
        let folded = self.weaker_folded();
        let counts = self.filter_counts.as_ref();
        let (text_color, weak) = (ui.visuals().text_color(), ui.visuals().weak_text_color());
        let dark = ui.visuals().dark_mode;
        let tag_job = |t: &str, n: usize| {
            let sel = is_active(t);
            let shade = tag_shade(tag_color(t), dark);
            let (fg, count_color) = if sel {
                (shade, shade)
            } else {
                (text_color, weak)
            };
            pill_job(t, size::CONTROL, fg, Some((n.to_string(), count_color)))
        };
        // The room of its whole number, as the kind chips keep.
        let tag_room = |ui: &Ui, i: usize| {
            let (t, all) = &tags[i];
            icons::pill_width(ui, tag_job(t, *all))
        };
        let gap = ui.spacing().item_spacing.x;
        let mut cached_widths: Vec<Option<f32>> = vec![None; tags.len()];
        let min_width = tags_min_row_width(
            tags.len(),
            active_idx,
            gap,
            &mut |i| *cached_widths[i].get_or_insert_with(|| tag_room(ui, i)),
            &|count| more_tags_width(ui, count),
        );
        tags_divider(ui, min_width + TAG_WRAP_MARGIN);
        let room = ui.available_size_before_wrap().x;
        let (shown_idx, rest_idx) = fit_tags_in_row(
            tags.len(),
            active_idx,
            gap,
            &mut |i| *cached_widths[i].get_or_insert_with(|| tag_room(ui, i)),
            &|count| more_tags_width(ui, count),
            room,
        );
        for i in shown_idx {
            let (t, all) = &tags[i];
            let sel = is_active(t);
            let n = counts.map_or(*all, |c| c.tag(t, folded));
            let chip_room = tag_room(ui, i);
            let dim = n == 0 && !sel;
            let c = tag_color(t);
            // Its symbol has the color its chip has on the items.
            let symbol = Some(symbol_shade(c, dark));
            // Dimmed in this row itself, as the kind chips are: a child row
            // would place the tag without wrapping it onto the next row.
            let opacity = ui.opacity();
            if dim {
                ui.multiply_opacity(DIMMED);
            }
            let pill = icons::filter_pill(ui, Icon::Tag, tag_job(t, n), c, sel, symbol, chip_room);
            ui.set_opacity(opacity);
            let r = tip(
                pill,
                &if sel {
                    t!("tags-show-all")
                } else {
                    t!("tags-filter-tip")
                },
            );
            if r.clicked() {
                clicked = Some(t.clone());
            }
            r.context_menu(|ui| {
                // A row as the other menus' rows.
                let text = t!("tags-remove-everywhere", tag = t.as_str(), count = *all);
                ui.set_width(menu_width(ui, [(text.as_str(), "")]));
                let icon = Some(MenuIcon::Glyph(Icon::Delete));
                if menu_entry(ui, &text, "", Some(RED), icon).clicked() {
                    delete = Some(t.clone());
                }
            });
        }
        let rest: Vec<&(String, usize)> = rest_idx.into_iter().map(|i| &tags[i]).collect();
        if !rest.is_empty() {
            let active_in_rest = rest.iter().any(|(t, _)| is_active(t));
            let more = mode_button(ui, &t!("tags-more", count = rest.len()), active_in_rest);
            let opened = more.clicked();
            // A long list gets a search at its top, as the programs' has; a
            // click in it keeps the menu open.
            let searched = rest.len() > TAGS_WITHOUT_SEARCH;
            egui::Popup::menu(&more)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    ui.set_width(MENU_W);
                    ui.spacing_mut().item_spacing.y = menus::ROW_GAP;
                    let mut words = Vec::new();
                    if searched {
                        let hint = t!("tags-search");
                        let search_id = more.id.with("search");
                        let (field, typed) =
                            menu_search_words(ui, search_id, opened, &hint, MENU_W);
                        ui.add_space(space::TINY);
                        words = typed;
                        let first = rest.iter().find(|(t, _)| matches(&words, &[t]));
                        if enter_in(ui, &field) {
                            clicked = first.map(|(t, _)| t.clone());
                        }
                        if first.is_none() {
                            nothing_matches(ui, MENU_W, &t!("tags-none-match"));
                        }
                    }
                    let list_id = more.id.with("list");
                    steady_list(ui, list_id, opened, TAG_LIST_HEIGHT, |ui| {
                        for (t, all) in rest.iter().filter(|(t, _)| matches(&words, &[t])) {
                            let n = counts.map_or(*all, |c| c.tag(t, folded));
                            let label = t!("tags-with-count", tag = t.as_str(), count = n);
                            let icon = Some(MenuIcon::Colored(Icon::Tag, tag_color(t)));
                            if menu_entry(ui, &label, "", None, icon).clicked() {
                                clicked = Some(t.clone());
                            }
                        }
                    });
                    if clicked.is_some() {
                        ui.close();
                    }
                });
        }
        if let Some(t) = clicked {
            self.list.tag_filter = if is_active(&t) { None } else { Some(t) };
            self.dirty = true;
        }
        if let Some(t) = delete {
            self.run(Command::DeleteTag(t));
        }
    }
}

/// Slight margin kept when fitting tags onto a row so rounding never pushes
/// the last pill or "+N tags" onto a new line.
const TAG_WRAP_MARGIN: f32 = 0.5;

/// How wide the Sort by button is while it shows `order`.
fn sort_button_width(ui: &Ui, order: SortOrder) -> f32 {
    let font = FontId::proportional(size::CONTROL);
    let label = line_galley(ui, &order.label(), font, Color32::PLACEHOLDER);
    mode_button_width(label.size().x, false)
}

/// How wide the "+N tags" menu button is for `count` hidden tags.
fn more_tags_width(ui: &Ui, count: usize) -> f32 {
    let label = t!("tags-more", count = count);
    let g = ui.fonts_mut(|f| {
        f.layout_job(bidi::job(
            &label,
            FontId::proportional(size::CONTROL),
            Color32::PLACEHOLDER,
        ))
    });
    mode_button_width(g.size().x, false)
}

/// The least width `count` tags need to share the filters' row: all of them,
/// or, when that is wider, one tag (the active one if any, else the most
/// used) alongside "+N tags" for the rest. Measures tags lazily and stops as
/// soon as their sum reaches the one-tag fallback.
fn tags_min_row_width(
    count: usize,
    active_idx: Option<usize>,
    gap: f32,
    tag_width: &mut impl FnMut(usize) -> f32,
    more_width: &impl Fn(usize) -> f32,
) -> f32 {
    if count == 0 {
        return 0.0;
    }
    if count == 1 {
        return tag_width(0);
    }
    let must = active_idx.unwrap_or(0);
    let one_and_more = tag_width(must) + gap + more_width(count - 1);
    let mut all = 0.0;
    for i in 0..count {
        if i > 0 {
            all += gap;
        }
        all += tag_width(i);
        if all >= one_and_more {
            return one_and_more;
        }
    }
    all
}

/// Splits `count` tags into indices shown inline and indices hidden behind
/// "+N tags" so every shown pill and the "+N tags" button fit in `room` on
/// one row. Keeps `active_idx` inline whenever at least one tag fits, and
/// measures only the prefix that can fit in `room`.
fn fit_tags_in_row(
    count: usize,
    active_idx: Option<usize>,
    gap: f32,
    tag_width: &mut impl FnMut(usize) -> f32,
    more_width: &impl Fn(usize) -> f32,
    room: f32,
) -> (Vec<usize>, Vec<usize>) {
    if count == 0 {
        return (Vec::new(), Vec::new());
    }
    let budget = (room - TAG_WRAP_MARGIN).max(0.0);
    // Measure only the leading tags that could fit in `budget` (plus the
    // active tag if it lies beyond them).
    let mut prefix_sums = Vec::with_capacity(count.min(16) + 1);
    prefix_sums.push(0.0);
    let mut sum = 0.0;
    let mut all_fit = true;
    for i in 0..count {
        sum += tag_width(i);
        prefix_sums.push(sum);
        if sum + gap * i as f32 > budget {
            all_fit = false;
            break;
        }
    }
    if all_fit {
        return ((0..count).collect(), Vec::new());
    }
    // `prefix_sums.len() - 1` is the first tag count whose tags alone exceed
    // `budget`, so no larger count can fit (with or without `active_idx`).
    let limit = (prefix_sums.len() - 1).min(count - 1);
    let active_w = active_idx.filter(|&a| a >= limit).map(&mut *tag_width);
    for shown_count in (1..=limit).rev() {
        let tags_w = match active_idx {
            Some(a) if a >= shown_count => {
                let aw = active_w.unwrap_or_else(|| tag_width(a));
                prefix_sums[shown_count - 1] + aw
            }
            _ => prefix_sums[shown_count],
        };
        let rest_count = count - shown_count;
        let used = tags_w + gap * shown_count as f32 + more_width(rest_count);
        if used <= budget {
            let shown: Vec<usize> = match active_idx {
                Some(a) if a >= shown_count => {
                    (0..shown_count - 1).chain(std::iter::once(a)).collect()
                }
                _ => (0..shown_count).collect(),
            };
            let rest = (0..count).filter(|i| !shown.contains(i)).collect();
            return (shown, rest);
        }
    }
    (Vec::new(), (0..count).collect())
}

/// The room on each side of the line between the filters and the tags.
const TAGS_DIVIDER_ROOM: f32 = space::SMALL;

/// The line between the filters and the tags, in the wrapping row of
/// filters, kept on one row with the first tag, `first_width` wide. Where
/// the two don't fit after the filters, the tags start the next row
/// without the line, so it never stands alone at a row's end or start.
fn tags_divider(ui: &mut Ui, first_width: f32) {
    let line = Vec2::new(1.0, 18.0);
    let gap = ui.spacing().item_spacing.x;
    let needed = TAGS_DIVIDER_ROOM + line.x + gap + TAGS_DIVIDER_ROOM + first_width;
    if ui.available_size_before_wrap().x < needed {
        ui.end_row();
        return;
    }
    ui.add_space(TAGS_DIVIDER_ROOM);
    let (rect, _) = ui.allocate_exact_size(line, Sense::hover());
    ui.painter().rect_filled(
        rect,
        CornerRadius::ZERO,
        ui.visuals().weak_text_color().gamma_multiply(0.3),
    );
    ui.add_space(TAGS_DIVIDER_ROOM);
}

/// Up to this many tags in the "+N tags" menu, it has no search.
const TAGS_WITHOUT_SEARCH: usize = 8;

/// How many tags the "+N tags" menu shows at once before it scrolls.
const TAG_LIST_ROWS: usize = 4;

/// How tall the "+N tags" menu's list grows before it scrolls.
const TAG_LIST_HEIGHT: f32 =
    TAG_LIST_ROWS as f32 * menus::ROW + (TAG_LIST_ROWS - 1) as f32 * menus::ROW_GAP;

/// Between two filter chips, and between their rows when they wrap.
const FILTER_GAP: f32 = 4.0;

/// Where the filter chips and Sort by go in `whole`, the room left under
/// the search field, with Sort by `end_width` wide: the chips
/// from the reading start, Sort by at the far end of their first row.
/// Both are one row (`first_row`) tall: the chips wrap onto more rows below
/// it. A taller room would centre the chips' first row in it, and the top
/// panel, which takes the height of what it holds, would keep that height.
fn filter_rooms(whole: Rect, end_width: f32, first_row: f32) -> (Rect, Rect) {
    let chips_width = (whole.width() - end_width - space::MEDIUM).max(0.0);
    let chips_room = flip(
        whole,
        Rect::from_min_size(whole.min, Vec2::new(chips_width, first_row)),
    );
    let end_room = Rect::from_min_size(whole.min, Vec2::new(whole.width(), first_row));
    (chips_room, end_room)
}

/// The wrapping row the filter chips go in, in `room` from `filter_rooms`.
fn filter_chips_ui(ui: &mut Ui, room: Rect) -> Ui {
    let mut chips = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(room)
            .layout(row_layout().with_main_wrap(true)),
    );
    chips.spacing_mut().item_spacing = Vec2::splat(FILTER_GAP);
    chips
}

/// How tall the search field is, the room inside its end, before its
/// buttons, and how thick its edge is while it is in use.
const SEARCH_HEIGHT: f32 = 40.0;
const SEARCH_END_ROOM: f32 = 6.0;
const SEARCH_FOCUS_EDGE: f32 = 1.5;

/// How big the search field's clear button is.
const CLEAR_BUTTON: f32 = SMALL_CLOSE_BUTTON;

/// Around the note under the search modes when search by meaning is off:
/// its text starts where the modes' names start.
const MODE_NOTE_MARGIN: Margin = Margin::symmetric(MODE_TEXT_START as i8, MODE_NOTE_DOWN as i8);

/// The room above and below the note's text.
const MODE_NOTE_DOWN: f32 = 6.0;

/// Honest mode label: when search by meaning is off, search goes by words,
/// whatever mode is saved.
fn effective_mode_label(mode: SearchMode, meaning_off: bool) -> String {
    if meaning_off {
        t!("search-mode-words-fuzzy")
    } else {
        mode_label(mode)
    }
}

/// How narrow the search field can be with its displayed mode `label`: its
/// margins, its icon, the least room for typing and its buttons.
fn search_field_least(ui: &Ui, label: &str) -> f32 {
    let gap = ui.spacing().item_spacing.x;
    space::MEDIUM
        + SEARCH_END_ROOM
        + SEARCH_ICON
        + gap
        + SEARCH_TEXT_LEAST
        + search_buttons_width(ui, label)
}

/// Whether the search field's `hint` shows whole in `room`: a cut one loses
/// its first word in Arabic, as egui cuts the right end of the line.
fn hint_fits(ui: &Ui, hint: &str, room: f32) -> bool {
    let font = FontId::proportional(size::LARGE);
    let line = line_galley(ui, hint, font, Color32::PLACEHOLDER);
    line.size().x + field::HINT_GAP <= room
}

/// How big the search field's icon is, and the least room it keeps for
/// the typed words.
const SEARCH_ICON: f32 = 16.0;
const SEARCH_TEXT_LEAST: f32 = 80.0;

/// The room the search field leaves after its text for its buttons, in any
/// language: the gap, the button showing `label` and the clear
/// button with the gap between them. The clear button's room stays while
/// there is no text, so the field doesn't change width as typing starts.
fn search_buttons_width(ui: &Ui, label: &str) -> f32 {
    let label = ui.fonts_mut(|f| {
        f.layout_job(bidi::job(
            label,
            FontId::proportional(size::CONTROL),
            Color32::PLACEHOLDER,
        ))
    });
    let gap = ui.spacing().item_spacing.x;
    gap + mode_button_width(label.size().x, false) + gap + CLEAR_BUTTON
}

/// What was clicked in the layout controls.
#[derive(Clone, Copy, Debug, PartialEq)]
enum LayoutClick {
    Grid,
    List,
    /// The details pane's button.
    Pane,
}

/// What the layout controls light for `view` with the details pane `open`
/// beside it or not: Grid or List in the switch (List also for Detail, the
/// list with its pane), and whether the pane's button is lit.
fn layout_lit(view: ViewMode, open: bool) -> (ViewMode, bool) {
    match view {
        ViewMode::Grid => (ViewMode::Grid, open),
        ViewMode::List => (ViewMode::List, open),
        ViewMode::Detail => (ViewMode::List, true),
    }
}

/// Grid or the list chosen in the switch, from a view with the details
/// pane `open` or not: the pane stays as it is, and the list with its pane
/// is Detail. The view to show, and whether the pane is open beside it.
fn layout_chosen(grid: bool, open: bool) -> (ViewMode, bool) {
    match (grid, open) {
        (true, open) => (ViewMode::Grid, open),
        (false, true) => (ViewMode::Detail, true),
        (false, false) => (ViewMode::List, false),
    }
}

/// The details pane's button clicked in `view`, with the pane `open` or
/// not: with the list it switches between List and Detail; with the grid,
/// and with the pane Open details put beside the list, it opens or closes
/// the pane.
fn pane_clicked(view: ViewMode, open: bool) -> (ViewMode, bool) {
    match (view, open) {
        (ViewMode::Detail, _) => (ViewMode::List, false),
        (ViewMode::List, true) => (ViewMode::List, false),
        (ViewMode::List, false) => (ViewMode::Detail, true),
        (ViewMode::Grid, open) => (ViewMode::Grid, !open),
    }
}

/// How big a layout button is, and the room its track keeps around it.
const LAYOUT_BUTTON: f32 = 30.0;
const LAYOUT_PAD: f32 = 2.0;

/// Grid and List on one track in reading order, the one shown lit, and
/// after a small gap the details pane's button on a track of its own, lit
/// while the pane is open. Each tip names its key: the view key for Grid
/// and List, the key that opens details for the pane. In Arabic the pane's
/// icon is mirrored, as the pane opens on the left. The click, if any; a
/// click on the lit part of the switch is none.
fn layout_controls(
    ui: &mut Ui,
    view: ViewMode,
    open: bool,
    keys: &crate::config::Keys,
) -> Option<LayoutClick> {
    let (switch_w, pane_w) = (
        2.0 * LAYOUT_BUTTON + 2.0 * LAYOUT_PAD,
        LAYOUT_BUTTON + 2.0 * LAYOUT_PAD,
    );
    let height = LAYOUT_BUTTON + 2.0 * LAYOUT_PAD;
    let (whole, _) = ui.allocate_exact_size(
        Vec2::new(switch_w + space::TINY + pane_w, height),
        Sense::hover(),
    );
    // Laid out from the left, then mirrored for Arabic.
    let part = |x: f32, width: f32| {
        flip(
            whole,
            Rect::from_min_size(
                Pos2::new(whole.left() + x, whole.top()),
                Vec2::new(width, height),
            ),
        )
    };
    let (switch, pane) = (part(0.0, switch_w), part(switch_w + space::TINY, pane_w));
    for track in [switch, pane] {
        ui.painter().rect_filled(
            track,
            CornerRadius::same(radius::MEDIUM),
            ui.visuals().widgets.inactive.weak_bg_fill,
        );
    }
    let (lit_view, pane_lit) = layout_lit(view, open);
    let mut clicked = None;
    for (i, (mode, click)) in [
        (ViewMode::Grid, LayoutClick::Grid),
        (ViewMode::List, LayoutClick::List),
    ]
    .into_iter()
    .enumerate()
    {
        // Each takes its half of the track, the track's rounded end
        // included, so a lit one shows no gray around it.
        let at = Rect::from_min_size(
            switch.min + Vec2::new(i as f32 * switch_w / 2.0, 0.0),
            Vec2::new(switch_w / 2.0, height),
        );
        let at = flip(switch, at);
        let button = LayoutButton {
            id: egui::Id::unique(("view", i)),
            is_toggle: false,
            name: hint(&mode.label(), &keys.view),
            icon: view_icon(mode),
            lit: lit_view == mode,
        };
        let corners = part_corners(switch, at, radius::MEDIUM);
        if button.show(ui, at, corners).clicked() && !button.lit {
            clicked = Some(click);
        }
    }
    let button = LayoutButton {
        id: egui::Id::unique("details-pane-button"),
        is_toggle: true,
        name: hint(&t!("top-details-pane"), &keys.details),
        // Detail's icon, which `icons::paint` mirrors in Arabic.
        icon: Icon::Detail,
        lit: pane_lit,
    };
    if button
        .show(ui, pane, CornerRadius::same(radius::MEDIUM))
        .clicked()
    {
        clicked = Some(LayoutClick::Pane);
    }
    clicked
}

/// One button of the layout controls.
struct LayoutButton {
    id: egui::Id,
    /// A button that stays lit while its pane is open, and that a click
    /// turns off again. Otherwise a part of a choice of one, where a click
    /// on the lit part does nothing.
    is_toggle: bool,
    /// Its name and its tip.
    name: String,
    icon: Icon,
    lit: bool,
}

impl LayoutButton {
    /// Draws the button in `rect` with `round` corners: tinted while lit,
    /// lighter under the pointer, darker while pressed, its icon in the
    /// middle. A lit one answers the pointer only when a click turns it off.
    fn show(&self, ui: &Ui, rect: Rect, round: CornerRadius) -> egui::Response {
        let resp = ui.interact(rect, self.id, Sense::click());
        // What a screen reader calls it; it also hears whether it is lit.
        let role = if self.is_toggle {
            egui::Role::Button
        } else {
            egui::Role::RadioButton
        };
        resp.widget_info(|| egui::WidgetInfo::selected(role, true, self.lit, &self.name));
        let is_pressed = resp.is_pointer_button_down_on();
        let v = ui.visuals();
        if self.lit {
            // Stronger on a dark track, so the lit button stands out. Mixed
            // with the track, so no gray shows through it, and with the
            // accent's edge, as a chosen setting has.
            let tint = accent().gamma_multiply(if v.dark_mode { 0.34 } else { 0.18 });
            let face = v.widgets.inactive.weak_bg_fill.blend(tint);
            let edge = Stroke::new(1.0, chosen_edge(accent()));
            ui.painter()
                .rect(rect, round, face, edge, egui::StrokeKind::Inside);
            if self.is_toggle && (resp.hovered() || is_pressed) {
                ui.painter().rect_filled(rect, round, lit(is_pressed));
            }
        } else if is_pressed {
            ui.painter()
                .rect_filled(rect, round, v.widgets.active.weak_bg_fill);
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(rect, round, v.widgets.hovered.weak_bg_fill);
        }
        let color = match (self.lit, resp.hovered()) {
            (true, _) => text_shade(accent(), v.dark_mode),
            (false, true) => v.strong_text_color(),
            (false, false) => v.text_color(),
        };
        let icon = Rect::from_center_size(rect.center(), Vec2::splat(16.0));
        icons::paint(ui.painter(), icon, self.icon, color);
        tip(resp, &self.name)
    }
}

/// A flat button with an icon and its word.
fn word_button(ui: &mut Ui, icon: Icon, word: &str) -> egui::Response {
    let label = txt(word, size::CONTROL, None);
    let (galley, inner) = icons::icon_text_size(ui, &label, size::CONTROL, 16.0);
    let pad = 10.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(inner.x + 2.0 * pad, 34.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, word));
    let v = ui.visuals();
    let p = ui.painter();
    // The view switcher's background, so it reads as a button.
    let fill = if resp.is_pointer_button_down_on() {
        v.widgets.active.weak_bg_fill
    } else if resp.hovered() {
        v.widgets.hovered.weak_bg_fill
    } else {
        v.widgets.inactive.weak_bg_fill
    };
    p.rect_filled(rect, CornerRadius::same(radius::MEDIUM), fill);
    icons::paint_icon_text(
        p,
        rect.shrink2(Vec2::new(pad, 0.0)),
        icon,
        16.0,
        galley,
        v.text_color(),
    );
    resp
}

/// How wide the menu of programs is.
const PROGRAM_MENU_WIDTH: f32 = 300.0;

/// How tall its list of programs grows before it scrolls.
const PROGRAM_LIST_HEIGHT: f32 = 320.0;

/// Puts the program with the most copies (or results) first, then by name,
/// and the copies with no program last.
fn order_choices(choices: &mut [ProgramChoice]) {
    choices.sort_by_cached_key(|p| {
        (
            p.key.is_empty(),
            std::cmp::Reverse(p.count),
            p.name.to_lowercase(),
        )
    });
}

/// A program the copies came from, as the menu of programs shows it.
struct ProgramChoice {
    /// Its `program_key`, which the filter keeps.
    key: String,
    /// Its file name, as in `Code.exe`; empty for copies with no program.
    file: String,
    /// Its own name, as in "Visual Studio Code".
    name: String,
    icon: Option<TextureHandle>,
    /// How many copies came from it, or how many results while searching.
    count: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::accesskit::{Role, Toggled};

    /// The search field's buttons, laid out as the field lays them out, fit
    /// in the room it leaves them, whatever the search mode.
    fn check_search_buttons_fit() {
        let ctx = egui::Context::default();
        add_fonts(&ctx);
        // The fonts apply from the next frame.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let gap = ui.spacing().item_spacing.x;
            let mut labels: Vec<String> = MODES.iter().map(|&m| mode_label(m)).collect();
            labels.push(effective_mode_label(SearchMode::Hybrid, true));
            for label in labels {
                let room = search_buttons_width(ui, &label);
                let used = ui
                    .allocate_ui_with_layout(
                        Vec2::new(600.0, 40.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            mode_button(ui, &label, false);
                            let size = Vec2::splat(CLEAR_BUTTON);
                            icon_button_ex(
                                ui,
                                Icon::Close,
                                "x",
                                size,
                                SMALL_CLOSE_CROSS,
                                None,
                                None,
                            );
                            ui.min_rect().width()
                        },
                    )
                    .inner;
                assert!(
                    gap + used <= room + 0.5,
                    "{label}: the buttons take {} and have {room}",
                    gap + used
                );
            }
        })
        .textures_delta
        .clear();
    }

    crate::test_ui::arabic_test_pair!(
        the_search_buttons_fit,
        the_search_buttons_fit_in_arabic_too,
        the_search_buttons_fit_in_arabic,
        check_search_buttons_fit
    );

    /// A filter whose number loses a digit in a search leaves the next one in
    /// its place, and its own tint stays tight around its words. A search
    /// hint that doesn't fit whole is known as such.
    fn check_filters_stay_in_place() {
        let ctx = egui::Context::default();
        add_fonts(&ctx);
        // The fonts apply from the next frame.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let job = |n: usize| {
                let count = Some((n.to_string(), Color32::WHITE));
                pill_job("Text", size::CONTROL, Color32::WHITE, count)
            };
            let room = icons::pill_width(ui, job(27));
            let mut places = Vec::new();
            for n in [27, 2] {
                row(ui, |ui| {
                    let icon = Icon::Text;
                    let first =
                        icons::filter_pill(ui, icon, job(n), accent(), false, None, room).rect;
                    let next = icons::pill(ui, icon, job(3), accent(), false).rect;
                    places.push((first, next));
                });
            }
            let [(whole, next), (short, next_searching)] = places[..] else {
                panic!("two rows");
            };
            assert!(
                (next.left() - next_searching.left()).abs() < 0.5,
                "{places:?}"
            );
            assert!((whole.width() - room).abs() < 0.5);
            assert!(short.width() < whole.width() - 2.0, "{places:?}");
            let start = |rect: Rect| {
                if i18n::rtl() {
                    rect.right()
                } else {
                    rect.left()
                }
            };
            assert!((start(whole) - start(short)).abs() < 0.5, "{places:?}");

            let hint = t!("search-hint-images");
            assert!(hint_fits(ui, &hint, 600.0) && !hint_fits(ui, &hint, 120.0));
            assert!(hint_fits(ui, &t!("search-hint-short"), 120.0));
        })
        .textures_delta
        .clear();
    }

    crate::test_ui::arabic_test_pair!(
        the_filters_stay_in_place_while_searching,
        the_filters_stay_in_place_while_searching_right_to_left,
        the_filters_stay_in_place_while_searching_in_arabic,
        check_filters_stay_in_place
    );

    /// One frame of a top panel holding filter chips `width` wide, or a
    /// block `stale` tall in its place: where the panel ends and the chips
    /// are.
    fn chips_frame(ctx: &egui::Context, width: f32, stale: Option<f32>) -> (Rect, Vec<Rect>) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 800.0))),
            ..Default::default()
        };
        let mut panel = Rect::NOTHING;
        let mut chips = Vec::new();
        let mut output = ctx.run_ui(input, |ui| {
            panel = egui::Panel::top("top")
                .show(ui, |ui| {
                    if let Some(height) = stale {
                        ui.allocate_exact_size(Vec2::new(10.0, height), Sense::hover());
                        return;
                    }
                    let whole = ui.available_rect_before_wrap();
                    let (room, _) = filter_rooms(whole, 120.0, 28.0);
                    let mut row = filter_chips_ui(ui, room);
                    for _ in 0..12 {
                        let (chip, _) =
                            row.allocate_exact_size(Vec2::new(80.0, 28.0), Sense::hover());
                        chips.push(chip);
                    }
                    ui.advance_cursor_after_rect(row.min_rect());
                })
                .response
                .rect;
        });
        output.textures_delta.clear();
        (panel, chips)
    }

    /// The chips start at the top of the room under the search field and
    /// wrap below it, even when the top panel remembers a much taller
    /// height, as an old app.ron can; the panel then shrinks to the chips.
    fn check_chips_stay_at_the_top() {
        let ctx = egui::Context::default();
        // The height an earlier start left in egui's memory.
        chips_frame(&ctx, 1600.0, Some(700.0));
        for width in [500.0, 1600.0] {
            let mut last = (Rect::NOTHING, Vec::new());
            for _ in 0..3 {
                last = chips_frame(&ctx, width, None);
            }
            let (panel, chips) = last;
            let top = chips.iter().map(|c| c.top()).fold(f32::INFINITY, f32::min);
            let bottom = chips.iter().map(|c| c.bottom()).fold(0.0, f32::max);
            let at = format!("rtl {}, {width} wide: {panel:?}, {chips:?}", i18n::rtl());
            assert!(top - panel.top() < 20.0, "{at}");
            assert!(panel.bottom() - bottom < 20.0, "{at}");
            let rows = if width < 1000.0 { 3 } else { 1 };
            let tops: std::collections::BTreeSet<i32> =
                chips.iter().map(|c| c.top() as i32).collect();
            assert!(tops.len() >= rows, "{at}");
        }
    }

    crate::test_ui::arabic_test_pair!(
        the_filter_chips_stay_at_the_top_of_a_tall_remembered_panel,
        the_filter_chips_stay_at_the_top_right_to_left,
        the_filter_chips_stay_at_the_top_in_arabic,
        check_chips_stay_at_the_top
    );

    /// The line before the tags stays on the row of the first tag, after
    /// filters of any width; where both don't fit, the first tag starts the
    /// next row without the line. The tag stays inside the filters' room.
    fn check_tags_divider() {
        let ctx = egui::Context::default();
        let room = Rect::from_min_size(Pos2::new(16.0, 20.0), Vec2::new(400.0, 28.0));
        let first = 80.0;
        for filled in (30..=400).step_by(3).map(|n| n as f32) {
            let mut tag = Rect::NOTHING;
            let mut filler = Rect::NOTHING;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let mut row = filter_chips_ui(ui, room);
                // Filters up to `filled` points wide, as chips of 60.
                let mut left = filled;
                while left > 0.0 {
                    let width = left.min(60.0);
                    filler = row
                        .allocate_exact_size(Vec2::new(width, 28.0), Sense::hover())
                        .0;
                    left -= 60.0;
                }
                tags_divider(&mut row, first);
                tag = row
                    .allocate_exact_size(Vec2::new(first, 28.0), Sense::hover())
                    .0;
            });
            output.textures_delta.clear();
            let lines: Vec<Rect> = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(shape) if shape.rect.width() <= 1.0 => Some(shape.rect),
                    _ => None,
                })
                .collect();
            let at = format!(
                "rtl {}, filled {filled}: tag {tag:?}, lines {lines:?}",
                i18n::rtl()
            );
            assert!(
                tag.left() >= room.left() - 0.5 && tag.right() <= room.right() + 0.5,
                "{at}"
            );
            let row_start = flip(room, Rect::from_min_size(room.min, tag.size()));
            let starts_a_row = (tag.left() - row_start.left()).abs() < 0.5;
            match lines.as_slice() {
                [] => assert!(starts_a_row, "{at}"),
                [line] => {
                    assert!(!starts_a_row, "{at}");
                    assert!((line.center().y - tag.center().y).abs() < 0.5, "{at}");
                    assert!((filler.center().y - tag.center().y).abs() < 0.5, "{at}");
                }
                _ => panic!("{at}"),
            }
        }
    }

    crate::test_ui::arabic_test_pair!(
        the_tags_line_stays_with_the_first_tag,
        the_tags_line_stays_with_the_first_tag_right_to_left,
        the_tags_line_stays_with_the_first_tag_in_arabic,
        check_tags_divider
    );

    /// Across filter-bar widths and leading filter widths, every shown tag
    /// pill and the "+N tags" button stay on one row inside the filters'
    /// room, and an active overflow tag is kept visible on that row.
    fn check_tags_stay_on_one_row() {
        let ctx = egui::Context::default();
        add_fonts(&ctx);
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let tags = [
            ("API Key", 4usize),
            ("iSaned", 2),
            ("OpenRouter", 2),
            ("Dev Backend", 1),
            ("email", 1),
            ("NVIDIA", 1),
            ("Store", 1),
        ];
        for active_idx in [None, Some(6)] {
            for total_width in (360..=1200).step_by(23).map(|n| n as f32) {
                let room = Rect::from_min_size(Pos2::new(16.0, 20.0), Vec2::new(total_width, 28.0));
                let filled = 260.0_f32.min(total_width - 100.0);
                let mut rects: Vec<Rect> = Vec::new();
                let mut shown_out: Vec<usize> = Vec::new();
                let mut rest_out: Vec<usize> = Vec::new();
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    let mut row = filter_chips_ui(ui, room);
                    row.allocate_exact_size(Vec2::new(filled, 28.0), Sense::hover());
                    let fg = row.visuals().text_color();
                    let weak = row.visuals().weak_text_color();
                    let widths: Vec<f32> = tags
                        .iter()
                        .map(|(t, n)| {
                            icons::pill_width(
                                &row,
                                pill_job(t, size::CONTROL, fg, Some((n.to_string(), weak))),
                            )
                        })
                        .collect();
                    let gap = row.spacing().item_spacing.x;
                    let min_width = tags_min_row_width(
                        widths.len(),
                        active_idx,
                        gap,
                        &mut |i| widths[i],
                        &|c| more_tags_width(&row, c),
                    );
                    tags_divider(&mut row, min_width + TAG_WRAP_MARGIN);
                    let avail = row.available_size_before_wrap().x;
                    let (shown, rest) = fit_tags_in_row(
                        widths.len(),
                        active_idx,
                        gap,
                        &mut |i| widths[i],
                        &|c| more_tags_width(&row, c),
                        avail,
                    );
                    for &i in &shown {
                        let (t, n) = tags[i];
                        let job = pill_job(t, size::CONTROL, fg, Some((n.to_string(), weak)));
                        let r = icons::pill(
                            &mut row,
                            Icon::Tag,
                            job,
                            tag_color(t),
                            active_idx == Some(i),
                        );
                        rects.push(r.rect);
                    }
                    if !rest.is_empty() {
                        let r = mode_button(&mut row, &t!("tags-more", count = rest.len()), false);
                        rects.push(r.rect);
                    }
                    shown_out = shown;
                    rest_out = rest;
                });
                output.textures_delta.clear();
                let at = format!(
                    "rtl {}, active {active_idx:?}, width {total_width}: shown {shown_out:?}, rest {rest_out:?}, rects {rects:?}",
                    i18n::rtl()
                );
                assert_eq!(shown_out.len() + rest_out.len(), tags.len(), "{at}");
                assert!(!rects.is_empty(), "{at}");
                let y = rects[0].center().y;
                for r in &rects {
                    assert!(
                        (r.center().y - y).abs() < 0.5,
                        "wrapped onto another row: {at}"
                    );
                    assert!(
                        r.left() >= room.left() - 0.5 && r.right() <= room.right() + 0.5,
                        "outside filters room: {at}"
                    );
                }
                if let Some(a) = active_idx {
                    if !shown_out.is_empty() {
                        assert!(shown_out.contains(&a), "active tag hidden: {at}");
                    }
                }
            }
        }
    }

    crate::test_ui::arabic_test_pair!(
        the_tags_and_more_button_stay_on_one_row,
        the_tags_and_more_button_stay_on_one_row_right_to_left,
        the_tags_and_more_button_stay_on_one_row_in_arabic,
        check_tags_stay_on_one_row
    );

    #[test]
    fn fitting_many_tags_only_measures_the_visible_prefix() {
        let mut measured = 0usize;
        let more_calls = std::cell::Cell::new(0usize);
        let (shown, rest) = fit_tags_in_row(
            200,
            Some(150),
            4.0,
            &mut |_| {
                measured += 1;
                80.0
            },
            &|_| {
                more_calls.set(more_calls.get() + 1);
                75.0
            },
            420.0,
        );
        assert_eq!(shown, [0, 1, 2, 150]);
        assert_eq!(rest.len(), 196);
        assert!(measured <= 8, "measured {measured} tags out of 200");
        assert!(
            more_calls.get() <= 4,
            "measured +N tags {} times",
            more_calls.get()
        );
    }

    /// The "+N tags" menu's list fits 1 to 4 tags to their exact height with
    /// no trailing blank space, and caps at 4 rows (scrolling) for more.
    #[test]
    fn the_tags_menu_fits_up_to_four_rows_before_scrolling() {
        let ctx = egui::Context::default();
        let measure = |rows: usize| -> (f32, f32) {
            let mut list_h = 0.0;
            let mut popup_h = 0.0;
            let id = egui::Id::unique(("tags-menu-btn", rows));
            for step in 0..3 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
                        ..Default::default()
                    },
                    |ui| {
                        let (_, button) =
                            ui.allocate_exact_size(Vec2::new(80.0, 28.0), Sense::click());
                        if step == 0 {
                            egui::Popup::open_id(ui.ctx(), id);
                        }
                        let opened = step == 0;
                        let resp = egui::Popup::menu(&button)
                            .id(id)
                            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                            .show(|ui| {
                                ui.set_width(MENU_W);
                                ui.spacing_mut().item_spacing.y = menus::ROW_GAP;
                                let list = ui.scope(|ui| {
                                    steady_list(
                                        ui,
                                        id.with("list"),
                                        opened,
                                        TAG_LIST_HEIGHT,
                                        |ui| {
                                            for i in 0..rows {
                                                let label = format!("Tag {i}   1");
                                                icons::menu_item(ui, Icon::Tag, &label);
                                            }
                                        },
                                    );
                                });
                                list_h = list.response.rect.height();
                            });
                        if let Some(inner) = resp {
                            popup_h = inner.response.rect.height();
                        }
                    },
                );
                output.textures_delta.clear();
            }
            (list_h, popup_h)
        };
        let (one_list, one_popup) = measure(1);
        assert!(
            (one_list - menus::ROW).abs() < 1.0,
            "1 row list: got {one_list}, expected {}",
            menus::ROW
        );
        assert!(
            one_popup < menus::ROW + 24.0,
            "1 row popup has no blank space below it: got {one_popup}"
        );
        for rows in 2..=TAG_LIST_ROWS {
            let expected = rows as f32 * menus::ROW + (rows - 1) as f32 * menus::ROW_GAP;
            let (list_h, _) = measure(rows);
            assert!(
                (list_h - expected).abs() < 1.0,
                "{rows} rows: got {list_h}, expected {expected}"
            );
        }
        for rows in [TAG_LIST_ROWS + 1, 10] {
            let (list_h, _) = measure(rows);
            assert!(
                (list_h - TAG_LIST_HEIGHT).abs() < 1.0,
                "{rows} rows: got {list_h}, expected {TAG_LIST_HEIGHT}"
            );
        }
    }

    #[test]
    fn the_programs_menu_puts_the_most_copies_first_and_finds_by_either_name() {
        let choice = |key: &str, name: &str, count| ProgramChoice {
            key: key.into(),
            file: key.into(),
            name: name.into(),
            icon: None,
            count,
        };
        let mut choices = vec![
            choice("", "No program", 9),
            choice("teams.exe", "Microsoft Teams", 2),
            choice("code.exe", "Visual Studio Code", 5),
            choice("chrome.exe", "Google Chrome", 2),
        ];
        order_choices(&mut choices);
        let names: Vec<&str> = choices.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Visual Studio Code",
                "Google Chrome",
                "Microsoft Teams",
                "No program"
            ]
        );
        let found = |search: &str| {
            let words = search_words(search);
            choices
                .iter()
                .filter(|p| matches(&words, &[&p.name, &p.file]))
                .map(|p| p.key.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(found("studio"), ["code.exe"], "by its own name");
        assert_eq!(found("CHROME.EXE"), ["chrome.exe"], "by its file name");
        assert_eq!(found("microsoft teams"), ["teams.exe"], "every word");
        assert!(found("zoom").is_empty());
    }

    #[test]
    fn the_switch_lights_grid_or_list_and_the_button_the_pane() {
        use ViewMode::*;
        // Grid, Grid with the pane, List, List with the pane Open details
        // put beside it, and Detail, the list with its pane.
        assert_eq!(layout_lit(Grid, false), (Grid, false));
        assert_eq!(layout_lit(Grid, true), (Grid, true));
        assert_eq!(layout_lit(List, false), (List, false));
        assert_eq!(layout_lit(List, true), (List, true));
        assert_eq!(layout_lit(Detail, true), (List, true));
    }

    #[test]
    fn the_pane_button_opens_and_closes_the_pane() {
        use ViewMode::*;
        assert_eq!(pane_clicked(Grid, false), (Grid, true));
        assert_eq!(pane_clicked(Grid, true), (Grid, false));
        assert_eq!(pane_clicked(List, false), (Detail, true));
        assert_eq!(pane_clicked(Detail, true), (List, false));
        // The pane Open details put beside the list closes.
        assert_eq!(pane_clicked(List, true), (List, false));
    }

    #[test]
    fn grid_or_list_keeps_the_pane_as_it_is() {
        use ViewMode::*;
        // Detail to Grid: the grid with the pane open.
        assert_eq!(layout_chosen(true, true), (Grid, true));
        // The grid with the pane to List: Detail.
        assert_eq!(layout_chosen(false, true), (Detail, true));
        assert_eq!(layout_chosen(false, false), (List, false));
        assert_eq!(layout_chosen(true, false), (Grid, false));
    }

    /// What one frame of the layout controls gave: the click, the screen
    /// reader's tree and the shapes drawn.
    type Frame = (
        Option<LayoutClick>,
        egui::accesskit::TreeUpdate,
        Vec<egui::Shape>,
    );

    /// One frame of the layout controls for `view` with the pane `open`.
    fn frame(ctx: &egui::Context, events: Vec<egui::Event>, view: ViewMode, open: bool) -> Frame {
        let input = egui::RawInput {
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 100.0))),
            ..Default::default()
        };
        let keys = crate::config::Keys::default();
        let mut clicked = None;
        let mut output = ctx.run_ui(input, |ui| {
            clicked = layout_controls(ui, view, open, &keys);
        });
        // The texture uploads no renderer takes here.
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.expect("a tree");
        let shapes = output.shapes.into_iter().map(|c| c.shape).collect();
        (clicked, tree, shapes)
    }

    fn context() -> egui::Context {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        icons::register(&ctx);
        ctx
    }

    /// The buttons a screen reader finds: role, name, whether it is
    /// pressed or chosen, and where it is.
    fn buttons(tree: &egui::accesskit::TreeUpdate) -> Vec<(Role, String, bool, Rect)> {
        tree.nodes
            .iter()
            .filter(|(_, node)| matches!(node.role(), Role::Button | Role::RadioButton))
            .map(|(_, node)| {
                let b = node.bounds().expect("a place");
                let rect = Rect::from_min_max(
                    Pos2::new(b.x0 as f32, b.y0 as f32),
                    Pos2::new(b.x1 as f32, b.y1 as f32),
                );
                let pressed = node.toggled() == Some(Toggled::True);
                let name = node.label().unwrap_or("").to_string();
                (node.role(), name, pressed, rect)
            })
            .collect()
    }

    /// Grid and List are a choice of one, the pane's button a button that
    /// stays pressed while the pane is open; a click on that button from
    /// each layout reaches it.
    #[test]
    fn the_layout_controls_say_their_state_and_take_a_click() {
        let keys = crate::config::Keys::default();
        let pane_name = hint(&t!("top-details-pane"), &keys.details);
        for (view, open) in [
            (ViewMode::Grid, false),
            (ViewMode::Grid, true),
            (ViewMode::List, false),
            (ViewMode::Detail, true),
        ] {
            let ctx = context();
            let (_, tree, _) = frame(&ctx, Vec::new(), view, open);
            let found = buttons(&tree);
            let (lit_view, pane_lit) = layout_lit(view, open);
            let case = format!("{view:?}, pane open {open}: {found:?}");
            for mode in [ViewMode::Grid, ViewMode::List] {
                let name = hint(&mode.label(), &keys.view);
                let part = found.iter().find(|(_, n, ..)| *n == name).expect(&case);
                assert_eq!(part.0, Role::RadioButton, "{case}");
                assert_eq!(part.2, mode == lit_view, "{case}");
            }
            let pane = found.iter().find(|(_, n, ..)| *n == pane_name);
            let pane = pane.expect(&case);
            assert_eq!(pane.0, Role::Button, "{case}");
            assert_eq!(pane.2, pane_lit, "{case}");
            // A click: the pointer comes, presses and lets go.
            let at = pane.3.center();
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            frame(&ctx, vec![egui::Event::PointerMoved(at)], view, open);
            frame(&ctx, vec![button(true)], view, open);
            let (clicked, ..) = frame(&ctx, vec![button(false)], view, open);
            assert_eq!(clicked, Some(LayoutClick::Pane), "{case}");
        }
    }

    /// From the reading start: Grid, List, then the pane's button. In Arabic
    /// List's icon and the pane's are mirrored, by their texture's
    /// coordinates; Grid's reads the same both ways.
    fn check_layout_icons() {
        let ctx = context();
        // The icons load in the first frame.
        frame(&ctx, Vec::new(), ViewMode::Grid, false);
        let (_, _, shapes) = frame(&ctx, Vec::new(), ViewMode::Grid, false);
        let mut icons: Vec<(f32, bool)> = shapes
            .iter()
            .filter_map(|shape| match shape {
                egui::Shape::Mesh(mesh) if mesh.texture_id != egui::TextureId::default() => {
                    // The texture's side at the icon's left edge: its right
                    // side when mirrored.
                    let left = mesh
                        .vertices
                        .iter()
                        .min_by(|a, b| a.pos.x.total_cmp(&b.pos.x))
                        .expect("a corner");
                    Some((mesh.calc_bounds().center().x, left.uv.x > 0.5))
                }
                _ => None,
            })
            .collect();
        assert_eq!(icons.len(), 3, "{icons:?}");
        icons.sort_by(|a, b| a.0.total_cmp(&b.0));
        let rtl = i18n::rtl();
        // In reading order: Grid, List, the pane's button.
        if rtl {
            icons.reverse();
        }
        let mirrored: Vec<bool> = icons.iter().map(|(_, mirrored)| *mirrored).collect();
        assert_eq!(mirrored, [false, rtl, rtl], "{icons:?}");
    }

    crate::test_ui::arabic_test_pair!(
        the_layout_icons_are_drawn_as_they_are,
        the_layout_icons_are_mirrored_right_to_left,
        the_layout_icons_are_mirrored_in_arabic,
        check_layout_icons
    );
}
