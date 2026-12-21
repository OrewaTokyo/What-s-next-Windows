#![windows_subsystem = "windows"]
mod anilist;
mod planned;

use eframe::egui::{self, Color32};
use std::{fs, path::PathBuf, sync::mpsc, thread};

enum Msg {
    Loaded(String, Result<(String, Vec<anilist::Entry>), String>),
    Saved(Result<anilist::Entry, String>),
    Found(Result<Vec<anilist::Media>, String>),
    Added(Result<i64, String>),
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Tab { #[default] Pick, Anime, Manga, Discover, Schedule, Calendar, Alerts, Profile, Stats, Taste, Sync, Settings }

#[derive(Default)]
struct App {
    tab: Tab,
    filter: String,
    search: String,
    editor: Option<(anilist::Entry, anilist::Entry)>,
    query: String,
    manga_search: bool,
    found: Vec<anilist::Media>,
    added: Vec<i64>,
    token: String,
    paste: String,
    user: String,
    items: Vec<anilist::Entry>,
    busy: Option<mpsc::Receiver<Msg>>,
    time: i64,
    anime: bool,
    manga: bool,
    adult: bool,
    skipped: Vec<i64>,
    current: Option<anilist::Pick>,
    message: String,
}

fn user_file() -> PathBuf {
    PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("WhatNext").join("user.txt")
}

// The token is kept in Windows Credential Manager, not in a plain file
fn vault() -> keyring::Result<keyring::Entry> {
    keyring::Entry::new("WhatNext", "anilist")
}

impl App {
    fn run(&mut self, ctx: &egui::Context, job: impl FnOnce() -> Msg + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        self.busy = Some(rx);
        thread::spawn(move || {
            let _ = tx.send(job());
            ctx.request_repaint();
        });
    }

    fn load(&mut self, ctx: &egui::Context, token: String) {
        let user = self.user.trim().to_string();
        self.current = None;
        self.items.clear();
        self.message = "Loading your list…".into();
        self.run(ctx, move || {
            let result = anilist::load(&user, &token);
            Msg::Loaded(token, result)
        });
    }

    fn receive(&mut self) {
        let Some(msg) = self.busy.as_ref().and_then(|rx| rx.try_recv().ok()) else { return };
        self.busy = None;
        match msg {
            Msg::Loaded(token, Ok((name, items))) => {
                self.message = format!("{} titles loaded.", items.len());
                if !token.is_empty() {
                    if vault().and_then(|v| v.set_secret(token.as_bytes())).is_err() {
                        self.message = "Logged in, but Windows could not save the login.".into();
                    }
                    self.paste.clear();
                } else {
                    let file = user_file();
                    if let Some(dir) = file.parent() {
                        let _ = fs::create_dir_all(dir);
                    }
                    let _ = fs::write(file, &name);
                }
                self.token = token;
                self.user = name;
                self.items = items;
                self.items.sort_by_key(|e| e.title.to_lowercase());
                self.skipped.clear();
            }
            Msg::Saved(Ok(entry)) => {
                let one = std::slice::from_ref(&entry);
                if self.current.as_ref().is_some_and(|p| p.entry.id == entry.id) {
                    self.current = anilist::pick(one, self.time, true, true, true, &[]);
                }
                self.message = format!("Saved: {} is at {}.", entry.title, entry.progress);
                if let Some(old) = self.items.iter_mut().find(|e| e.id == entry.id) {
                    *old = entry;
                }
            }
            Msg::Found(Ok(list)) => {
                self.message = format!("{} results.", list.len());
                self.found = list;
            }
            Msg::Added(Ok(id)) => {
                self.added.push(id);
                self.message = "Added to Planning. Press F5 to refresh your lists.".into();
            }
            Msg::Loaded(_, Err(e)) | Msg::Saved(Err(e)) | Msg::Found(Err(e)) | Msg::Added(Err(e)) => self.message = e,
        }
    }

    fn pick(&mut self) {
        let find = |s: &[i64]| anilist::pick(&self.items, self.time, self.anime, self.manga, self.adult, s);
        let mut found = find(&self.skipped);
        if found.is_none() {
            self.skipped.clear();
            found = find(&self.skipped);
        }
        self.message = if found.is_none() { "Nothing fits. Try more time or other filters.".into() } else { String::new() };
        self.current = found;
    }

    fn save(&mut self, ctx: &egui::Context, entry: anilist::Entry) {
        let token = self.token.clone();
        self.message = "Saving…".into();
        self.run(ctx, move || Msg::Saved(anilist::add_one(&entry, &token)));
    }

    fn pick_tab(&mut self, ui: &mut egui::Ui) -> Option<anilist::Entry> {
        let can_save = !self.token.is_empty() && self.busy.is_none();
        let (mut another, mut done) = (false, None);
        card(ui, |ui| {
            ui.label("How much time do you have?");
            ui.add(egui::Slider::new(&mut self.time, 10..=240).suffix(" min"));
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.anime, "Anime");
                ui.checkbox(&mut self.manga, "Manga");
                ui.checkbox(&mut self.adult, "18+");
            });
            let button = egui::Button::new(egui::RichText::new("Pick").strong().color(ACCENT_INK))
                .fill(ACCENT)
                .min_size(egui::vec2(ui.available_width(), 38.0));
            if ui.add_enabled(!self.items.is_empty(), button).clicked() {
                self.pick();
            }
        });
        if self.items.is_empty() {
            ui.label("Load your list in Profile first.");
        }
        if let Some(p) = &self.current {
            row(ui, &p.entry.cover, |ui| {
                ui.heading(&p.entry.title);
                ui.label(&p.action);
                ui.hyperlink_to("Open on AniList", &p.entry.url);
                ui.horizontal(|ui| {
                    if ui.add_enabled(can_save, egui::Button::new("Mark next done")).clicked() {
                        done = Some(p.entry.clone());
                    }
                    another = ui.button("Another one").clicked();
                });
            });
        }
        if another {
            if let Some(p) = &self.current {
                self.skipped.push(p.entry.id);
            }
            self.pick();
        }
        done
    }

    fn list_tab(&mut self, ui: &mut egui::Ui, anime: bool) -> Option<anilist::Entry> {
        let can_save = !self.token.is_empty() && self.busy.is_none();
        let doing = if anime { "Watching" } else { "Reading" };
        ui.horizontal_wrapped(|ui| {
            for (value, label) in [("CURRENT", doing), ("PLANNING", "Planning"), ("REPEATING", "Repeating"), ("COMPLETED", "Completed"), ("PAUSED", "Paused"), ("DROPPED", "Dropped")] {
                ui.selectable_value(&mut self.filter, value.to_string(), label);
            }
        });
        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search your list").desired_width(f32::INFINITY));
        let search = self.search.to_lowercase();
        let (mut done, mut edit) = (None, None);
        for e in self.items.iter().filter(|e| e.anime == anime && e.status == self.filter && e.title.to_lowercase().contains(&search)) {
            row(ui, &e.cover, |ui| {
                ui.hyperlink_to(egui::RichText::new(&e.title).strong(), &e.url);
                ui.horizontal(|ui| {
                    let total = e.total.map_or("?".to_string(), |t| t.to_string());
                    ui.colored_label(MUTED, format!("{} / {total}", e.progress));
                    if ui.add_enabled(can_save && e.can_add(), egui::Button::new("+1")).clicked() {
                        done = Some(e.clone());
                    }
                    if ui.add_enabled(can_save, egui::Button::new("Edit")).clicked() {
                        edit = Some((e.clone(), e.clone()));
                    }
                });
            });
        }
        if edit.is_some() {
            self.editor = edit;
        }
        done
    }

    fn discover_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let idle = self.busy.is_none();
        let mut request = None;
        ui.horizontal_wrapped(|ui| {
            let field = ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Search AniList"));
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.checkbox(&mut self.manga_search, "Manga");
            if (ui.add_enabled(idle, egui::Button::new("Search")).clicked() || enter) && idle {
                request = Some((self.query.trim().to_string(), false));
            }
            if ui.add_enabled(idle, egui::Button::new("Trending")).clicked() {
                request = Some((String::new(), false));
            }
            if ui.add_enabled(idle, egui::Button::new("This season")).clicked() {
                request = Some((String::new(), true));
            }
        });
        let mut add = None;
        for m in &self.found {
            let listed = self.added.contains(&m.id) || self.items.iter().any(|e| e.id == m.id);
            row(ui, &m.cover, |ui| {
                ui.hyperlink_to(egui::RichText::new(&m.title).strong(), &m.url);
                ui.colored_label(MUTED, &m.info);
                if listed {
                    ui.label("On your list");
                } else if ui.add_enabled(idle && !self.token.is_empty(), egui::Button::new("Add to Planning")).clicked() {
                    add = Some(m.id);
                }
            });
        }
        if let Some((search, seasonal)) = request {
            let anime = !self.manga_search;
            self.message = "Searching…".into();
            self.run(ctx, move || Msg::Found(anilist::browse(&search, anime, seasonal)));
        }
        if let Some(id) = add {
            let token = self.token.clone();
            self.run(ctx, move || Msg::Added(anilist::add_planning(id, &token)));
        }
    }

    fn edit_window(&mut self, ctx: &egui::Context) {
        let Some((old, mut new)) = self.editor.take() else { return };
        let (mut open, mut submit) = (true, false);
        let idle = self.busy.is_none();
        egui::Window::new("Edit entry").open(&mut open).collapsible(false).show(ctx, |ui| {
            ui.strong(&new.title);
            egui::ComboBox::from_label("Status").selected_text(new.status.clone()).show_ui(ui, |ui| {
                for s in ["CURRENT", "PLANNING", "REPEATING", "COMPLETED", "PAUSED", "DROPPED"] {
                    ui.selectable_value(&mut new.status, s.to_string(), s);
                }
            });
            let max = new.total.unwrap_or(100_000);
            ui.add(egui::DragValue::new(&mut new.progress).range(0..=max).prefix("Progress: "));
            ui.add(egui::DragValue::new(&mut new.my_score).range(0..=100).prefix("Score: ").suffix(" / 100"));
            ui.add(egui::TextEdit::multiline(&mut new.notes).hint_text("Notes"));
            submit = ui.add_enabled(idle, egui::Button::new("Save")).clicked();
        });
        if submit {
            let token = self.token.clone();
            self.message = "Saving…".into();
            self.run(ctx, move || Msg::Saved(anilist::update(&old, new, &token)));
        } else if open {
            self.editor = Some((old, new));
        }
    }

    fn schedule_tab(&self, ui: &mut egui::Ui) {
        let mut soon: Vec<_> = self.items.iter().filter(|e| e.active()).filter_map(|e| e.airs.map(|a| (a, e))).collect();
        soon.sort_by_key(|((_, seconds), _)| *seconds);
        if soon.is_empty() {
            ui.label("Nothing on your list is due to air.");
        }
        for ((episode, s), e) in soon {
            row(ui, &e.cover, |ui| {
                ui.hyperlink_to(egui::RichText::new(&e.title).strong(), &e.url);
                ui.colored_label(MUTED, format!("Episode {episode} · in {}d {}h {}m", s / 86400, s % 86400 / 3600, s % 3600 / 60));
            });
        }
    }

    fn profile_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let idle = self.busy.is_none();
        card(ui, |ui| {
            if self.token.is_empty() {
                ui.add(egui::TextEdit::singleline(&mut self.user).hint_text("AniList username"));
                if ui.add_enabled(idle && !self.user.trim().is_empty(), egui::Button::new("Load public list")).clicked() {
                    self.load(ctx, String::new());
                }
                ui.separator();
                if ui.button("1. Open AniList login").clicked() {
                    ctx.output_mut(|o| o.open_url = Some(egui::OpenUrl::new_tab(anilist::LOGIN_URL)));
                }
                ui.add(egui::TextEdit::singleline(&mut self.paste).password(true).hint_text("2. Paste the token here"));
                let token: String = self.paste.split_whitespace().collect();
                if ui.add_enabled(idle && !token.is_empty(), egui::Button::new("3. Log in")).clicked() {
                    self.load(ctx, token);
                }
            } else {
                ui.heading(&self.user);
                ui.horizontal(|ui| {
                    if ui.add_enabled(idle, egui::Button::new("Refresh")).clicked() {
                        self.load(ctx, self.token.clone());
                    }
                    if ui.add_enabled(idle, egui::Button::new("Log out")).clicked() {
                        let _ = vault().and_then(|v| v.delete_credential());
                        self.token.clear();
                        self.items.clear();
                        self.current = None;
                        self.message.clear();
                    }
                });
            }
        });
        for (anime, name, unit) in [(true, "Anime", "episodes"), (false, "Manga", "chapters")] {
            let mine = || self.items.iter().filter(move |e| e.anime == anime);
            let completed = mine().filter(|e| e.status == "COMPLETED").count();
            let progress: i64 = mine().map(|e| e.progress).sum();
            card(ui, |ui| {
                ui.strong(name);
                ui.label(format!("{} titles · {completed} completed · {progress} {unit}", mine().count()));
            });
        }
    }
}

