use std::{
    collections::{BTreeMap, HashMap},
    env,
    path::PathBuf,
};

use eframe::egui;
use libp2p::{PeerId, identity::Keypair};
use std::collections::HashSet;
use tokio::{runtime, sync::mpsc};

use crate::{audio, music, network, song, ui};

#[derive(PartialEq, Eq)]
pub enum Repeat {
    Off,
    All,
    One,
}

pub enum DownloadStatus {
    InProgress {
        title: String,
        received_bytes: u64,
        total_bytes: u64,
    },
    Finished,
    Failed(String),
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum View {
    #[default]
    Local,
    All,
    Library(PeerId),
}

pub struct Entry {
    pub song: music::Song,
    text: String,
}

impl Entry {
    fn new(song: music::Song) -> Self {
        let text = format!("{} {} {}", song.title, song.artist, song.album).to_lowercase();
        Self { song, text }
    }
}

#[derive(Default)]
pub struct Browser {
    pub libraries: BTreeMap<PeerId, Vec<Entry>>,
    pub view: View,
    pub query: String,
    pub results: Vec<(Option<PeerId>, usize)>,
}

impl Browser {
    pub fn filter(&mut self, local: &[song::Song]) {
        self.results.clear();
        let query = self.query.to_lowercase();
        let terms: Vec<_> = query.split_whitespace().collect();
        let matches = |text: &str| terms.iter().all(|term| text.contains(term));
        if self.view == View::All {
            for (index, track) in local.iter().enumerate() {
                if terms.is_empty()
                    || matches(
                        &format!("{} {} {}", track.title, track.artist, track.album).to_lowercase(),
                    )
                {
                    self.results.push((None, index));
                }
            }
        }
        for (&peer, entries) in &self.libraries {
            if self.view == View::All || self.view == View::Library(peer) {
                for (index, entry) in entries.iter().enumerate() {
                    if self.view == View::Library(peer) || matches(&entry.text) {
                        self.results.push((Some(peer), index));
                    }
                }
            }
        }
    }

    fn update(&mut self, peer: PeerId, songs: Option<Vec<music::Song>>, local: &[song::Song]) {
        if let Some(songs) = songs {
            self.libraries
                .insert(peer, songs.into_iter().map(Entry::new).collect());
        } else {
            self.libraries.remove(&peer);
            if self.view == View::Library(peer) {
                self.view = View::All;
            }
        }
        self.filter(local);
    }
}

pub struct MurcottApp {
    pub show_settings: bool,
    pub browser: Browser,
    _rt: runtime::Runtime,
    pub net_tx: mpsc::UnboundedSender<network::Command>,
    pub net_rx: mpsc::UnboundedReceiver<network::Event>,
    pub downloads: HashMap<String, DownloadStatus>,
    pub songs: Vec<song::Song>,
    pub playlist: Vec<song::Song>,
    pub show_playlist: bool,
    pub songs_path: Option<PathBuf>,
    pub download_path: Option<PathBuf>,
    pub imports: HashMap<PathBuf, String>,
    pub folder_error: Option<String>,
    pub keypair: Keypair,
    pub progress: f32,
    pub prev_volume: f32,
    pub volume: f32,
    pub audio: audio::AudioPlayer,
    pub current_song: Option<song::Song>,
    pub playback_error: Option<String>,
    pub repeat: Repeat,
    pub shuffle: bool,
    pub played: HashSet<PathBuf>,
}

impl MurcottApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let rt = runtime::Runtime::new().expect("Failed to create the tokio runtime");
        let songs_path: Option<PathBuf> = env::var_os("MURCOTT_SONGS_PATH")
            .map(PathBuf::from)
            .or_else(|| {
                cc.storage
                    .and_then(|storage| eframe::get_value(storage, "murcott.songs_path"))
            });
        let folder_error = songs_path.as_deref().and_then(ui::settings::folder_error);
        let songs_path = songs_path.filter(|_| folder_error.is_none());
        let download_path = cc
            .storage
            .and_then(|storage| eframe::get_value(storage, "murcott.download_path"))
            .unwrap_or_default();
        let imports = cc
            .storage
            .and_then(|storage| eframe::get_value(storage, "murcott.imports"))
            .unwrap_or_default();
        let songs = songs_path
            .as_ref()
            .map_or_else(Vec::new, |path| song::get_songs(path, &imports));

