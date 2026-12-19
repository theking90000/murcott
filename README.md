# murcott

## Download

Download the latest binaries from the [latest successful workflow run](https://nightly.link/Imbwbl/murcott/workflows/build/main):

| Platform | Download |
| --- | --- |
| Windows | [x86_64](https://nightly.link/Imbwbl/murcott/workflows/build/main/build-windows-x86_64.zip) · [i686](https://nightly.link/Imbwbl/murcott/workflows/build/main/build-windows-i686.zip) |
| Linux (GNU) | [x86_64](https://nightly.link/Imbwbl/murcott/workflows/build/main/build-linux-x86_64.zip) · [i686](https://nightly.link/Imbwbl/murcott/workflows/build/main/build-linux-i686.zip) · [aarch64](https://nightly.link/Imbwbl/murcott/workflows/build/main/build-linux-aarch64.zip) · [armv7](https://nightly.link/Imbwbl/murcott/workflows/build/main/build-linux-armv7.zip) |
| Linux (musl) | [x86_64](https://nightly.link/Imbwbl/murcott/workflows/build/main/build-musllinux-x86_64.zip) · [i686](https://nightly.link/Imbwbl/murcott/workflows/build/main/build-musllinux-i686.zip) · [aarch64](https://nightly.link/Imbwbl/murcott/workflows/build/main/build-musllinux-aarch64.zip) · [armv7](https://nightly.link/Imbwbl/murcott/workflows/build/main/build-musllinux-armv7.zip) |
| macOS | [Apple Silicon (aarch64)](https://nightly.link/Imbwbl/murcott/workflows/build/main/build-macos-aarch64.zip) · [Intel (x86_64)](https://nightly.link/Imbwbl/murcott/workflows/build/main/build-macos-x86_64.zip) |

## Using murcott

1. Choose a writable music folder. Murcott shares the tracks in this folder and its subfolders with other users on your local network.
2. Open **File → Add music** or drop audio files into the window to copy them into the library. Double-click a track to play it.
3. Drag a song from **Local artists** onto the track list or right-click it and choose **Add to playlist**. Next follows this playlist until you clear it or quit.
4. Open **Network search** to find music on the same network. Click a user to browse their library, then **Download** to keep a local copy. You can change the download folder in **File → Settings**.

See the UX/UI analysis for the [standalone player](doc/analyse-ux-ui-standalone.md) and the [connected player](doc/analyse-ux-ui-connected.md).

## Building

Install the [Rust toolchain](https://rustup.rs/) and Git. On Debian or Ubuntu, install the build tools and ALSA development files first.

```sh
sudo apt install build-essential pkg-config libasound2-dev git
```

Build and launch the player from the repository root.

```sh
git clone https://github.com/Imbwbl/murcott.git
cd murcott
cargo build --release
./target/release/murcott
```

*Note: You may want to install the toolchain with MSYS2 if you run into issues.*

For a debug build, use Cargo directly.

```sh
cargo run
```

## Objectives

### Context

I'm currently studying at ETML, a technical school in Lausanne.
We have to complete projects during the year, and this is one of them: BitRuisseau, which I'm doing for [XCarrel](https://github.com/XCarrel). We have 24 periods of 45 minutes, but I'm putting in a lot more effort than that.

### What?

murcott is a music player inspired by Clementine, written in Rust.

### Who?

People who want to listen to music and download it from other people.

### Functionality?

- Download music
- Play music
- Make playlists

### Why?

When it's time to listen to music, I was never satisfied with Spotify because you cannot use high-quality audio or play your own files. Then I discovered foobar2000 and Clementine, and I love the way they work.

So when we were asked at school to build a music player, I decided to make one that looks like them, with the things I like and without the things I don't.

We also needed to add P2P downloads, which is a great way to let everyone share their music with everyone else.

### Stack?

I'm using Rust because it's reliable and fun to learn.
For this project, it's interesting to use a different language from the others to test compatibility.

Murcott uses libp2p to discover other players on the local network with mDNS. Each player serves its own catalogue and sends requested audio directly over QUIC. Murcott encodes the [request and response types](proto/music.proto) as CBOR.

### Learning objectives

The main objective is to learn about **distributed systems**: every student in the class is building an app like this one, and all of them must work together.

To get there, I had to learn about egui for the UI/UX, P2P for downloading music between users, UDP for communication, Ed25519 to secure the app, and Protobuf to define message schemas and compile them. I will definitely use all of these in the future.

- Work in a team
- Write user stories for the analysis of the app
- Keep a work journal
- Manage deliveries
- Make great use of AI

## Work journal

My work journal is available on [Google Sheets](https://docs.google.com/spreadsheets/d/1FXsWFVeHjgPhxLct6YomQTEb47HWLWKuqPx-YtanOrs/edit?usp=sharing).
