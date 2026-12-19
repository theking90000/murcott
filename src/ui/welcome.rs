use eframe::egui;

use crate::ui::{app::MurcottApp, settings};

pub fn build(app: &mut MurcottApp, ui: &mut egui::Ui) {
    egui::CentralPanel::default().show(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(100.0);
            ui.heading("Welcome to murcott");
            ui.add_space(20.0);
            ui.label(
                "Choose a writable music folder. Songs in it will be shared on your local network.",
            );
            if ui.button("Choose music folder...").clicked() {
                settings::choose_music_folder(app);
            }
            if let Some(error) = &app.folder_error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
        });
    });
}
