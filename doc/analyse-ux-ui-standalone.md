# UX/UI Analysis - Standalone Player

## 1. Introduction
This document is the UX/UI analysis of the three requested features of the standalone player: application startup, setting the location of local content, and browsing local content.

## 2. Application startup
### 2.1 First launch
- User goal: Select the music folder.
- Steps:
    - Check if it's the first launch
    - Store the music folder
    - Index the music inside it
- What the user sees: ![First launch screen](img/US-1.png)
- Error case (user cancels, no folder chosen): The user can't skip this step, otherwise they cannot access the app. They have to choose a path where they have write rights.

### 2.2 Subsequent launches

Murcott opens **My library** if the saved folder is still readable and writable. If the folder is missing or inaccessible, the user sees the folder chooser again.

## 3. Changing the music folder

Open **File → Settings** and select **Change music folder**. Murcott lists the songs from the new folder. The current track keeps playing and the playlist keeps its original files.

![Settings mockup](img/US-2.png)

Cancelling leaves the library alone. If the new folder cannot be read or written to, Murcott displays an error and keeps the previous folder.

## 4. Browsing local content
- User goal: Browse their local music. The library is sorted (B-tree) by artist, then each artist has albums, and then songs.
- Information shown: Title, Artist, Year, Length, File size
- Mockup: ![Track list](img/US-3.png)
- Edge cases (missing tag, empty list, sorting):
    - If a song has no album, it is listed directly under the artist's name.
    - If a song has no artist, it goes into the artist list (still as a song).
    - If Year, Length or File size is missing, an empty cell is shown.
    - Sorting: by artist, then album, then track number.
    - An empty folder shows **Empty library**. Play and skip are disabled if there is nothing to play.

## 5. Adding and playing tracks

**File → Add music** and dropping files into the window both add songs to the library. Files from elsewhere are copied into the shared folder. Murcott reports duplicates, unreadable files and name conflicts without overwriting existing files.

Double-click a track to play it immediately. Drag a song from the artist tree into the centre panel or right-click a track to add it to the current playlist. The **Playlist** tab shows the queue in insertion order. Removing a song from the queue leaves the file alone. The queue lasts until the player closes.

With an empty playlist, the player follows the library. Shuffle picks from unplayed tracks. The repeat button cycles through repeating the list, repeating one song and turning repeat off.