        let keypair = cc
            .storage
            .and_then(|storage| eframe::get_value::<Vec<u8>>(storage, "murcott.keypair"))
            .and_then(|bytes| Keypair::from_protobuf_encoding(&bytes).ok())
            .unwrap_or_else(Keypair::generate_ed25519);

        let audio = audio::AudioPlayer::new();
        audio.set_volume(0.5);

        let (net_tx, cmd_rx) = mpsc::unbounded_channel();
        let (event_tx, net_rx) = mpsc::unbounded_channel();
        let egui_ctx = cc.egui_ctx.clone();

        let songs_clone = songs.clone();
        let keypair_clone = keypair.clone();
        rt.spawn(async move {
            if let Err(err) =
                network::network(songs_clone, keypair_clone, cmd_rx, event_tx, egui_ctx).await
            {
                eprintln!("Network error: {err:#}");
            }
        });

        Self {
            show_settings: false,
            browser: Browser::default(),
            _rt: rt,
            net_tx,
            net_rx,
            downloads: HashMap::new(),
            songs,
            playlist: Vec::new(),
            show_playlist: false,
            songs_path,
            download_path,
            imports,
            folder_error,
            keypair,
            progress: 0.0,
            prev_volume: 0.0,
            volume: 0.5,
            audio,
            current_song: None,
            playback_error: None,
            repeat: Repeat::Off,
            shuffle: false,
            played: HashSet::new(),
        }
    }

    pub fn tracks(&self) -> &[song::Song] {
        if self.playlist.is_empty() {
            &self.songs
        } else {
            &self.playlist
        }
    }

    pub fn add_to_playlist(&mut self, song: song::Song) {
        if !self.playlist.iter().any(|entry| entry.path == song.path) {
            self.playlist.push(song);
        }
        self.show_playlist = true;
    }

    pub fn current_index(&self) -> Option<usize> {
        let current = self.current_song.as_ref()?;
        self.tracks()
            .iter()
            .position(|song| song.path == current.path)
    }

    pub fn play_song(&mut self, index: usize) {
        if let Some(song) = self.songs.get(index) {
            self.play(song.clone());
        }
    }

    pub fn play(&mut self, song: song::Song) {
        if let Err(err) = self.audio.play_file(&song.path) {
            self.playback_error = Some(format!("{}: {err}", song.title));
            if self.audio.is_finished() {
                self.current_song = None;
                self.progress = 0.0;
            }
            return;
        }
        self.playback_error = None;
        self.current_song = Some(song);
        self.progress = 0.0;
    }

    pub fn next_song(&mut self, automatic: bool) {
        if automatic
            && self.repeat == Repeat::One
            && let Some(current) = &self.current_song
        {
            self.play(current.clone());
            return;
        }
        let wrap = !automatic || self.repeat == Repeat::All;
        let next = if self.shuffle {
            self.shuffled_index(wrap)
        } else {
            let index = self.current_index().map_or(0, |current| current + 1);
            if index < self.tracks().len() {
                Some(index)
            } else {
                wrap.then_some(0)
            }
        };
        if let Some(song) = next.and_then(|index| self.tracks().get(index)) {
            self.play(song.clone());
        } else if automatic {
            self.current_song = None;
            self.progress = 0.0;
        }
    }

    fn shuffled_index(&mut self, wrap: bool) -> Option<usize> {
        if let Some(current) = &self.current_song {
            self.played.insert(current.path.clone());
        }
        let remaining: Vec<_> = (0..self.tracks().len())
            .filter(|&index| !self.played.contains(&self.tracks()[index].path))
            .collect();
        if let Some(index) = fastrand::choice(remaining) {
            return Some(index);
        }
        self.played.clear();
        if !wrap {
            return None;
        }
        let len = self.tracks().len();
        if len > 1
            && let Some(index) = self.current_index()
        {
            return Some((index + fastrand::usize(1..len)) % len);
        }
        fastrand::choice(0..len)
    }

    pub fn prev_song(&mut self) {
        let tracks = self.tracks();
        if !tracks.is_empty() {
            let prev = self
                .current_index()
                .unwrap_or(0)
                .checked_sub(1)
                .unwrap_or(tracks.len() - 1);
            self.play(tracks[prev].clone());
        }
    }

    pub fn select_library(&mut self, view: View) {
        self.browser.view = view;
        self.browser.filter(&self.songs);
    }

    fn handle_network_events(&mut self) {
        while let Ok(event) = self.net_rx.try_recv() {
            match event {
                network::Event::Catalogue { peer, songs } => {
                    self.browser.update(peer, Some(songs), &self.songs);
                }
                network::Event::LibraryRemoved(peer) => {
                    self.browser.update(peer, None, &self.songs);
                }
                network::Event::DownloadProgress {
                    hash,
                    received_bytes,
                    total_bytes,
                } => {
                    if let Some(DownloadStatus::InProgress {
                        received_bytes: received,
                        total_bytes: total,
                        ..
                    }) = self.downloads.get_mut(&hash)
                    {
                        *received = received_bytes;
                        *total = total_bytes;
                    }
                }
                network::Event::DownloadFinished { hash, path } => {
                    if let Some(new_song) = song::parse_song(&path)
                        && new_song.hash == hash
                    {
                        if self
                            .songs_path
                            .as_ref()
                            .is_some_and(|root| !path.starts_with(root))
                        {
                            self.imports.insert(path, hash.clone());
                        }
                        self.add_song(new_song);
                        self.downloads.insert(hash, DownloadStatus::Finished);
                    } else {
                        self.downloads.insert(
                            hash,
                            DownloadStatus::Failed("Cannot open downloaded song".into()),
                        );
                    }
                }
                network::Event::DownloadFailed { hash, error } => {
                    if let Some(DownloadStatus::InProgress { title, .. }) =
                        self.downloads.get(&hash)
                    {
                        let message = format!("{title}: {error}");
                        self.downloads.insert(hash, DownloadStatus::Failed(message));
                    }
                }
            }
        }
    }

    pub fn add_song(&mut self, song: song::Song) {
        if let Some(existing) = self.songs.iter_mut().find(|local| local.path == song.path) {
            *existing = song;
        } else {
            self.songs.push(song);
        }
        song::sort_songs(&mut self.songs);
        self.library_changed();
    }

    pub fn library_changed(&mut self) {
        self.browser.filter(&self.songs);
        let _ = self
            .net_tx
            .send(network::Command::UpdateSongs(self.songs.clone()));
    }
}

