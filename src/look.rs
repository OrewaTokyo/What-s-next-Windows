// Theme tokens and the redesigned screens
use crate::{anilist::Entry, card, row};
use eframe::egui::{self, pos2, vec2, Color32, Stroke};
use std::{fs, sync::atomic::{AtomicUsize, Ordering::Relaxed}};

pub struct Theme {
    pub name: &'static str,
    pub bg: Color32, pub card: Color32, pub ink: Color32, pub muted: Color32, pub line: Color32,
    pub chip: Color32, pub accent: Color32, pub accent2: Color32, pub accent_ink: Color32,
    pattern: u8,
}

const fn hex(v: u32) -> Color32 { Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8) }

macro_rules! theme {
    ($n:literal, $p:literal, $($f:ident $v:literal),*) => { Theme { name: $n, pattern: $p, $($f: hex($v)),* } };
}

pub static THEMES: [Theme; 7] = [
    theme!("One Piece", 0, bg 0x050B1A, card 0x0E1830, ink 0xF5F1E6, muted 0x9FB0CC, line 0x1F2E50, chip 0x16233F, accent 0xF5C542, accent2 0xE8503A, accent_ink 0x1B1400),
    theme!("Zoro", 1, bg 0x070D0A, card 0x0F1A14, ink 0xEAF5EE, muted 0xA3BCAD, line 0x1D3328, chip 0x15241C, accent 0x6FE08B, accent2 0xC9D3D1, accent_ink 0x02140A),
    theme!("Wano", 2, bg 0x0C1024, card 0x151B3A, ink 0xF7EFE6, muted 0xB3B6D6, line 0x252E5E, chip 0x1D2548, accent 0xF25C54, accent2 0xE9B64A, accent_ink 0x1C0605),
    theme!("Conan", 3, bg 0x080C18, card 0x111A30, ink 0xEEF3FF, muted 0x9FB0D6, line 0x1E2C52, chip 0x17223E, accent 0x5B9BFF, accent2 0xFF4D5E, accent_ink 0x02122B),
    theme!("Dragon Ball", 4, bg 0x050A1E, card 0x0F1838, ink 0xFFF8E5, muted 0xA9B4D6, line 0x22305C, chip 0x17214A, accent 0xFF9F1C, accent2 0xFFE04A, accent_ink 0x1A0E00),
    theme!("Bleach", 1, bg 0x050505, card 0x121212, ink 0xF5F2EA, muted 0xA9A59B, line 0x2A2A2A, chip 0x1C1C1C, accent 0xF5F2EA, accent2 0xFF6A13, accent_ink 0x140700),
    theme!("Sakura", 4, bg 0x120B1F, card 0x1C1230, ink 0xF6EEFF, muted 0xBBA8D6, line 0x33224F, chip 0x271A40, accent 0xC58BFF, accent2 0xFF8AC4, accent_ink 0x1A0630),
];

static CURRENT: AtomicUsize = AtomicUsize::new(0);
pub fn current() -> usize { CURRENT.load(Relaxed) }
pub fn t() -> &'static Theme { &THEMES[current()] }

fn file() -> std::path::PathBuf { crate::user_file().with_file_name("theme.txt") }

pub fn init(ctx: &egui::Context) {
    if let Ok(bytes) = fs::read("C:\\Windows\\Fonts\\segoeui.ttf") {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert("segoe".into(), egui::FontData::from_owned(bytes));
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "segoe".into());
        ctx.set_fonts(fonts);
    }
    let saved = fs::read_to_string(file()).ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    set(ctx, saved);
}

pub fn set(ctx: &egui::Context, index: usize) {
    CURRENT.store(index % THEMES.len(), Relaxed);
    if let Some(dir) = file().parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(file(), current().to_string());
    let c = t();
    let mut v = egui::Visuals::dark();
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = c.card;
    v.extreme_bg_color = c.chip;
    v.hyperlink_color = c.accent;
    v.selection.bg_fill = c.accent.gamma_multiply(0.3);
    v.selection.stroke.color = c.accent;
    v.widgets.noninteractive.bg_stroke.color = c.line;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, c.accent);
    let w = &mut v.widgets;
    for state in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active] {
        state.fg_stroke.color = c.ink;
        state.rounding = 10.0.into();
    }
    w.inactive.bg_fill = c.chip;
    w.inactive.weak_bg_fill = c.chip;
    w.hovered.weak_bg_fill = c.line;
    ctx.set_visuals(v);
}

