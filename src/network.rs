use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{ErrorKind, Read as _, Seek as _, SeekFrom, Write as _},
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context as _, ensure};
use eframe::egui;
use libp2p::{
    PeerId, StreamProtocol, Swarm, SwarmBuilder,
    futures::StreamExt as _,
    identity::Keypair,
    mdns::{self, tokio::Behaviour as MdnsBehaviour},
    ping,
    request_response::{
        self, OutboundFailure, OutboundRequestId, ProtocolSupport, ResponseChannel, cbor,
    },
    swarm::{NetworkBehaviour, SwarmEvent},
};
use lofty::{file::FileType, probe::Probe};
use rodio::Decoder;
use tempfile::NamedTempFile;
use tokio::sync::mpsc;

use crate::{
    music,
    song::{Song as FileSong, search_songs},
};

const PROTOCOL: StreamProtocol = StreamProtocol::new("/murcott/music/1.0.0");
const CHUNK_SIZE: u64 = 256 * 1024;

#[expect(
    unreachable_code,
    reason = "libp2p generates unreachable branches for the mDNS dummy handler"
)]
mod behaviour {
    use super::*;

    #[derive(NetworkBehaviour)]
    pub(super) struct Behaviour {
        pub(super) ping: ping::Behaviour,
        pub(super) mdns: MdnsBehaviour,
        pub(super) request_response: cbor::Behaviour<music::Request, music::Response>,
    }
}
use behaviour::{Behaviour, BehaviourEvent};

impl Behaviour {
    fn new(peer_id: PeerId) -> anyhow::Result<Self> {
        Ok(Self {
            ping: ping::Behaviour::default(),
            // Idle QUIC connections can close while the library is still online.
            // Allow two missed announcements before expiring its last address.
            mdns: MdnsBehaviour::new(
                mdns::Config {
                    query_interval: Duration::from_millis(1500),
                    ttl: Duration::from_secs(5),
                    ..mdns::Config::default()
                },
                peer_id,
            )?,
            request_response: cbor::Behaviour::new(
                [(PROTOCOL, ProtocolSupport::Full)],
                request_response::Config::default(),
            ),
        })
    }
}

pub enum Command {
    Refresh,
    UpdateSongs(Vec<FileSong>),
    Download {
        peer: PeerId,
        song: Box<music::Song>,
        dest_dir: PathBuf,
    },
}

pub enum Event {
    Catalogue {
        peer: PeerId,
        songs: Vec<music::Song>,
    },
    LibraryRemoved(PeerId),
    DownloadProgress {
        hash: String,
        received_bytes: u64,
        total_bytes: u64,
    },
    DownloadFinished {
        hash: String,
        path: PathBuf,
    },
    DownloadFailed {
        hash: String,
        error: String,
    },
}

struct ActiveDownload {
    peer: PeerId,
    song: music::Song,
    chunk_index: u32,
    file: NamedTempFile,
    file_type: FileType,
    hasher: blake3::Hasher,
    received_bytes: u64,
}

impl ActiveDownload {
    fn start(peer: PeerId, song: music::Song, dest_dir: &Path) -> anyhow::Result<Self> {
        ensure!(
            !song.file_name.contains(['/', '\\', ':', '\0']),
            "Invalid song file name"
        );
        let file_type =
            FileType::from_path(&song.file_name).context("Unsupported audio extension")?;
        ensure!(song.size_bytes > 0, "Empty file");
        blake3::Hash::from_hex(&song.hash)?;

        Ok(Self {
            peer,
            song,
            chunk_index: 0,
            file: NamedTempFile::new_in(dest_dir)?,
            file_type,
            hasher: blake3::Hasher::new(),
            received_bytes: 0,
        })
    }

    fn write_chunk(&mut self, chunk: &music::MusicResponse) -> anyhow::Result<()> {
        let remaining = self.song.size_bytes - self.received_bytes;
        let size = u64::try_from(chunk.data.len())?;
        ensure!(
            size == remaining.min(CHUNK_SIZE) && chunk.is_last == (size == remaining),
            "Unexpected size or end of download"
        );
        self.file.write_all(&chunk.data)?;
        self.hasher.update(&chunk.data);
        self.received_bytes += size;
        Ok(())
    }

