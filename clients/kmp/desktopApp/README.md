# wdvx for desktop

A music player for Linux and Windows, based on [Convx](https://github.com/cosmictaserdev-creator/Convx). It includes YouTube Music search, a local library, a playback queue, and lyrics. The desktop edition does not yet have all the Android features.

To move the window, drag the **wdvx** name in the sidebar or an empty area of the top bar.

Playlist covers automatically use the first four different covers found in playlist order. Repeated covers are skipped, and adding, removing, or moving tracks updates the collage. Open a playlist and choose **Choose cover…** to use an image from your computer. **Use automatic cover** restores the collage. Custom covers are stored on this computer.

You can save songs and albums on this computer without a YouTube account by clicking the star. Songs appear in **Favourite Songs**, and albums appear in **Albums**. To make a playlist, choose **New playlist** in **All Playlists**. You can also use **Add to Playlist** in a song's menu to create a playlist and add the track in one step. Playing catalog tracks still requires an internet connection unless you have downloaded them.

### Albums from your music folders

1. In **Local Music**, click **Add music folder** and select a folder containing music.
2. In **Library → Albums**, click **New album**. Search by song title, artist, or album, select tracks from your folders, and save.
3. Open the album under **My albums** and click **Play** to listen offline.

Use **Edit album** to change its name or tracks. **Delete album** removes the album and keeps the music files on your computer. Previously created albums remain available under **My albums**.

Albums with metadata in local files or downloads appear automatically under **From your music**. Tracks follow the catalogue album order or the disc and track numbers in the file tags. When order metadata is missing, tracks are sorted by title. Star an album to place it in **Favourite albums** at the top.

Open an album and choose **Add to Playlist…** to append its tracks in album order to an existing playlist or a new one. For catalogue albums, find the action in **More options**. Local albums go to playlists on this computer. Catalogue albums go to local playlists when signed out and to editable YouTube Music playlists when signed in.

Right-click an album or artist to use the same actions as on its detail page without opening it. This includes adding an entire album to a playlist and editing or deleting your own albums.

In **Library → Artists**, you can browse the artists from your local and downloaded tracks without signing in. The list updates as you download or import music in the app. If you copy files into a folder you have already added, use **Local Music → Rescan** to index them.

Star an artist to place them in **Favourite artists** at the top of **Artists**.

The **Albums** and **Artists** tabs wrap into rows as you resize the window. Scroll down to see the rest of your library.

**History** shows the local date and time for tracks played on this computer. **Charts** shows plays, listening time in minutes, and counts of songs, artists, and albums listened to. Switch between **All time**, **This week**, **This month**, and **This year**. The week starts on Monday. Earlier totals are still available under **All time**; calendar-period data is recorded from v0.3.0 onward. Charts work in **Local mode** and stay on this computer.

### Audio converter

In **Settings → Audio Converter**, choose one or more local files and an output format (MP3, WAV, FLAC, or M4A/AAC). If you select multiple files, choose an output folder. The converter adds a number when an output filename is already in use. Conversion works offline and keeps the original files.

### Last.fm

To scrobble automatically without creating a key, install [Pano Scrobbler](https://kawaiidango.github.io/pano-scrobbler/) and connect it to Last.fm. In wdvx, open **Settings → Last.fm** and click **Share playback with Pano**. Play a track with a title and artist, then enable wdvx in Pano's list of apps. Keep Pano open or running in the background. The authorization appears as Pano Scrobbler in Last.fm.

Playback sharing is off by default. When enabled, it exposes the current track to apps in your system session (MPRIS on Linux, SMTC on Windows). Disconnect the direct integration before using Pano to avoid duplicate scrobbles.

For a direct Last.fm connection, enter the key and secret of a registered Last.fm application. New keys [require Last.fm Pro](https://support.last.fm/t/api-update-pro-will-not-be-required-to-use-scrobbling-methods/121188). Click **Connect Last.fm**, approve access in your browser, then return and click **Finish connection**. wdvx stores the connection in your system's secure storage. On Linux, this requires `secret-tool` and an active Secret Service in your session.

## Build

Use JDK 21 and set `ANDROID_HOME` to the Android SDK with platform 37 installed for the shared modules. From the repository root:

```sh
./gradlew -p clients/kmp :desktopApp:test :desktopApp:packageUberJarForCurrentOS
./gradlew -p clients/kmp :desktopApp:packageUberJarForCurrentOS -PdesktopTarget=windows-x64
```

On Windows, use `.\gradlew.bat` instead of `./gradlew`. The JARs are in `clients/kmp/desktopApp/build/compose/jars/`. Run `java -jar <file.jar>` on the platform indicated in the filename.

## Package

On the target platform, use `jpackage` from JDK 21. Copy the matching JAR to `input/wdvx.jar` and extract a full JRE 21 for that platform to `jre/`. Use Gradle's `packageVersion` as `--app-version`. wdvx uses the JRE's Java executable to open the sign-in browser in a separate process.

```sh
jpackage --type app-image --name wdvx --app-version X.Y.Z --input input --main-jar wdvx.jar --runtime-image jre --icon app_icons/wdvx.png
```

On Windows, use `--icon app_icons/wdvx.ico`. The portable package includes Java. Open `wdvx.exe` on Windows or `bin/wdvx` on Linux. On Linux, saving your sign-in requires `secret-tool` and an active Secret Service in your session.

## License and credits

wdvx's code and visual assets are licensed under the [GPL-3.0](../../../LICENSE). See [NOTICE](../../../NOTICE) for credits to the original Convx project and third-party notices. When distributing the package, include both files and make the corresponding source code available.
