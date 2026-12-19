use std::{
    fs,
    path::{Path, PathBuf},
};

use eframe::egui;

use crate::{song, ui::app::MurcottApp};

pub fn folder_error(path: &Path) -> Option<String> {
    fs::read_dir(path)
        .and_then(|_| tempfile::tempfile_in(path))
        .err()
        .map(|err| format!("Cannot read or write {}: {err}", path.display()))
}

fn choose_folder(current: Option<&Path>, error: &mut Option<String>) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new();
    if let Some(path) = current.filter(|path| path.is_dir()) {
        dialog = dialog.set_directory(path);
    }
    let folder = dialog.pick_folder()?;
    *error = folder_error(&folder);
    error.is_none().then_some(folder)
}

pub fn choose_music_folder(app: &mut MurcottApp) {
    if let Some(folder) = choose_folder(app.songs_path.as_deref(), &mut app.folder_error) {
        app.songs = song::get_songs(&folder, &app.imports);
        app.songs_path = Some(folder);
        app.library_changed();
    }
}

pub fn build(app: &mut MurcottApp, ui: &egui::Ui) {
    let mut open = app.show_settings;
    egui::Window::new("Settings")
        .open(&mut open)
        .show(ui, |ui| {
            ui.strong("Shared music folder");
            if let Some(path) = &app.songs_path {
                ui.label(path.display().to_string());
            }
            if ui.button("Change music folder...").clicked() {
                choose_music_folder(app);
            }

            ui.separator();
            ui.strong("Download folder");
            let destination = app.download_path.as_deref().or(app.songs_path.as_deref());
            if let Some(path) = destination {
                ui.label(path.display().to_string());
            }
            if ui.button("Change download folder...").clicked()
                && let Some(folder) = choose_folder(destination, &mut app.folder_error)
            {
                app.download_path = Some(folder);
            }
            if app.download_path.is_some() {
                ui.label("Downloaded tracks are also shared in your library.");
                if ui.button("Use music folder").clicked() {
                    app.download_path = None;
                    app.folder_error = None;
                }
            }
            if let Some(error) = &app.folder_error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
        });
    app.show_settings = open;
}