    fn finish(mut self) -> anyhow::Result<PathBuf> {
        ensure!(
            self.hasher.finalize().to_hex().as_str() == self.song.hash,
            "Integrity check failed for {}",
            self.song.file_name
        );
        self.file.flush()?;

        // Check both the library reader and the player before exposing the file.
        Probe::open(self.file.path())?
            .set_file_type(self.file_type)
            .read()?;
        ensure!(
            Decoder::try_from(self.file.reopen()?)?.next().is_some(),
            "No audio samples"
        );

        save_song(self.file, &self.song.file_name)
    }
}

struct NetworkState {
    songs: Vec<FileSong>,
    pending_catalogues: HashMap<OutboundRequestId, PeerId>,
    libraries: HashSet<PeerId>,
    downloads: HashMap<OutboundRequestId, ActiveDownload>,
    event_tx: mpsc::UnboundedSender<Event>,
    egui_ctx: egui::Context,
}

impl NetworkState {
    fn emit(&self, event: Event) {
        let _ = self.event_tx.send(event);
        self.egui_ctx.request_repaint();
    }

    fn is_downloading(&self, hash: &str) -> bool {
        self.downloads
            .values()
            .any(|download| download.song.hash == hash)
    }
}

fn save_song(mut file: NamedTempFile, name: &str) -> anyhow::Result<PathBuf> {
    let (stem, extension) = name.rsplit_once('.').context("Missing file extension")?;
    let mut path = file.path().with_file_name(name);
    let mut suffix = 1;

    loop {
        match file.persist_noclobber(&path) {
            Ok(_) => return Ok(path),
            Err(err) if err.error.kind() == ErrorKind::AlreadyExists => {
                file = err.file;
                path.set_file_name(format!("{stem} ({suffix}).{extension}"));
                suffix += 1;
            }
            Err(err) => return Err(err.into()),
        }
    }
}

fn read_song_chunk(path: &Path, chunk_index: u32) -> anyhow::Result<(Vec<u8>, bool)> {
    let mut file = fs::File::open(path)?;
    let file_size = file.metadata()?.len();
    let offset = u64::from(chunk_index)
        .checked_mul(CHUNK_SIZE)
        .ok_or_else(|| anyhow::anyhow!("Chunk offset overflow"))?;

    if offset >= file_size {
        return Ok((Vec::new(), true));
    }

    file.seek(SeekFrom::Start(offset))?;
    let remaining = file_size - offset;
    let to_read = remaining.min(CHUNK_SIZE);
    let capacity = usize::try_from(to_read)?;
    let mut data = Vec::with_capacity(capacity);
    file.take(to_read).read_to_end(&mut data)?;

    let bytes_read = u64::try_from(data.len())?;
    let is_last = data.len() < capacity || offset.saturating_add(bytes_read) >= file_size;
    Ok((data, is_last))
}

fn send_music_chunk_request(
    swarm: &mut Swarm<Behaviour>,
    peer: &PeerId,
    song: music::Song,
    chunk_index: u32,
) -> OutboundRequestId {
    let music_request = music::MusicRequest {
        song: Some(song),
        chunk_index,
    };
    let request = music::Request {
        body: Some(music::request::Body::MusicRequest(music_request)),
    };
    swarm
        .behaviour_mut()
        .request_response
        .send_request(peer, request)
}

fn build_swarm(keypair: Keypair) -> anyhow::Result<Swarm<Behaviour>> {
    let mut swarm = SwarmBuilder::with_existing_identity(keypair)
        .with_tokio()
        .with_quic()
        .with_behaviour(|key| {
            Behaviour::new(key.public().to_peer_id()).expect("Failed to build behaviour")
        })?
        .build();
    swarm.listen_on("/ip4/0.0.0.0/udp/0/quic-v1".parse()?)?;
    Ok(swarm)
}