// Covers load only when scrolled into view
fn row(ui: &mut egui::Ui, url: &str, add: impl FnOnce(&mut egui::Ui)) {
    card(ui, |ui| {
        ui.horizontal_top(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(56.0, 80.0), egui::Sense::hover());
            if ui.is_rect_visible(rect) && !url.is_empty() {
                egui::Image::new(url.to_string()).rounding(8.0).paint_at(ui, rect);
            }
            ui.vertical(add);
        });
    });
}

// A glass pane: faint white fill, thin edge and a highlight along the top
fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let pane = egui::Frame::none().fill(GLASS).stroke(egui::Stroke::new(1.0, EDGE)).rounding(12.0).inner_margin(16.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui);
    });
    let rect = pane.response.rect;
    ui.painter().hline(rect.x_range().shrink(12.0), rect.top() + 1.0, egui::Stroke::new(1.0, EDGE));
    ui.add_space(6.0);
}

const BG: Color32 = Color32::from_rgb(0x0A, 0x0E, 0x18);
const WINDOW: Color32 = Color32::from_rgb(0x16, 0x1C, 0x2B);
const INK: Color32 = Color32::from_rgb(0xEE, 0xF2, 0xF8);
const MUTED: Color32 = Color32::from_rgb(0x9A, 0xA8, 0xBF);
const GLASS: Color32 = Color32::from_rgba_premultiplied(14, 15, 17, 14);
const CHIP: Color32 = Color32::from_rgba_premultiplied(22, 23, 26, 22);
const EDGE: Color32 = Color32::from_rgba_premultiplied(30, 32, 36, 30);
const ACCENT: Color32 = Color32::from_rgb(0x9C, 0xCB, 0xFF);
const ACCENT_INK: Color32 = Color32::from_rgb(0x08, 0x14, 0x26);

