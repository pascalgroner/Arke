# Arke on macOS

This page is for the macOS version in this fork: what it adds for the Mac, what works differently
from [Arke for Windows](https://github.com/Koimsurai/Arke), and what is still missing compared with
Windows and with Finder. The port is unfinished and no signed download is published yet (see the
[release plan](macos-release.md)).

## Start it

Build it and start it with settings of its own:

```bash
./test-run.sh --build
```

To start it from any terminal, link the launcher into your `PATH` once, from the checkout:

```bash
ln -s "$PWD/packaging/macos/arke" /usr/local/bin/arke
```

Then `arke` shows the folder you are in, and `arke ~/Downloads` or `arke ..` shows that one. The
terminal is free again at once. The program itself does the same when you run it in a terminal
without naming a folder. From Finder or the Dock it opens where the settings say.

## Made for the Mac

| What | How it works |
| --- | --- |
| Menu bar | Arke, File, Edit, View and Go at the top of the screen, with the shortcuts beside the entries |
| Window buttons | The toolbar icons sit beside the red, yellow and green buttons |
| Command key | Where Windows uses Ctrl, the Mac uses Cmd (exceptions in the [keyboard guide](keyboard.md#on-macos)) |
| Trash | Cmd+Backspace moves to the Trash, Option+Cmd+Backspace deletes for good, undo brings files back |
| Icons | The system's icons for files, folders and applications |
| Applications | A double click or Enter starts a `.app`; **Open in new tab** looks inside it |
| Open with | The applications macOS lists for the file, and **Choose another app** |
| Your own commands | Programs you add in Settings › Context menu run with the selected files |
| txtkit | Edit files and follow logs, see [below](#edit-files-and-follow-logs-with-txtkit) |
| Open in Terminal | Opens Terminal.app in the selected folder or the one shown (menu, or right click) |
| Go to a folder | Cmd+Shift+G or Cmd+L, then type a path; `~` is your home folder |
| Favorites | Right click a folder in the sidebar or the list to add it |
| Drives | The startup disk and what is in `/Volumes`, with free space |
| Quick Look | Space shows videos, sound, PDF and office documents in the Mac's own preview, see [below](#quick-look-and-videos) |
| Drag keys | Finder's: Option copies, Cmd moves, Option+Cmd makes a link, Control asks |
| Eject | Right click a disk or share in the sidebar |
| Services and Quick Actions | In the right-click menu of files and folders, below a line |
| Searching the computer | Spotlight, without an index of Arke's own |
| Changes | Folders update as files change (FSEvents) |
| Hidden files | Cmd+Shift+. as in Finder |
| Clipboard | Files copied in Arke paste in Finder, and the other way round |

## Quick Look and videos

Arke previews pictures, text, code, archives and folders itself. For videos, sound, PDF, office documents, disk
images and file types it doesn't know, Space opens the Mac's own Quick Look in a window over Arke. Videos and sound
start playing there, with the player's controls. The file list keeps the keyboard: the arrow keys move on and the
window follows, Space or Esc closes it. Files inside archives and on servers are not shown this way.

## Services and Quick Actions

The right-click menu of files and folders ends with what other programs offer for them: your Quick Actions (in
`~/Library/Services`) and the services installed applications declare. Only the ones that take the selected kind of
file are listed. The empty space of a folder has none. A program installed while Arke runs shows from the second
menu on.

## Searching the computer

**This PC** in the search box asks Spotlight for names, then applies Arke's filters and ranking. It finds what
Spotlight indexes, so no system folders and no hidden files. A search needs a part of a name or an `ext:` filter,
and offers no similar names. Searching a folder and its subfolders is Arke's own search, as before.

## Edit files and follow logs with txtkit

[txtkit](https://github.com/pascalgroner/txtkit-rs) is a text editor with tools for Markdown, CSV, JSON, YAML, XML,
SQL and log files. Arke can put it into the right-click menu.

**Install it**

1. Download the macOS disk image from the [latest release](https://github.com/pascalgroner/txtkit-rs/releases/latest).
2. Open it and drag txtkit onto Applications.

**Add it to Arke:** open **Settings › Integration**, and at **Edit and follow with txtkit** press **Add to menu**. Arke looks in
`/Applications`, `~/Applications`, `~/.local/bin`, `/opt/homebrew/bin` and `/usr/local/bin`.

| Command | Offered on | What it does |
| --- | --- | --- |
| Edit with txtkit | Any file | Opens the selected files in txtkit |
| Follow log with txtkit | `.log`, `.out`, `.err`, `.txt` | Opens them and shows new lines as they arrive, like `tail -f` |

Following needs txtkit 0.9.154 or newer (the `--follow` option). The two commands are ordinary commands of your own:
rename them or give them shortcuts in **Settings › Context menu**. Both are there only while the integration is on:
**Remove from menu** at the same place takes them away. If you move txtkit, remove them and add them again.

## Updates

A copy from a [release](https://github.com/pascalgroner/Arke/releases/latest) looks for a newer one of this fork
shortly after it starts and then about once an hour, downloads it in the background and puts it in when Arke quits.
**Settings › About** has **Check for updates**, the switch for automatic updates, and **Restart** when one is ready.

- Arke reads `version.json` of the latest release; the request carries nothing about you.
- A download goes in only when macOS accepts its signature and notarisation, it is signed by the same developer as
  the running app, and it is the version asked for. Otherwise it is deleted and Arke stays as it is.
- The app is replaced where it is, so your account needs write access to that folder. The previous one stays beside
  it as `Arke.app.old` until the next start.
- The channel choice (stable, RC, nightly) has no effect: this fork publishes one kind of release.
- A copy you built yourself has no update source and never looks.

## Different from the Windows version

| Area | Windows | macOS |
| --- | --- | --- |
| Right-click menu | Includes the entries other programs add to File Explorer | Services and Quick Actions, not Finder extensions such as cloud drives' menus |
| Deleted files | Recycle Bin, shown inside Arke | Trash; open it in Finder |
| Finding files | Arke's own name index over whole drives | Spotlight |
| Replace the system's file manager | Win+E and folders can open in Arke | Not possible |
| Tray icon and global shortcut | Yes | No |
| Updates | Signed with Arke's update key, the program file is replaced | Signed and notarised by Apple, the app is replaced; no channels, no release notes in Arke ([Updates](#updates)) |
| Dragging with a modifier key | Ctrl copies, Shift moves, Alt asks | Option copies, Cmd moves, Control asks |
| Terminal | Windows Terminal | Terminal.app; add others as custom commands |
| Settings and logs | `%APPDATA%\Arke`, `%LOCALAPPDATA%\Arke` | `~/.config/arke`, `~/.local/state/arke`, `~/.cache/arke` |

## Missing compared with Finder

| Finder can | In Arke today |
| --- | --- |
| Drag files out into other applications | Not possible; copy and paste instead |
| Empty the Trash, Put Back | Only undo, right after deleting |
| Share and AirDrop | Missing |
| Connect to a server (SMB, Cmd+K) | Missing; a share mounted in Finder shows as a drive |
| Finder tags | Arke has tags of its own and shows none of Finder's |
| Aliases | Not followed (symbolic links are) |
| Show iCloud status, download or remove downloads | Missing |
| Other packages, such as `.photoslibrary` or `.pages` folders | Open as ordinary folders |

Dragging files from Finder into Arke and the right-click menus have not been tried thoroughly yet.

## Still to port from Windows

Ordered from least to most work. Sizes are estimates.

| # | Function | On the Mac today | What it takes | Size |
| --- | --- | --- | --- | --- |
| 1 | Remembered passwords for servers | Asked again each time | Keychain | small |
| 2 | WebDAV places | No connection | An HTTPS transport with methods and sign-in, as Linux has | small to medium |
| 3 | Recent files | Missing | Spotlight query | small to medium |
| 4 | Properties: file and media details | Basic facts only | Spotlight metadata and a panel section | small to medium |
| 5 | Share | Missing | The system's share menu (AirDrop, Mail) | small to medium |
| 6 | PDF and video thumbnails | Icons | Quick Look thumbnails | medium |
| 7 | Aliases and links | Aliases not followed, none created | Bookmark data | medium |
| 8 | Start at login, Dock menu with pinned and recent folders | Missing | Login item and the app's Dock menu | medium |
| 9 | New file from templates | Missing | A templates folder and the menu | medium |
| 10 | One running Arke, opening folders in its window | Every start is its own program | A local socket and Apple events | medium |
| 11 | Connect to an SMB server, disconnect | Only shares Finder mounted | NetFS with its sign-in dialog | medium |
| 12 | Trash shown inside Arke, Put Back, empty | Open in Finder, undo only | Reading the Trash and where items came from (needs Full Disk Access) | medium to large |
| 13 | Drag files out into other applications | Copy and paste | AppKit drag source behind GPUI | large |
| 14 | Menu bar icon and global shortcut | Missing | Status item, hot key, a resident program (needs 10) | large |
| 15 | iCloud status, download and remove download | Missing | File Provider states, badges and menu | large |
| 16 | Video player inside Arke | System Quick Look panel | A video host drawing into GPUI | large |
| 17 | Fast name index over whole drives | Spotlight | A service with FSEvents, like `arke-indexd` | very large |

Not planned: taking over the system's file manager (macOS does not allow it), Explorer's shell extensions and other
Windows-only parts (drive letters, BitLocker, Scoop and winget).