fn handle_event(
    swarm: &mut Swarm<Behaviour>,
    event: SwarmEvent<BehaviourEvent>,
    state: &mut NetworkState,
) {
    match event {
        SwarmEvent::Behaviour(BehaviourEvent::Mdns(mdns::Event::Discovered(list))) => {
            for (peer_id, _multiaddr) in list {
                println!("Nouveau pair découvert : {peer_id}");
                if !state.libraries.contains(&peer_id)
                    && !state.pending_catalogues.values().any(|id| *id == peer_id)
                {
                    let id = request_catalogue(swarm, &peer_id);
                    state.pending_catalogues.insert(id, peer_id);
                }
            }
        }
        SwarmEvent::Behaviour(BehaviourEvent::Mdns(mdns::Event::Expired(list))) => {
            for (peer_id, _multiaddr) in list {
                if swarm
                    .behaviour()
                    .mdns
                    .discovered_nodes()
                    .any(|id| *id == peer_id)
                {
                    continue;
                }
                state.pending_catalogues.retain(|_, id| *id != peer_id);
                if state.libraries.remove(&peer_id) {
                    state.emit(Event::LibraryRemoved(peer_id));
                }
            }
        }
        SwarmEvent::Behaviour(BehaviourEvent::RequestResponse(req_res_event)) => {
            match req_res_event {
                request_response::Event::Message { peer, message, .. } => match message {
                    request_response::Message::Request {
                        request, channel, ..
                    } => handle_request(swarm, peer, request, channel, &state.songs),
                    request_response::Message::Response {
                        request_id,
                        response,
                    } => {
                        if !matches!(response.body, Some(music::response::Body::MusicResponse(_)))
                            && let Some(download) = state.downloads.remove(&request_id)
                        {
                            state.emit(Event::DownloadFailed {
                                hash: download.song.hash,
                                error: "Expected a music chunk".into(),
                            });
                        } else {
                            handle_response(swarm, peer, request_id, response, state);
                        }
                    }
                },
                request_response::Event::OutboundFailure {
                    request_id, error, ..
                } => handle_outbound_failure(request_id, &error, state),
                _ => {}
            }
        }
        _ => {}
    }
}

fn handle_outbound_failure(
    request_id: OutboundRequestId,
    error: &OutboundFailure,
    state: &mut NetworkState,
) {
    if let Some(peer) = state.pending_catalogues.remove(&request_id) {
        if state.libraries.remove(&peer) {
            state.emit(Event::LibraryRemoved(peer));
        }
        return;
    }
    let Some(download) = state.downloads.remove(&request_id) else {
        return;
    };
    state.emit(Event::DownloadFailed {
        hash: download.song.hash,
        error: error.to_string(),
    });
}

fn handle_request(
    swarm: &mut Swarm<Behaviour>,
    peer: PeerId,
    request: music::Request,
    channel: ResponseChannel<music::Response>,
    songs: &[FileSong],
) {
    match request.body {
        Some(music::request::Body::SearchRequest(search_req)) => {
            let matching_songs = search_songs(songs, &search_req.query)
                .into_iter()
                .map(FileSong::into_music_song)
                .collect();
            let search_response = music::SearchResponse {
                songs: matching_songs,
            };
            let body = music::response::Body::SearchResponse(search_response);
            let response = music::Response { body: Some(body) };

            let _ = swarm
                .behaviour_mut()
                .request_response
                .send_response(channel, response);
        }
        Some(music::request::Body::MusicRequest(music_req)) => {
            handle_music_request(swarm, peer, music_req, channel, songs);
        }
        None => println!("empty envelope"),
    }
}

fn handle_music_request(
    swarm: &mut Swarm<Behaviour>,
    peer: PeerId,
    request: music::MusicRequest,
    channel: ResponseChannel<music::Response>,
    songs: &[FileSong],
) {
    let Some(requested_song) = request.song else {
        return;
    };
    let Some(local_song) = songs.iter().find(|song| song.hash == requested_song.hash) else {
        eprintln!(
            "Song {} requested by {peer} not found locally",
            requested_song.hash
        );
        return;
    };

    match read_song_chunk(&local_song.path, request.chunk_index) {
        Ok((data, is_last)) => {
            let music_response = music::MusicResponse {
                file_name: local_song.filename.clone(),
                data,
                is_last,
            };
            let response = music::Response {
                body: Some(music::response::Body::MusicResponse(music_response)),
            };
            let _ = swarm
                .behaviour_mut()
                .request_response
                .send_response(channel, response);
        }
        Err(err) => {
            eprintln!(
                "Failed to read chunk {} of {}: {err:#}",
                request.chunk_index,
                local_song.path.display()
            );
        }
    }
}

