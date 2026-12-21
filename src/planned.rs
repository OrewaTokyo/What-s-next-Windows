// Placeholders for Android features that are not ported yet. Delete each line once its feature works.
use crate::{card, Tab, MUTED};
use eframe::egui;

fn items(tab: Tab) -> &'static [(&'static str, &'static str)] {
    match tab {
        Tab::Pick => &[("Surprise me", "A random title that fits your time"), ("Build a lineup", "Several titles that fill your time"), ("Something new for my taste", "A title that isn't on your list"), ("Pick for two", "Something to share with a friend"), ("Pick Memory", "Great pick, Not for me and Not today")],
        Tab::Anime | Tab::Manga => &[("Sorting, dates and custom lists", "More control over your lists"), ("Offline queue", "Changes are saved and sent later"), ("Where to watch / read", "Streaming and reading links")],
        Tab::Discover => &[("Relation map", "How a franchise connects"), ("Watch / read order", "Where to start or continue"), ("For my taste", "Season ranked by your taste"), ("Because you loved…", "Recommendations on each title")],
        Tab::Schedule => &[("Your time zone view", "Air times by day and hour")],
        Tab::Calendar => &[("Calendar", "Episodes by month")],
        Tab::Alerts => &[("Release reminders", "Windows toasts before an episode airs"), ("AniList notifications", "Episodes, sequels and likes"), ("Tray icon", "Replaces the Android home screen widgets")],
        Tab::Profile => &[("Backlog planner", "When you would finish your plan list"), ("Stalled titles", "Keep watching, pause or drop"), ("Year in review", "Your year, with a picture to share")],
        Tab::Stats => &[("Profile and stats", "AniList statistics and favourites")],
        Tab::Taste => &[("Taste report", "Archetype, personality and vibe"), ("Compare with a friend", "Match percentage and shared themes"), ("Taste over the years", "How your themes have changed")],
        Tab::Sync => &[("AniList Triple Sync", "Copy a list to a second AniList and MyAnimeList"), ("Sync reminder", "Tells you when a sync is due")],
        Tab::Settings => &[("Themes", "Change the look"), ("PIN lock", "Protect the app"), ("Backup and restore", "Settings locked with a passphrase"), ("About", "Version and links")],
    }
}

pub fn show(ui: &mut egui::Ui, tab: Tab) {
    ui.add_space(10.0);
    ui.colored_label(MUTED, "COMING SOON");
    for (name, about) in items(tab) {
        card(ui, |ui| {
            ui.strong(*name);
            ui.colored_label(MUTED, *about);
        });
    }
}
