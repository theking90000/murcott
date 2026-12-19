use std::time::Duration as StdDuration;

use chrono::Duration;
use eframe::egui;

use crate::ui::app::{MurcottApp, Repeat};

fn format_duration(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

pub fn build(app: &mut MurcottApp, ui: &mut egui::Ui) {
    if app.current_song.is_some() && app.audio.is_finished() {
        app.next_song(true);
    }
    if app.current_song.is_some() && !app.audio.is_pause() {
        ui.ctx()
            .request_repaint_after(StdDuration::from_millis(200));
    }

    let total_secs = app.current_song.as_ref().map_or(0, |song| song.length_secs);

    egui::Panel::bottom("bottom_pannel")
        .resizable(true)
        .show(ui, |ui| {
            ui.columns(3, |columns| {
                columns[0].vertical(|ui| {
                    if let Some(error) = &app.playback_error {
                        ui.colored_label(ui.visuals().error_fg_color, error);
                    } else if let Some(song) = &app.current_song {
                        ui.strong(&song.title);
                        ui.label(&song.artist);
                    }
                });

                columns[1].vertical_centered(|ui| {
                    playback_buttons(app, ui);

                    ui.horizontal(|ui| {
                        #[expect(
                            clippy::cast_possible_truncation,
                            clippy::cast_sign_loss,
                            clippy::cast_precision_loss
                        )]
                        let displayed_secs = (app.progress * total_secs as f32).round() as u64;

                        ui.label(format_duration(displayed_secs));
                        let progress_bar = ui.add(
                            egui::ProgressBar::new(app.progress)
                                .desired_height(5.0)
                                .fill(egui::Color32::LIGHT_BLUE),
                        );
                        ui.label(format_duration(total_secs));

                        let response = progress_bar
                            .interact(egui::Sense::click_and_drag())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if (response.clicked() || response.dragged())
                            && let Some(pos) = response.interact_pointer_pos()
                        {
                            app.progress = ((pos.x - progress_bar.rect.left())
                                / progress_bar.rect.width())
                            .clamp(0.0, 1.0);
                        } else if !response.drag_stopped()
                            && !app.audio.is_finished()
                            && total_secs > 0
                        {
                            let elapsed_ms = app.audio.position().num_milliseconds().max(0);
                            #[expect(clippy::cast_precision_loss)]
                            let progress = (elapsed_ms as f32) / (total_secs as f32 * 1000.0);
                            app.progress = progress.clamp(0.0, 1.0);
                        }

                        if (response.clicked() || response.drag_stopped()) && total_secs > 0 {
                            #[expect(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
                            let target_ms = (app.progress * total_secs as f32 * 1000.0) as i64;
                            app.audio.seek(Duration::milliseconds(target_ms));
                        }

                        if ui.is_rect_visible(progress_bar.rect) {
                            let bar_rect = egui::Rect::from_center_size(
                                progress_bar.rect.center(),
                                egui::vec2(progress_bar.rect.width(), 5.0),
                            );
                            let painter = ui.painter();

                            if response.hovered() || response.dragged() {
                                let knob_x =
                                    bar_rect.width().mul_add(app.progress, bar_rect.left());
                                painter.circle_filled(
                                    egui::pos2(knob_x, bar_rect.center().y),
                                    6.0,
                                    egui::Color32::LIGHT_BLUE,
                                );
                            }
                        }
                    });
                });

                columns[2].with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    volume_controls(app, ui);
                });
            });
        });
}

fn volume_controls(app: &mut MurcottApp, ui: &mut egui::Ui) {
    let volume_bar = ui.add(
        egui::ProgressBar::new(app.volume)
            .desired_width(80.0)
            .desired_height(5.0)
            .fill(egui::Color32::LIGHT_BLUE),
    );

    let response = volume_bar
        .interact(egui::Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::PointingHand);

    if (response.clicked() || response.dragged())
        && let Some(pos) = response.interact_pointer_pos()
    {
        app.volume = ((pos.x - volume_bar.rect.left()) / volume_bar.rect.width()).clamp(0.0, 1.0);
        app.audio.set_volume(app.volume);
    }

    // Optional: Scroll wheel adjustment
    if response.hovered() {
        let scroll = ui.input(|input| input.smooth_scroll_delta.y);
        if scroll != 0.0 {
            app.volume = scroll.mul_add(0.002, app.volume).clamp(0.0, 1.0);
            app.audio.set_volume(app.volume);
        }
    }

    if ui.is_rect_visible(volume_bar.rect) {
        let bar_rect = egui::Rect::from_center_size(
            volume_bar.rect.center(),
            egui::vec2(volume_bar.rect.width(), 5.0),
        );
        let painter = ui.painter();

        if response.hovered() || response.dragged() {
            let knob_x = bar_rect.width().mul_add(app.volume, bar_rect.left());
            painter.circle_filled(
                egui::pos2(knob_x, bar_rect.center().y),
                6.0,
                egui::Color32::LIGHT_BLUE,
            );
        }
    }

    let icon = if app.volume == 0.0 {
        "🔇"
    } else if app.volume < 0.5 {
        "🔉"
    } else {
        "🔊"
    };
    if ui.button(icon).clicked() {
        if app.volume > 0.0 {
            app.prev_volume = app.volume;
            app.volume = 0.0;
        } else {
            app.volume = if app.prev_volume > 0.0 {
                app.prev_volume
            } else {
                0.5
            };
        }
        app.audio.set_volume(app.volume);
    }
}

fn playback_buttons(app: &mut MurcottApp, ui: &mut egui::Ui) {
    let size = egui::vec2(28.0, 24.0);
    let width = 4.0_f32.mul_add(ui.spacing().item_spacing.x, 5.0 * size.x);
    let has_tracks = !app.tracks().is_empty();
    ui.allocate_ui_with_layout(
        egui::vec2(width, size.y),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            let shuffle = egui::Button::new("🔀").min_size(size).selected(app.shuffle);
            if ui
                .add_enabled(has_tracks, shuffle)
                .on_hover_text("Shuffle")
                .clicked()
            {
                app.shuffle = !app.shuffle;
                app.played.clear();
            }
            if ui
                .add_enabled(has_tracks, egui::Button::new("⏮").min_size(size))
                .on_hover_text("Previous")
                .clicked()
            {
                app.prev_song();
            }
            let playing = !app.audio.is_pause() && !app.audio.is_finished();
            let button = egui::Button::new(if playing { "⏸" } else { "▶" }).min_size(size);
            if ui
                .add_enabled(has_tracks || app.current_song.is_some(), button)
                .on_hover_text(if playing { "Pause" } else { "Play" })
                .clicked()
            {
                if app.audio.is_finished() {
                    app.next_song(false);
                } else {
                    app.audio.pause();
                }
            }
            if ui
                .add_enabled(has_tracks, egui::Button::new("⏭").min_size(size))
                .on_hover_text("Next")
                .clicked()
            {
                app.next_song(false);
            }
            let (icon, label, next) = match app.repeat {
                Repeat::Off => ("🔁", "Repeat off", Repeat::All),
                Repeat::All => ("🔁", "Repeat list", Repeat::One),
                Repeat::One => ("🔂", "Repeat track", Repeat::Off),
            };
            let button = egui::Button::new(icon)
                .min_size(size)
                .selected(app.repeat != Repeat::Off);
            if ui
                .add_enabled(has_tracks || app.current_song.is_some(), button)
                .on_hover_text(label)
                .clicked()
            {
                app.repeat = next;
            }
        },
    );
}
