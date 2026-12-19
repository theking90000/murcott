use eframe::egui;
use egui_extras::{Column, TableBuilder, TableRow};

use crate::{song::Song, ui::app::MurcottApp};

const HEADERS: [&str; 8] = [
    "Track",
    "Title",
    "Artist",
    "Album",
    "Year",
    "Length",
    "File size",
    "Filename",
];

fn track_details(row: &mut TableRow<'_, '_>, song: &Song) {
    row.col(|ui| {
        if song.track > 0 {
            ui.label(song.track.to_string());
        }
    });
    for text in [&song.title, &song.artist, &song.album] {
        row.col(|ui| {
            ui.label(text).on_hover_text(text);
        });
    }
    row.col(|ui| {
        if let Some(year) = song.year {
            ui.label(year.to_string());
        }
    });
    row.col(|ui| {
        if song.length_secs > 0 {
            ui.label(format!(
                "{}:{:02}",
                song.length_secs / 60,
                song.length_secs % 60
            ));
        }
    });
    row.col(|ui| {
        if song.size_bytes > 0 {
            ui.label(super::downloads::format_size(song.size_bytes));
        }
    });
    row.col(|ui| {
        ui.label(&song.filename)
            .on_hover_text(song.path.display().to_string());
    });
}

pub fn build(app: &mut MurcottApp, ui: &mut egui::Ui) {
    let songs = &app.songs;
    let mut clicked_song = None;
    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::horizontal()
            .id_salt("songs_horizontal_scroll")
            .show(ui, |ui| {
                if songs.is_empty() {
                    ui.label("Empty library");
                    return;
                }
                ui.style_mut().interaction.selectable_labels = false;
                TableBuilder::new(ui)
                    .auto_shrink([false, false])
                    .id_salt("songs_panel")
                    .striped(true)
                    .sense(egui::Sense::click())
                    .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                    .resizable(true)
                    .column(Column::initial(45.0))
                    .columns(Column::initial(134.0).clip(true), 3)
                    .column(Column::initial(50.0))
                    .column(Column::initial(60.0))
                    .column(Column::initial(80.0))
                    .column(Column::initial(130.0).clip(true))
                    .header(20.0, |mut header| {
                        for header_name in HEADERS {
                            header.col(|ui| {
                                ui.strong(header_name);
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(20.0, songs.len(), |mut row| {
                            let row_index = row.index();
                            let song = &songs[row_index];
                            row.set_selected(
                                app.current_song
                                    .as_ref()
                                    .is_some_and(|playing| playing.path == song.path),
                            );

                            track_details(&mut row, song);

                            if row.response().double_clicked() {
                                clicked_song = Some(row_index);
                            }
                        });
                    });
            });
    });

    if let Some(index) = clicked_song {
        app.play_song(index);
    }
}
