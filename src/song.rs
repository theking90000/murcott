use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::{borrow, fs};

use lofty::file::{AudioFile as _, TaggedFileExt as _};
use lofty::probe::Probe;
use lofty::tag::Accessor as _;

use crate::music;

#[derive(Debug, Clone, Default)]
pub struct Song {
    pub hash: String,
    pub track: u32,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub length_secs: u64,
    pub size_bytes: u64,
    pub filename: String,
    pub path: PathBuf,
}

impl Song {
    pub fn into_music_song(self) -> music::Song {
        music::Song {
            hash: self.hash,
            title: self.title,
            artist: self.artist,
            album: self.album,
            length_secs: self.length_secs,
            file_name: self.filename,
            size_bytes: self.size_bytes,
        }
    }
}

pub fn search_songs(songs: &[Song], query: &str) -> Vec<Song> {
    let terms: Vec<String> = query
        .to_lowercase()
        .split_whitespace()
        .map(str::to_owned)
        .collect();

    songs
        .iter()
        .filter(|song| {
            let haystack = format!("{} {} {}", song.title, song.artist, song.album).to_lowercase();
            terms.iter().all(|term| haystack.contains(term))
        })
        .cloned()
        .collect()
}

pub fn get_songs(path: &Path, imports: &HashMap<PathBuf, String>) -> Vec<Song> {
    let mut songs = Vec::new();
    // Only re-share the files we downloaded, never the whole download folder.
    for (file, hash) in imports {
        if !file.starts_with(path)
            && file.is_file()
            && !file.is_symlink()
            && let Some(song) = parse_song(file)
            && song.hash == *hash
        {
            songs.push(song);
        }
    }
    collect_songs(path, &mut songs);
    songs
}

fn collect_songs(path: &Path, songs: &mut Vec<Song>) {
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    for entry in entries.flatten() {
        // Skip symlinks so a shared folder cannot lead outside the library.
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            collect_songs(&entry.path(), songs);
        } else if kind.is_file()
            && let Some(song) = parse_song(&entry.path())
        {
            songs.push(song);
        }
    }
}

pub fn parse_song(path: &Path) -> Option<Song> {
    let tagged_file = Probe::open(path).ok()?.read().ok()?;
    let file = fs::File::open(path).ok()?;
    let size_bytes = file.metadata().ok()?.len();
    let hash = blake3::Hasher::new()
        .update_reader(file)
        .ok()?
        .finalize()
        .to_hex()
        .to_string();

    let filename = path
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_string();

    let length_secs = tagged_file.properties().duration().as_secs();

    let Some(tag) = tagged_file
        .primary_tag()
        .or_else(|| tagged_file.first_tag())
    else {
        return Some(Song {
            hash,
            track: 0,
            title: filename.clone(),
            artist: String::new(),
            album: String::new(),
            length_secs,
            size_bytes,
            filename,
            path: path.to_path_buf(),
        });
    };

    Some(Song {
        hash,
        track: tag.track().unwrap_or(0),
        title: tag
            .title()
            .map_or_else(|| filename.clone(), borrow::Cow::into_owned),
        artist: tag.artist().map_or_default(borrow::Cow::into_owned),
        album: tag.album().map_or_default(borrow::Cow::into_owned),
        length_secs,
        size_bytes,
        filename,
        path: path.to_path_buf(),
    })
}