fn handle_response(
    swarm: &mut Swarm<Behaviour>,
    peer: PeerId,
    request_id: OutboundRequestId,
    response: music::Response,
    state: &mut NetworkState,
) {
    if state.pending_catalogues.remove(&request_id) == Some(peer) {
        if let Some(music::response::Body::SearchResponse(result)) = response.body {
            state.libraries.insert(peer);
            state.emit(Event::Catalogue {
                peer,
                songs: result.songs,
            });
        }
        return;
    }
    if let Some(music::response::Body::MusicResponse(chunk)) = response.body {
        handle_music_response(swarm, request_id, &chunk, state);
    }
}

fn handle_music_response(
    swarm: &mut Swarm<Behaviour>,
    request_id: OutboundRequestId,
    response: &music::MusicResponse,
    state: &mut NetworkState,
) {
    let Some(mut download) = state.downloads.remove(&request_id) else {
        return;
    };

    if let Err(err) = download.write_chunk(response) {
        state.emit(Event::DownloadFailed {
            hash: download.song.hash,
            error: err.to_string(),
        });
        return;
    }

    if response.is_last {
        let hash = download.song.hash.clone();
        match download.finish() {
            Ok(path) => state.emit(Event::DownloadFinished { hash, path }),
            Err(err) => state.emit(Event::DownloadFailed {
                hash,
                error: err.to_string(),
            }),
        }
        return;
    }

    let Some(next_chunk) = download.chunk_index.checked_add(1) else {
        state.emit(Event::DownloadFailed {
            hash: download.song.hash,
            error: "Chunk index overflow".to_string(),
        });
        return;
    };
    download.chunk_index = next_chunk;

    let progress_event = Event::DownloadProgress {
        hash: download.song.hash.clone(),
        received_bytes: download.received_bytes,
        total_bytes: download.song.size_bytes,
    };
    let next_request_id = send_music_chunk_request(
        swarm,
        &download.peer,
        download.song.clone(),
        download.chunk_index,
    );
    state.downloads.insert(next_request_id, download);
    state.emit(progress_event);
}

fn request_catalogue(swarm: &mut Swarm<Behaviour>, peer: &PeerId) -> OutboundRequestId {
    let search = music::SearchRequest::default();
    let body = music::request::Body::SearchRequest(search);
    swarm
        .behaviour_mut()
        .request_response
        .send_request(peer, music::Request { body: Some(body) })
}

fn handle_command(swarm: &mut Swarm<Behaviour>, command: Command, state: &mut NetworkState) {
    match command {
        Command::Refresh => {
            let peers: HashSet<_> = swarm.behaviour().mdns.discovered_nodes().copied().collect();
            for peer in peers {
                if !state.pending_catalogues.values().any(|id| *id == peer) {
                    let id = request_catalogue(swarm, &peer);
                    state.pending_catalogues.insert(id, peer);
                }
            }
        }
        Command::UpdateSongs(songs) => {
            state.songs = songs;
        }
        Command::Download {
            peer,
            song,
            dest_dir,
        } => {
            let song = *song;
            if state.is_downloading(&song.hash) {
                return;
            }
            let hash = song.hash.clone();
            let total_bytes = song.size_bytes;
            match ActiveDownload::start(peer, song, &dest_dir) {
                Ok(download) => {
                    let request_id = send_music_chunk_request(
                        swarm,
                        &download.peer,
                        download.song.clone(),
                        download.chunk_index,
                    );
                    state.downloads.insert(request_id, download);
                    state.emit(Event::DownloadProgress {
                        hash,
                        received_bytes: 0,
                        total_bytes,
                    });
                }
                Err(err) => {
                    state.emit(Event::DownloadFailed {
                        hash,
                        error: err.to_string(),
                    });
                }
            }
        }
    }
}

