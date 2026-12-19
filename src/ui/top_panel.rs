use std::path::PathBuf;

use eframe::egui;

use crate::ui::app::{MurcottApp, View};

pub fn build(app: &mut MurcottApp, ui: &mut egui::Ui) {
    let mut files: Vec<PathBuf> = ui.input(|input| {
        input
            .raw
            .dropped_files
            .iter()
            .map(|file| file.path().to_owned())
            .collect()
    });
    egui::Panel::top("top_pannel")
        .resizable(false)
        .show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Add music...").clicked() {
                        ui.close();
                        if let Some(selected) = rfd::FileDialog::new().pick_files() {
                            files.extend(selected);
                        }
                    }
                    if ui.button("Settings").clicked() {
                        app.show_settings = true;
                        ui.close();
                    }
                    if ui.button("Network search").clicked() {
                        app.select_library(View::All);
                        ui.close();
                    }
                    if ui.button("Exit").clicked() {
                        ui.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            });
        });

    if !files.is_empty() {
        import_files(app, files);
    }
}

fn import_files(app: &mut MurcottApp, files: Vec<PathBuf>) {
    use crate::song::import_song;

    let Some(folder) = app.songs_path.clone() else {
        return;
    };
    let mut errors = Vec::new();
    for file in files {
        match import_song(&file, &folder, &app.songs) {
            Ok(song) => app.add_song(song),
            Err(err) => errors.push(format!("{}: {err}", file.display())),
        }
    }
    if !errors.is_empty() {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title("Could not add some files")
            .set_description(errors.join("\n"))
            .show();
    }
}
