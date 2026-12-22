# Nivi

<div align="center">

![Rust](https://img.shields.io/badge/Rust-2021-b7410e)
![Windows 11](https://img.shields.io/badge/Windows-11-0078D4)
![WebView2](https://img.shields.io/badge/UI-WebView2-7c5cff)
![Version](https://img.shields.io/badge/version-0.5.0-ff7a8a)

<img src="docs/pictures/home.png" alt="Nivi open on its home page" width="900">

</div>

**Nivi** by [SatputeAkshad](https://github.com/SatputeAkshad)

## What is it?

A Dynamic Island inspired app for Windows. It sits at the top of your screen
and opens into music, search, clipboard history, files, timers, a calendar,
quick switches and more. It shrinks to a thin line while you work in an app and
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
- AI
  - Ask and translate with your own Claude or Gemini key
  - Copy text from the screen
  - Claude Code live view, approvals and usage
- Tools
  - Unit and currency converter, picture converter, message banner
  - Website and sales numbers from Plausible, Stripe and Gumroad
- Customization
  - Ten themes, your own colours and wallpaper, fonts and tile styles
  - Island, notch or line; position, size, corners and opacity
  - Turn sections and pages on or off and reorder them
  - Settings backup and restore
- Tray icon with a menu for the main pages

## Views

| | |
|---|---|
| **At rest** <br> <img src="docs/pictures/closed.png" alt="The closed island" width="420"> | **Music** <br> <img src="docs/pictures/music.png" alt="Music page" width="420"> |
| **Search** <br> <img src="docs/pictures/search.png" alt="Search page" width="420"> | **Clipboard** <br> <img src="docs/pictures/clipboard.png" alt="Clipboard page" width="420"> |
| **Calendar** <br> <img src="docs/pictures/calendar.png" alt="Calendar page" width="420"> | **Quick switches** <br> <img src="docs/pictures/quick.png" alt="Quick switches page" width="420"> |
| **Task manager** <br> <img src="docs/pictures/tasks.png" alt="Task manager page" width="420"> | **Colours** <br> <img src="docs/pictures/look.png" alt="Colours page" width="420"> |
| **Shape and size** <br> <img src="docs/pictures/shape.png" alt="Shape page" width="420"> | **Ink theme** <br> <img src="docs/pictures/ink.png" alt="Ink theme" width="420"> |
| **Vivid theme** <br> <img src="docs/pictures/vivid.png" alt="Vivid theme" width="420"> | |

*The pictures are mockups: the app's own pages filled with made-up content.*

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
links, and the AI and sales services whose keys you add.

## Not there yet

A taskbar dock, Windows notifications in the island, document and video
conversion, other languages and automatic updates.

## Inspiration

Ideas about what an island app can do came from
[PixelPerch](https://github.com/Rover1218/PixelPerch),
[DynamicWin](https://github.com/FlorianButz/DynamicWin) and
[Vayli](https://vayli.in/). Nivi has its own code and design and is not
connected with them.

## Updating the pictures

```powershell
python docs/mockups.py
```