pub async fn network(
    songs: Vec<FileSong>,
    keypair: Keypair,
    mut cmd_rx: mpsc::UnboundedReceiver<Command>,
    event_tx: mpsc::UnboundedSender<Event>,
    egui_ctx: egui::Context,
) -> anyhow::Result<()> {
    let mut swarm = build_swarm(keypair)?;
    let mut state = NetworkState {
        songs,
        pending_catalogues: HashMap::new(),
        libraries: HashSet::new(),
        downloads: HashMap::new(),
        event_tx,
        egui_ctx,
    };

    loop {
        tokio::select! {
            event = swarm.select_next_some() => {
                handle_event(&mut swarm, event, &mut state);
            }
            command = cmd_rx.recv() => {
                let Some(command) = command else {
                    break;
                };
                handle_command(&mut swarm, command, &mut state);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::time::{sleep, timeout};

    #[tokio::test]
    #[ignore = "requires multicast and UDP on a local network"]
    async fn idle_library_stays_visible_until_its_last_address_expires() {
        let key = Keypair::generate_ed25519();
        let source = key.public().to_peer_id();
        let (stop, commands) = mpsc::unbounded_channel();
        let (tx, _rx) = mpsc::unbounded_channel();
        let task = tokio::spawn(network(
            Vec::new(),
            key,
            commands,
            tx,
            egui::Context::default(),
        ));
        let (_reader, commands) = mpsc::unbounded_channel();
        let (tx, mut events) = mpsc::unbounded_channel();
        let reader = tokio::spawn(network(
            Vec::new(),
            Keypair::generate_ed25519(),
            commands,
            tx,
            egui::Context::default(),
        ));
        timeout(Duration::from_secs(20), async {
            loop {
                if matches!(events.recv().await.expect("reader stopped"), Event::Catalogue {peer,..} if peer==source) {
                    break;
                }
            }
        }).await.expect("source not discovered");

        // Wait beyond the default swarm idle timeout and two mDNS lifetimes.
        sleep(Duration::from_secs(12)).await;
        while let Ok(event) = events.try_recv() {
            assert!(
                !matches!(event,Event::LibraryRemoved(peer) if peer==source),
                "idle source disappeared"
            );
        }
        drop(stop);
        task.await.expect("source task").expect("source shutdown");
        timeout(Duration::from_secs(7),async{
            loop {
                if matches!(events.recv().await.expect("reader stopped"),Event::LibraryRemoved(peer) if peer==source){break;}
            }
        }).await.expect("offline source still visible");
        reader.abort();
    }

    #[tokio::test]
    #[ignore = "requires multicast and UDP on a local network"]
    async fn loads_catalogues_on_discovery_and_replaces_them_on_refresh() {
        let mut nodes = Vec::new();
        for title in ["first", "second", "reader"] {
            let key = Keypair::generate_ed25519();
            let peer = key.public().to_peer_id();
            let (commands, rx) = mpsc::unbounded_channel();
            let (tx, events) = mpsc::unbounded_channel();
            let track = FileSong {
                title: title.into(),
                hash: title.into(),
                track: 1,
                length_secs: 1,
                ..FileSong::default()
            };
            let task = tokio::spawn(network(vec![track], key, rx, tx, egui::Context::default()));
            nodes.push((peer, commands, events, task));
        }
        let (_, commands, mut events, _task) = nodes.pop().expect("reader");
        timeout(Duration::from_secs(30), async {
            let first = nodes[0].0;
            let second = nodes[1].0;
            let mut pending = HashMap::from([(first, "first"), (second, "second")]);
            while !pending.is_empty() {
                if let Event::Catalogue { peer, songs } = events.recv().await.expect("discovery")
                    && let Some(title) = pending.remove(&peer)
                {
                    assert_eq!(songs.len(), 1);
                    assert_eq!(songs[0].title, title);
                }
            }
            nodes[0]
                .1
                .send(Command::UpdateSongs(Vec::new()))
                .expect("clear library");
            loop {
                commands.send(Command::Refresh).expect("refresh");
                if let Event::Catalogue { peer, songs } = events.recv().await.expect("catalogue")
                    && peer == first
                    && songs.is_empty()
                {
                    break;
                }
            }
        })
        .await
        .expect("local discovery and browsing");
    }
}