// Soft colored light behind the glass panes
fn backdrop(ctx: &egui::Context) {
    let painter = ctx.layer_painter(egui::LayerId::background());
    let r = ctx.screen_rect();
    painter.rect_filled(r, 0.0, BG);
    for (center, radius, color) in [
        (r.left_top(), 0.75, Color32::from_rgba_unmultiplied(64, 110, 220, 110)),
        (r.right_center(), 0.6, Color32::from_rgba_unmultiplied(130, 80, 200, 80)),
        (r.center_bottom(), 0.55, Color32::from_rgba_unmultiplied(30, 150, 170, 70)),
    ] {
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(center, color);
        for i in 0..=48u32 {
            let angle = i as f32 / 48.0 * std::f32::consts::TAU;
            mesh.colored_vertex(center + egui::vec2(angle.cos(), angle.sin()) * r.width() * radius, Color32::TRANSPARENT);
            if i > 0 {
                mesh.add_triangle(0, i, i + 1);
            }
        }
        painter.add(egui::Shape::mesh(mesh));
    }
}

fn theme(ctx: &egui::Context) {
    // Use the Windows system font
    if let Ok(bytes) = fs::read("C:\\Windows\\Fonts\\segoeui.ttf") {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert("segoe".into(), egui::FontData::from_owned(bytes));
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "segoe".into());
        ctx.set_fonts(fonts);
    }
    let mut v = egui::Visuals::dark();
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = WINDOW;
    v.window_stroke.color = EDGE;
    v.extreme_bg_color = CHIP;
    v.hyperlink_color = ACCENT;
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(0x9C, 0xCB, 0xFF, 55);
    v.selection.stroke.color = ACCENT;
    v.widgets.noninteractive.bg_stroke.color = EDGE;
    let w = &mut v.widgets;
    for state in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active] {
        state.fg_stroke.color = INK;
        state.rounding = 8.0.into();
    }
    w.inactive.bg_fill = CHIP;
    w.inactive.weak_bg_fill = CHIP;
    w.hovered.weak_bg_fill = EDGE;
    ctx.set_visuals(v);
}

