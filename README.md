# Nivi

<div align="center">

![Rust](https://img.shields.io/badge/Rust-2021-b7410e)
![Windows 11](https://img.shields.io/badge/Windows-11-0078D4)
![WebView2](https://img.shields.io/badge/UI-WebView2-7c5cff)
![Version](https://img.shields.io/badge/version-0.8.0-ff7a8a)

<img src="docs/pictures/home.png" alt="Nivi open on its home page" width="900">

</div>

**Nivi** by [SatputeAkshad](https://github.com/SatputeAkshad)

## What is it?

A Dynamic Island inspired app for Windows. It sits at the top of your screen
and opens into music, search, clipboard history, files, timers, a calendar,
notifications, quick switches and more, with an optional dock for your apps. It shrinks to a thin line while you work in an app and
comes back on the desktop.

It is written in Rust, with its pages in plain HTML, CSS and JavaScript shown
through WebView2.

## Features

- A media controller
  - Cover art, seek bar, synced lyrics
  - Rain, lofi and night-wave sounds, a sleep timer and a breathing guide
- Home
  - Four widgets you can swap, weather and prayer times
  - Search for apps, Windows settings, files and sums
  - Windows notifications, with popups on the island
- Stash
  - Clipboard history with search and pins, notes, to-dos and links
  - Three file shelves: drop files in, drag them out again
  - Phone to PC transfer over your own network with a QR code and a PIN
- Time
  - Focus timer, countdown, stopwatch and water reminders
  - Calendar with iCal links; type "call mum tomorrow 6pm"
  - World clocks and screen time
- PC
  - Wi-Fi, Bluetooth, sound and microphone mute, brightness
  - Task manager and drives
- Taskbar dock
  - Open windows and pinned apps along the bottom of the screen
  - Can hide Windows' taskbar, and brings it back when Nivi closes
  - Ducks under maximised apps and full screen
- AI
  - Ask and translate with your own Claude or Gemini key
  - Copy text from the screen
  - Claude Code live view, approvals and usage
- Tools
  - Unit and currency converter, picture converter, message banner
  - Sound and video conversion: MP3, M4A, WAV, FLAC and MP4
  - Document conversion with Microsoft Office; PDF pages to pictures
  - Website and sales numbers from Plausible, Stripe and Gumroad
- Customization
  - An iPhone-style liquid glass look that blurs and bends what is behind it, with your own button colour, wallpaper and fonts
  - Island, notch or line; position, size, corners and opacity
  - Turn sections and pages on or off and reorder them
  - Settings backup and restore
  - English, Hindi, Marathi, Spanish, French and German (main screens)
- Automatic updates
  - Checks GitHub for new releases and verifies each download
- Tray icon with a menu for the main pages

## Views

<div align="center">
<img src="docs/pictures/dock.png" alt="The dock" width="640">
</div>

| | |
|---|---|
| **At rest** <br> <img src="docs/pictures/closed.png" alt="The closed island" width="420"> | **Music** <br> <img src="docs/pictures/music.png" alt="Music page" width="420"> |
| **Search** <br> <img src="docs/pictures/search.png" alt="Search page" width="420"> | **Clipboard** <br> <img src="docs/pictures/clipboard.png" alt="Clipboard page" width="420"> |
| **Calendar** <br> <img src="docs/pictures/calendar.png" alt="Calendar page" width="420"> | **Quick switches** <br> <img src="docs/pictures/quick.png" alt="Quick switches page" width="420"> |
| **Task manager** <br> <img src="docs/pictures/tasks.png" alt="Task manager page" width="420"> | **Colours** <br> <img src="docs/pictures/look.png" alt="Colours page" width="420"> |
| **Shape and size** <br> <img src="docs/pictures/shape.png" alt="Shape page" width="420"> | **Notifications** <br> <img src="docs/pictures/alerts.png" alt="Notifications page" width="420"> |
| **File conversion** <br> <img src="docs/pictures/files.png" alt="File conversion page" width="420"> | **Dock settings** <br> <img src="docs/pictures/dockpage.png" alt="Dock settings page" width="420"> |
| **Hindi** <br> <img src="docs/pictures/language.png" alt="Nivi in Hindi" width="420"> | |

*The pictures are mockups: the app's own pages filled with made-up content.*

## Download

Get `Nivi.exe` from the [latest release](https://github.com/SatputeAkshad/Nivi/releases/latest)
and run it. It is not code-signed, so Windows may warn you first: choose
*More info*, then *Run anyway*.

## Build and run

You need Windows 11, [Rust](https://rustup.rs) and the Visual Studio C++ build
tools.

```powershell
git clone https://github.com/SatputeAkshad/Nivi.git
cd Nivi
cargo build --release
.\target\release\nivi.exe
```

| Action | How |
|---|---|
| Open | Point at the island, or press Ctrl+Alt+Space |
| Menu | Right-click the tray icon |
| Change the look | The brush button at the top right |

## Your data

Settings and history stay in `%USERPROFILE%\Nivi`. API keys are encrypted for
your Windows account.

Nivi goes online only for the things you use: weather and city search
(Open-Meteo), lyrics (LRCLIB), currency rates (Frankfurter), your calendar
links, GitHub to look for updates (you can turn that off), and the AI and sales
services whose keys you add. Notifications are only read from Windows, never
saved or sent.

**Live glass** takes pictures of the screen right behind the island to draw the
blur. They stay in memory and are never saved or sent. While it is on,
screenshots and screen sharing leave Nivi out; turn it off under
*brush button, Colours* if you want Nivi to appear in them.

## Updating the pictures

```powershell
python docs/mockups.py
```
