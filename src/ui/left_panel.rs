use std::collections::BTreeMap;

use eframe::egui;

use crate::ui::app::{MurcottApp, View};

fn library_tree(ui: &mut egui::Ui, app: &mut MurcottApp) {
    let mut artists: BTreeMap<&str, BTreeMap<&str, Vec<usize>>> = BTreeMap::new();
    for (index, song) in app.songs.iter().enumerate() {
        let album = if song.artist.is_empty() {
            ""
        } else {
            &song.album
        };
        artists
            .entry(&song.artist)
            .or_default()
            .entry(album)
            .or_default()
            .push(index);
    }

    let mut play = None;
    let mut add = None;
    for (artist, albums) in artists {
        group(ui, artist, |ui| {
            for (album, tracks) in albums {
                group(ui, album, |ui| {
                    for index in tracks {
                        let song = &app.songs[index];
                        let label = egui::Label::new(&song.title)
                            .truncate()
                            .sense(egui::Sense::click_and_drag());
                        let response = ui.add(label).on_hover_text(&song.title);
                        if response.drag_started() {
                            response.dnd_set_drag_payload(song.clone());
                        }
                        response.context_menu(|ui| {
                            if ui.button("Add to playlist").clicked() {
                                add = Some(song.clone());
                                ui.close();
                            }
                        });
                        if response.double_clicked() {
                            play = Some(index);
                        }
                    }
                });
            }
        });
    }
    if let Some(song) = add {
        app.add_to_playlist(song);
    }
    if let Some(index) = play {
        app.play_song(index);
    }
}

fn group(ui: &mut egui::Ui, name: &str, contents: impl FnOnce(&mut egui::Ui)) {
    if name.is_empty() {
        contents(ui);
    } else {
        ui.collapsing(name, contents);
    }
}

pub fn build(ui: &mut egui::Ui, app: &mut MurcottApp) {
    egui::Panel::left("left_pannel")
        .default_size(210.0)
        .resizable(true)
        .show(ui, |ui| {
            if ui
                .selectable_label(app.browser.view == View::All, "Network search")
                .clicked()
            {
                app.select_library(View::All);
            }
            let mut selected = None;
            ui.menu_button(
                format!("Online users ({})", app.browser.libraries.len()),
                |ui| {
                    if app.browser.libraries.is_empty() {
                        ui.label("No users online");
                    }
                    egui::ScrollArea::vertical()
                        .id_salt("network")
                        .max_height(180.0)
                        .show(ui, |ui| {
                            for &peer in app.browser.libraries.keys() {
                                if ui
                                    .selectable_label(
                                        app.browser.view == View::Library(peer),
                                        label(peer),
                                    )
                                    .on_hover_text(peer.to_string())
                                    .clicked()
                                {
                                    selected = Some(peer);
                                    ui.close();
                                }
                            }
                        });
                },
            );
            if let Some(peer) = selected {
                app.select_library(View::Library(peer));
            }
            ui.separator();
            if ui
                .selectable_label(app.browser.view == View::Local, "My library")
                .clicked()
            {
                app.select_library(View::Local);
            }
            if app.browser.view != View::Local {
                return;
            }
            ui.heading("Local artists");
            egui::ScrollArea::vertical().show(ui, |ui| {
                library_tree(ui, app);
            });
        });
}

pub fn label(peer: libp2p::PeerId) -> String {
    let id = peer.to_string();
    id[id.len().saturating_sub(8)..].to_owned()
}