const NAV: &[(&str, &[(Tab, &str)])] = &[
    ("WATCH", &[(Tab::Pick, "Pick"), (Tab::Anime, "Anime"), (Tab::Manga, "Manga"), (Tab::Discover, "Discover")]),
    ("PLAN", &[(Tab::Schedule, "Schedule"), (Tab::Calendar, "Calendar"), (Tab::Alerts, "Notifications")]),
    ("YOU", &[(Tab::Profile, "Profile"), (Tab::Stats, "Stats"), (Tab::Taste, "Taste report")]),
    ("APP", &[(Tab::Sync, "Triple Sync"), (Tab::Settings, "Settings")]),
];

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.receive();
        backdrop(ctx);
        // Windows shortcuts: Ctrl+1 to Ctrl+6 switch tabs, F5 refreshes
        use egui::Key::{F5, Num1, Num2, Num3, Num4, Num5, Num6};
        for (key, tab) in [(Num1, Tab::Pick), (Num2, Tab::Anime), (Num3, Tab::Manga), (Num4, Tab::Discover), (Num5, Tab::Schedule), (Num6, Tab::Profile)] {
            if ctx.input(|i| i.modifiers.command && i.key_pressed(key)) {
                self.tab = tab;
            }
        }
        if ctx.input(|i| i.key_pressed(F5)) && self.busy.is_none() && !self.user.is_empty() {
            self.load(ctx, self.token.clone());
        }
        // The phone's bottom tabs become a sidebar on Windows
        egui::SidePanel::left("nav").exact_width(150.0).resizable(false).frame(egui::Frame::none().fill(GLASS).inner_margin(10.0)).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading("What Next?");
                for (group, tabs) in NAV {
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(*group).small().color(MUTED));
                    for &(tab, name) in *tabs {
                        if ui.add_sized([ui.available_width(), 28.0], egui::SelectableLabel::new(self.tab == tab, name)).clicked() {
                            self.tab = tab;
                        }
                    }
                }
            });
        });
        egui::TopBottomPanel::bottom("status").frame(egui::Frame::none().inner_margin(8.0)).show(ctx, |ui| ui.label(&self.message));
        egui::CentralPanel::default().frame(egui::Frame::none().inner_margin(16.0)).show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt(self.tab as u8).show(ui, |ui| {
                // one centred column, so pages don't stretch across wide screens
                let width = ui.available_width().min(720.0);
                ui.horizontal_top(|ui| {
                    ui.add_space((ui.available_width() - width) / 2.0);
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        if let Some(&(_, name)) = NAV.iter().flat_map(|(_, tabs)| tabs.iter()).find(|(t, _)| *t == self.tab) {
                            ui.heading(name);
                        }
                        let done = match self.tab {
                            Tab::Pick => self.pick_tab(ui),
                            Tab::Anime => self.list_tab(ui, true),
                            Tab::Manga => self.list_tab(ui, false),
                            Tab::Discover => { self.discover_tab(ui, ctx); None }
                            Tab::Schedule => { self.schedule_tab(ui); None }
                            Tab::Profile => { self.profile_tab(ui, ctx); None }
                            _ => None,
                        };
                        if let Some(entry) = done {
                            self.save(ctx, entry);
                        }
                        planned::show(ui, self.tab);
                    });
                });
            });
        });
        self.edit_window(ctx);
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([860.0, 620.0])
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../installer/icon.png")).expect("icon")),
        ..Default::default()
    };
    eframe::run_native("What Next?", options, Box::new(|cc| {
        cc.egui_ctx.set_zoom_factor(1.1);
        theme(&cc.egui_ctx);
        egui_extras::install_image_loaders(&cc.egui_ctx);
        let mut app = App { time: 45, anime: true, manga: true, ..Default::default() };
        app.filter = "CURRENT".into();
        app.user = fs::read_to_string(user_file()).unwrap_or_default();
        let saved = vault().and_then(|v| v.get_secret()).ok().and_then(|b| String::from_utf8(b).ok());
        if let Some(token) = saved {
            app.token = token.clone();
            app.load(&cc.egui_ctx, token);
        } else if !app.user.is_empty() {
            app.load(&cc.egui_ctx, String::new());
        }
        if app.user.is_empty() && app.token.is_empty() {
            app.tab = Tab::Profile;
        }
        Ok(Box::new(app))
    }))
}
