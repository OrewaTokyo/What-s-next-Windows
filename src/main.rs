#![windows_subsystem = "windows"]
mod anilist;

use eframe::egui;
use std::{fs, path::PathBuf, sync::mpsc, thread};

#[derive(Default)]
struct App {
    user: String,
    items: Vec<anilist::Entry>,
    loading: Option<mpsc::Receiver<Result<Vec<anilist::Entry>, String>>>,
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

impl App {
    fn load(&mut self, ctx: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        let (user, ctx) = (self.user.trim().to_string(), ctx.clone());
        let file = user_file();
        if let Some(dir) = file.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = fs::write(file, &user);
        self.loading = Some(rx);
        self.current = None;
        self.items.clear();
        self.message = "Loading your list…".into();
        thread::spawn(move || {
            let _ = tx.send(anilist::load(&user));
            ctx.request_repaint();
        });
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
        if let Some(result) = self.loading.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.loading = None;
            match result {
                Ok(items) => {
                    self.message = format!("{} titles loaded.", items.len());
                    self.items = items;
                    self.skipped.clear();
                }
                Err(e) => self.message = e,
            }
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("What Next?");
            ui.horizontal(|ui| {
                let field = ui.add(egui::TextEdit::singleline(&mut self.user).hint_text("AniList username"));
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let ready = self.loading.is_none() && !self.user.trim().is_empty();
                if (ui.add_enabled(ready, egui::Button::new("Load")).clicked() || enter) && ready {
                    self.load(ctx);
                }
            });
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
            if let Some(p) = &self.current {
                ui.group(|ui| {
                    ui.heading(&p.entry.title);
                    ui.label(&p.action);
                    ui.hyperlink_to("Open on AniList", &p.entry.url);
                    another = ui.button("Another one").clicked();
                });
            }
            if another {
                if let Some(p) = &self.current {
                    self.skipped.push(p.entry.id);
                }
                self.pick();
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
        if !app.user.is_empty() {
            app.load(&cc.egui_ctx);
        }
        Ok(Box::new(app))
    }))
}
