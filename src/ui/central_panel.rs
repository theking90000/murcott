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
    let mut clicked_song = None;
    let mut edit = None;
    let panel = egui::CentralPanel::default().show(ui, |ui| {
        playlist_bar(app, ui);
        if app.show_playlist && app.playlist.is_empty() {
            ui.label("Empty playlist");
            return;
        }
        let songs = if app.show_playlist {
            &app.playlist
        } else {
            &app.songs
        };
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

                            let response = row.response();
                            if response.double_clicked() {
                                clicked_song = Some(song.clone());
                            }
                            response.context_menu(|ui| {
                                let label = if app.show_playlist {
                                    "Remove from playlist"
                                } else {
                                    "Add to playlist"
                                };
                                if ui.button(label).clicked() {
                                    edit = Some(row_index);
                                    ui.close();
                                }
                            });
                        });
                    });
            });
    });

    if let Some(song) = clicked_song {
        app.play(song);
    }
    if let Some(index) = edit {
        if app.show_playlist {
            app.playlist.remove(index);
        } else {
            app.add_to_playlist(app.songs[index].clone());
        }
    }
    if let Some(song) = panel.response.dnd_release_payload::<Song>() {
        app.add_to_playlist((*song).clone());
    }
}

fn playlist_bar(app: &mut MurcottApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.selectable_value(&mut app.show_playlist, false, "Library");
        ui.selectable_value(
            &mut app.show_playlist,
            true,
            format!("Playlist ({})", app.playlist.len()),
        );
        if app.show_playlist && !app.playlist.is_empty() && ui.button("Clear playlist").clicked() {
            app.playlist.clear();
        }
        if egui::DragAndDrop::has_payload_of_type::<Song>(ui.ctx()) {
            ui.strong("Drop here to add to the playlist");
        } else if app.playlist.is_empty() {
            ui.weak("Drag a song here or right-click a track to add it");
        } else if !app.show_playlist {
            ui.weak("Next follows the playlist");
        }
    });
}