pub fn backdrop(ctx: &egui::Context) {
    let p = ctx.layer_painter(egui::LayerId::background());
    let r = ctx.screen_rect();
    p.rect_filled(r, 0.0, t().bg);
    let s = Stroke::new(1.0, t().accent.gamma_multiply(0.07));
    let line = |a, b| { p.line_segment([a, b], s); };
    let (w, h) = (r.width() as i32, r.height() as i32);
    match t().pattern {
        // waves
        0 => for y in (20..h).step_by(44) {
            for x in (0..w).step_by(12) {
                let wave = |x: i32| pos2(x as f32, y as f32 + (x as f32 / 24.0).sin() * 7.0);
                line(wave(x), wave(x + 12));
            }
        },
        // katana slashes, and a lattice for Wano
        1 | 2 => for x in (-h..w + h).step_by(70) {
            line(pos2(x as f32, r.bottom()), pos2((x + h) as f32, 0.0));
            if t().pattern == 2 {
                line(pos2(x as f32, 0.0), pos2((x + h) as f32, r.bottom()));
            }
        },
        // clue grid
        3 => {
            for x in (0..w).step_by(48) { line(pos2(x as f32, 0.0), pos2(x as f32, r.bottom())); }
            for y in (0..h).step_by(48) { line(pos2(0.0, y as f32), pos2(r.right(), y as f32)); }
        }
        // stars
        _ => for i in 0..140 {
            p.circle_filled(pos2((i * 397 % w.max(1)) as f32, (i * 211 % h.max(1)) as f32), 1.3, t().accent.gamma_multiply(0.25));
        },
    }
}

pub fn nav_item(ui: &mut egui::Ui, name: &str, on: bool) -> bool {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), egui::Sense::click());
    if on || response.hovered() {
        ui.painter().rect_filled(r, 8.0, t().chip);
    }
    if on {
        ui.painter().rect_filled(egui::Rect::from_min_size(r.min, vec2(4.0, r.height())), 2.0, t().accent);
    }
    let color = if on { t().ink } else { t().muted };
    ui.painter().text(r.left_center() + vec2(16.0, 0.0), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(14.0), color);
    response.clicked()
}

// Slanted gradient button: the one main action on a screen
pub fn grad_button(ui: &mut egui::Ui, text: &str, enabled: bool) -> bool {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), egui::Sense::click());
    let fade = if !enabled { 0.4 } else if response.hovered() { 1.0 } else { 0.9 };
    let (a, b) = (t().accent.gamma_multiply(fade), t().accent2.gamma_multiply(fade));
    let mut mesh = egui::Mesh::default();
    for (point, color) in [(r.left_top() + vec2(14.0, 0.0), a), (r.right_top(), b), (r.right_bottom() - vec2(14.0, 0.0), b), (r.left_bottom(), a)] {
        mesh.colored_vertex(point, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(egui::Shape::mesh(mesh));
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(17.0), t().accent_ink);
    enabled && response.clicked()
}

pub fn theme_picker(ui: &mut egui::Ui) {
    card(ui, |ui| {
        ui.colored_label(t().muted, "THEME");
        ui.horizontal_wrapped(|ui| {
            for (i, th) in THEMES.iter().enumerate() {
                let edge = if i == current() { th.accent } else { th.line };
                let button = egui::Button::new(egui::RichText::new(th.name).color(th.accent)).fill(th.bg).stroke(Stroke::new(1.5, edge));
                if ui.add(button).clicked() {
                    set(ui.ctx(), i);
                }
            }
        });
    });
}

const STATUSES: [(&str, &str, u32); 6] = [("CURRENT", "Watching / Reading", 0x6FD25B), ("REPEATING", "Repeating", 0x4FD1C5), ("PLANNING", "Planning", 0x1EA7FF), ("COMPLETED", "Completed", 0xB392F0), ("PAUSED", "Paused", 0xF0A64F), ("DROPPED", "Dropped", 0xEF5B6C)];

pub fn status_color(status: &str) -> Color32 {
    STATUSES.iter().find(|s| s.0 == status).map_or(t().muted, |s| hex(s.2))
}

