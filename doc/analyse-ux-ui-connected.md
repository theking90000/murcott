# UX/UI analysis – Connected player

## 1. Find a library (US-7)

I want to know who is sharing music on my local network. **Online users** shows the number of available libraries. I can open the menu to see their short identifiers. If nobody is online, the menu says so and I can still listen to my own songs.

**Network search** lets me search by title, artist or album without choosing a person first. The **User** column tells me where each result comes from. **Play** starts a local track and **Download** saves a remote one. **Refresh** asks the other players for their latest track lists.

![Network search with local songs and one online user](img/network.png)

## 2. Browse one person's music (US-8)

I can pick a user from the menu or click their identifier in the results. I see their whole library, even if I was searching for just one song. The title, artist, album, duration and size help me decide what to download.

**Back to search** restores my search. If the other player leaves, their tracks disappear from the results. A copy I already have is marked **In library**.

## 3. Keep a song (US-9 and US-10)

Downloads go to my music folder by default. In **File → Settings**, I can choose a separate writable folder or switch back with **Use music folder**. Murcott shares the songs I download. It leaves unrelated files outside my music folder out of the library.

I click **Download** next to *Night Sky*. The **Transfers** window shows the title and percentage, so I can keep browsing. If a file already has the same name, the new copy gets a number. The original stays in place.

![Night Sky downloading from a single library with progress visible](img/transfer.png)

If the transfer fails, I see the song and the reason. I can dismiss the message or try again when the other player is available. An incomplete download stays out of my library.

## 4. Listen offline (US-11)

When the transfer finishes, I open **My library → Library** and double-click *Night Sky*. I can add it to the playlist like any other track. I can close both players, start only mine and play it again from disk. The screenshot shows playback with zero users online.

![Night Sky playing from the local library after a restart with networking disabled](img/offline.png)
