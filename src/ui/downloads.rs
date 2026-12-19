use std::collections::HashSet;

use eframe::egui;
use egui_extras::{Column, TableBuilder};
use libp2p::PeerId;

use crate::{
    music, network,
    ui::app::{DownloadStatus, MurcottApp, View},
};

pub(super) fn format_size(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = 1024 * 1024;

    if bytes >= MIB {
        #[expect(clippy::cast_precision_loss)]
        let mib = bytes as f64 / MIB as f64;
        format!("{mib:.1} MB")
    } else if bytes >= KIB {
        #[expect(clippy::cast_precision_loss)]
        let kib = bytes as f64 / KIB as f64;
        format!("{kib:.1} KB")
    } else {
        format!("{bytes} B")
    }
}

fn download_fraction(received_bytes: u64, total_bytes: u64) -> f32 {
    if total_bytes == 0 {
        return 0.0;
    }
    #[expect(clippy::cast_precision_loss)]
    let fraction = (received_bytes as f32) / (total_bytes as f32);
    fraction.clamp(0.0, 1.0)
}

pub fn transfers(app: &mut MurcottApp, ui: &egui::Ui) {
    if app
        .downloads
        .values()
        .all(|status| matches!(status, DownloadStatus::Finished))
    {
        return;
    }
    let mut dismiss = None;
    egui::Window::new("Transfers")
        .default_width(260.0)
        .default_pos(egui::pos2(16.0, 240.0))
        .show(ui, |ui| {
            for (hash, status) in &app.downloads {
                match status {
                    DownloadStatus::InProgress {
                        title,
                        received_bytes,
                        total_bytes,
                    } => {
                        ui.label(title);
                        ui.add(
                            egui::ProgressBar::new(download_fraction(
                                *received_bytes,
                                *total_bytes,
                            ))
                            .show_percentage(),
                        );
                    }
                    DownloadStatus::Failed(error) => {
                        ui.colored_label(ui.visuals().error_fg_color, error);
                        if ui.button("Dismiss").clicked() {
                            dismiss = Some(hash.clone());
                        }
                    }
                    DownloadStatus::Finished => {}
                }
            }
        });
    if let Some(hash) = dismiss {
        app.downloads.remove(&hash);
    }
}

fn render_status_cell(
    ui: &mut egui::Ui,
    status: Option<&DownloadStatus>,
    already_local: bool,
) -> bool {
    match status {
        Some(DownloadStatus::InProgress {
            received_bytes,
            total_bytes,
            ..
        }) => {
            ui.add(
                egui::ProgressBar::new(download_fraction(*received_bytes, *total_bytes))
                    .desired_width(90.0)
                    .show_percentage(),
            );
            false
        }
        Some(DownloadStatus::Finished) if already_local => {
            ui.label("Downloaded");
            false
        }
        _ if already_local => {
            ui.label("In library");
            false
        }
        Some(DownloadStatus::Failed(err)) => ui.button("Retry").on_hover_text(err).clicked(),
        _ => ui.button("Download").clicked(),
    }
}

fn search_bar(app: &mut MurcottApp, ui: &mut egui::Ui) {
    if let View::Library(peer) = app.browser.view {
        ui.horizontal(|ui| {
            if ui.button("Back to search").clicked() {
                app.select_library(View::All);
            }
            ui.heading(format!("Shared by {}", super::left_panel::label(peer)));
        });
        return;
    }
    let browser = &mut app.browser;
    ui.heading("Network search");
    ui.horizontal(|ui| {
        if ui
            .add(egui::TextEdit::singleline(&mut browser.query).hint_text("Search all libraries"))
            .changed()
        {
            browser.filter(&app.songs);
        }
        if ui.button("Refresh").clicked() {
            let _ = app.net_tx.send(network::Command::Refresh);
        }
    });
}

pub fn build(app: &mut MurcottApp, ui: &mut egui::Ui) {
    let mut browse = None;
    let mut download_to_start = None;
    let mut play = None;
    egui::CentralPanel::default().show(ui, |ui| {
        search_bar(app, ui);
        let browser = &app.browser;
        if browser.results.is_empty() {
            ui.label("No results");
            return;
        }
        let local: HashSet<_> = app.songs.iter().map(|track| track.hash.as_str()).collect();
        let headers = [
            "User", "Title", "Artist", "Album", "Length", "Size", "Status",
        ];
        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .column(Column::initial(88.0).clip(true))
            .columns(Column::remainder().clip(true), 3)
            .column(Column::initial(60.0).clip(true))
            .column(Column::initial(76.0).clip(true))
            .column(Column::initial(96.0).clip(true))
            .header(22.0, |mut row| {
                for name in headers {
                    row.col(|ui| {
                        ui.strong(name);
                    });
                }
            })
            .body(|body| {
                body.rows(24.0, browser.results.len(), |mut row| {
                    let (source, index) = browser.results[row.index()];
                    row.col(|ui| {
                        if let Some(peer) = source {
                            if ui
                                .link(super::left_panel::label(peer))
                                .on_hover_text("Browse shared tracks")
                                .clicked()
                            {
                                browse = Some(peer);
                            }
                        } else {
                            ui.label("My library");
                        }
                    });
                    let (tags, length, size) = if let Some(peer) = source {
                        let track = &browser.libraries[&peer][index].song;
                        let tags = [&track.title, &track.artist, &track.album];
                        (tags, track.length_secs, track.size_bytes)
                    } else {
                        let track = &app.songs[index];
                        let tags = [&track.title, &track.artist, &track.album];
                        (tags, track.length_secs, track.size_bytes)
                    };
                    for value in tags {
                        row.col(|ui| {
                            ui.label(value).on_hover_text(value);
                        });
                    }
                    row.col(|ui| {
                        ui.label(format!("{}:{:02}", length / 60, length % 60));
                    });
                    row.col(|ui| {
                        ui.label(format_size(size));
                    });
                    row.col(|ui| {
                        if let Some(peer) = source {
                            let track = &browser.libraries[&peer][index].song;
                            if render_status_cell(
                                ui,
                                app.downloads.get(&track.hash),
                                local.contains(track.hash.as_str()),
                            ) {
                                download_to_start = Some((peer, track.clone()));
                            }
                        } else if ui.button("Play").clicked() {
                            play = Some(index);
                        }
                    });
                });
            });
    });
    if let Some(peer) = browse {
        app.select_library(View::Library(peer));
    }
    if let Some(index) = play {
        app.play_song(index);
    }
    if let Some((peer, song)) = download_to_start {
        start_download(app, peer, song);
    }
}

fn start_download(app: &mut MurcottApp, peer: PeerId, song: music::Song) {
    if let Some(dest_dir) = app.songs_path.clone() {
        app.downloads.insert(
            song.hash.clone(),
            DownloadStatus::InProgress {
                title: song.title.clone(),
                received_bytes: 0,
                total_bytes: song.size_bytes,
            },
        );
        let hash = song.hash.clone();
        let sent = app.net_tx.send(network::Command::Download {
            peer,
            song: Box::new(song),
            dest_dir: app.download_path.clone().unwrap_or(dest_dir),
        });
        if sent.is_err() {
            app.downloads
                .insert(hash, DownloadStatus::Failed("Network unavailable".into()));
        }
    }
}