fn bar(ui: &mut egui::Ui, fraction: f32, color: Color32) {
    let (mut r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), egui::Sense::hover());
    ui.painter().rect_filled(r, 3.0, t().line);
    r.set_width(r.width() * fraction.clamp(0.0, 1.0));
    ui.painter().rect_filled(r, 3.0, color);
}

fn countdown(s: i64) -> String { format!("{}d {}h {}m", s / 86400, s % 86400 / 3600, s % 3600 / 60) }

fn airing_card(ui: &mut egui::Ui, e: &Entry) {
    row(ui, &e.cover, |ui| {
        ui.hyperlink_to(egui::RichText::new(&e.title).strong(), &e.url);
        let Some((episode, seconds)) = e.airs else { return };
        let status = if e.status == "PLANNING" { "Planning" } else { "Watching" };
        ui.horizontal(|ui| {
            ui.colored_label(t().accent, format!("EP {episode}"));
            ui.colored_label(status_color(&e.status), status);
        });
        if let Some(total) = e.total {
            bar(ui, e.progress as f32 / total.max(1) as f32, status_color(&e.status));
        }
        ui.colored_label(if seconds < 10_800 { t().accent } else { t().muted }, countdown(seconds));
    });
}

pub fn schedule(ui: &mut egui::Ui, items: &[Entry], filter: &mut u8) {
    ui.horizontal(|ui| {
        for (i, name) in ["All", "Watching", "Planning"].iter().enumerate() {
            ui.selectable_value(filter, i as u8, *name);
        }
    });
    let mut soon: Vec<&Entry> = items.iter().filter(|e| e.airs.is_some() && e.active() && match *filter {
        1 => e.status != "PLANNING",
        2 => e.status == "PLANNING",
        _ => true,
    }).collect();
    soon.sort_by_key(|e| e.airs.map(|a| a.1));
    let Some(next) = soon.first() else {
        ui.label("Nothing on your list is due to air.");
        return;
    };
    ui.colored_label(t().accent, "AIRING NEXT");
    airing_card(ui, next);
    for (label, from, to) in [("NEXT 24 HOURS", 0, 86_400), ("IN 1–2 DAYS", 86_400, 172_800), ("THIS WEEK", 172_800, 604_800), ("LATER", 604_800, i64::MAX)] {
        let group: Vec<&Entry> = soon.iter().copied().filter(|e| e.airs.is_some_and(|(_, s)| s >= from && s < to)).collect();
        if group.is_empty() {
            continue;
        }
        ui.add_space(8.0);
        ui.colored_label(t().muted, format!("{label}  ({})", group.len()));
        ui.columns(2, |cols| {
            for (i, e) in group.iter().enumerate() {
                airing_card(&mut cols[i % 2], e);
            }
        });
    }
}

pub fn dashboard(ui: &mut egui::Ui, items: &[Entry]) {
    let count = |anime: bool, status: &str| items.iter().filter(|e| e.anime == anime && (status.is_empty() || e.status == status)).count();
    let progress = |anime: bool| items.iter().filter(|e| e.anime == anime).map(|e| e.progress).sum::<i64>();
    let stats = [("ANIME TITLES", count(true, "") as i64), ("EPISODES WATCHED", progress(true)), ("MANGA TITLES", count(false, "") as i64), ("CHAPTERS READ", progress(false))];
    ui.columns(4, |cols| {
        for (i, (label, value)) in stats.iter().enumerate() {
            card(&mut cols[i], |ui| {
                ui.label(egui::RichText::new(value.to_string()).size(28.0).strong().color(t().accent));
                ui.label(egui::RichText::new(*label).small().color(t().muted));
            });
        }
    });
    ui.columns(2, |cols| {
        for (i, (anime, name)) in [(true, "ANIME"), (false, "MANGA")].into_iter().enumerate() {
            card(&mut cols[i], |ui| {
                ui.strong(name);
                let total = count(anime, "").max(1) as f32;
                for (status, label, _) in STATUSES {
                    let n = count(anime, status);
                    ui.colored_label(status_color(status), format!("{label}  {n}"));
                    bar(ui, n as f32 / total, status_color(status));
                }
            });
        }
    });
}
