#![windows_subsystem = "windows"]
mod anilist;

use eframe::egui;
use std::{fs, path::PathBuf, sync::mpsc, thread};

enum Msg {
    Loaded(String, Result<(String, Vec<anilist::Entry>), String>),
    Saved(Result<anilist::Entry, String>),
}

#[derive(Default)]
struct App {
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
                self.skipped.clear();
            }
            Msg::Saved(Ok(entry)) => {
                let one = std::slice::from_ref(&entry);
                self.current = anilist::pick(one, self.time, true, true, true, &[]);
                self.message = format!("Saved: {} is at {}.", entry.title, entry.progress);
                if let Some(old) = self.items.iter_mut().find(|e| e.id == entry.id) {
                    *old = entry;
                }
            }
            Msg::Loaded(_, Err(e)) | Msg::Saved(Err(e)) => self.message = e,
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
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.receive();
        let idle = self.busy.is_none();
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("What Next?");
            if self.token.is_empty() {
                ui.horizontal(|ui| {
                    let field = ui.add(egui::TextEdit::singleline(&mut self.user).hint_text("AniList username"));
                    let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let ready = idle && !self.user.trim().is_empty();
                    if (ui.add_enabled(ready, egui::Button::new("Load")).clicked() || enter) && ready {
                        self.load(ctx, String::new());
                    }
                });
                ui.collapsing("Log in to save progress", |ui| {
                    if ui.button("1. Open AniList login").clicked() {
                        ctx.output_mut(|o| o.open_url = Some(egui::OpenUrl::new_tab(anilist::LOGIN_URL)));
                    }
                    ui.add(egui::TextEdit::singleline(&mut self.paste).password(true).hint_text("2. Paste the token here"));
                    let token: String = self.paste.split_whitespace().collect();
                    if ui.add_enabled(idle && !token.is_empty(), egui::Button::new("3. Log in")).clicked() {
                        self.load(ctx, token);
                    }
                });
            } else {
                ui.horizontal(|ui| {
                    ui.label(format!("Logged in as {}", self.user));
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
            ui.separator();
            ui.label("How much time do you have?");
            ui.add(egui::Slider::new(&mut self.time, 10..=240).suffix(" min"));
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.anime, "Anime");
                ui.checkbox(&mut self.manga, "Manga");
                ui.checkbox(&mut self.adult, "18+");
            });
            let size = egui::vec2(ui.available_width(), 36.0);
            if ui.add_enabled(!self.items.is_empty(), egui::Button::new("Pick").min_size(size)).clicked() {
                self.pick();
            }
            ui.add_space(12.0);
            let mut another = false;
            let mut done = None;
            let logged_in = !self.token.is_empty();
            if let Some(p) = &self.current {
                ui.group(|ui| {
                    ui.heading(&p.entry.title);
                    ui.label(&p.action);
                    ui.hyperlink_to("Open on AniList", &p.entry.url);
                    let unit = if p.entry.anime { "episode" } else { "chapter" };
                    let label = format!("Mark {unit} {} done", p.entry.progress + 1);
                    if logged_in && ui.add_enabled(idle, egui::Button::new(label)).clicked() {
                        done = Some(p.entry.clone());
                    }
                    another = ui.button("Another one").clicked();
                });
            }
            if another {
                if let Some(p) = &self.current {
                    self.skipped.push(p.entry.id);
                }
                self.pick();
            }
            if let Some(entry) = done {
                let token = self.token.clone();
                self.message = "Saving…".into();
                self.run(ctx, move || Msg::Saved(anilist::add_one(&entry, &token)));
            }
            ui.label(&self.message);
        });
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([420.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native("What Next?", options, Box::new(|cc| {
        cc.egui_ctx.set_zoom_factor(1.2);
        let mut app = App { time: 45, anime: true, manga: true, ..Default::default() };
        app.user = fs::read_to_string(user_file()).unwrap_or_default();
        let saved = vault().and_then(|v| v.get_secret()).ok().and_then(|b| String::from_utf8(b).ok());
        if let Some(token) = saved {
            app.token = token.clone();
            app.load(&cc.egui_ctx, token);
        } else if !app.user.is_empty() {
            app.load(&cc.egui_ctx, String::new());
        }
        Ok(Box::new(app))
    }))
}