impl eframe::App for MurcottApp {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if let Some(path) = &self.songs_path {
            eframe::set_value(storage, "murcott.songs_path", path);
        }
        eframe::set_value(storage, "murcott.download_path", &self.download_path);
        eframe::set_value(storage, "murcott.imports", &self.imports);
        if let Ok(bytes) = self.keypair.to_protobuf_encoding() {
            eframe::set_value(storage, "murcott.keypair", &bytes);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.handle_network_events();
        ui::downloads::transfers(self, ui);

        if self.songs_path.is_none() {
            ui::welcome::build(self, ui);
            return;
        }
        ui::settings::build(self, ui);
        ui::top_panel::build(self, ui);
        ui::bottom_pannel::build(self, ui);
        ui::left_panel::build(ui, self);
        if self.browser.view == View::Local {
            ui::central_panel::build(self, ui);
        } else {
            ui::downloads::build(self, ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browsing_a_user_shows_all_tracks_and_keeps_the_search() {
        let mut browser = Browser {
            view: View::All,
            query: "blue".into(),
            ..Browser::default()
        };
        let peer = PeerId::random();
        let tracks = ["Blue", "Green"].map(|title| music::Song {
            title: title.into(),
            ..Default::default()
        });
        browser.update(peer, Some(tracks.into()), &[]);
        assert_eq!(browser.results, vec![(Some(peer), 0)]);
        browser.view = View::Library(peer);
        browser.filter(&[]);
        assert_eq!(browser.results.len(), 2);
        browser.view = View::All;
        browser.filter(&[]);
        assert_eq!(browser.results, vec![(Some(peer), 0)]);
    }

    #[test]
    fn searches_cached_libraries_and_removes_stale_tracks() {
        let mut browser = Browser {
            view: View::All,
            query: "blue SKY".into(),
            ..Browser::default()
        };
        let first = PeerId::random();
        let second = PeerId::random();
        let track = music::Song {
            title: "Blue".into(),
            artist: "Sky".into(),
            ..Default::default()
        };
        for peer in [first, second] {
            browser.update(peer, Some(vec![track.clone()]), &[]);
        }
        assert_eq!(browser.results.len(), 2);
        browser.view = View::Library(first);
        browser.filter(&[]);
        assert_eq!(browser.results, vec![(Some(first), 0)]);
        browser.update(first, None, &[]);
        assert_eq!(browser.results, vec![(Some(second), 0)]);
        browser.update(second, Some(Vec::new()), &[]);
        assert_eq!(browser.results, vec![]);
    }
}
