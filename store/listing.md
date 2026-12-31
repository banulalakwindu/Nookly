# Microsoft Store listing (English)

What goes in Partner Center, field by field.

**Name:** Nookly Notch ("Nookly" was taken)
**Store page:** https://apps.microsoft.com/detail/9P2F8T5G3KW2
**Category:** Productivity (second: Utilities + tools). Personalization only offers wallpapers, themes and the like.
**Price:** Free, all markets
**Website:** https://banulalakwindu.github.io/Nookly/
**Support:** https://github.com/banulalakwindu/Nookly/issues
**Privacy policy:** https://github.com/banulalakwindu/Nookly/blob/main/PRIVACY.md

## Short description

A little notch that does a lot. Music, calendar, notes, timers, weather and quick tools, one hover away at the top of your screen. Free, open source and private.

## Description

Nookly puts a small notch at the top of your screen. Rest the mouse on it and it opens; move away and it tucks itself back.

Inside you choose what you want: music with synced lyrics, your calendar with a Join button for meetings, notes, to-do, timers and Pomodoro, weather, a volume mixer, clipboard history, a file shelf, countdowns, health reminders, prayer times, and tools such as a colour picker, calculator, converter and QR codes. What you switch off doesn't run at all.

Make it yours: eight notch styles, ten themes, Liquid Glass included, and your own colours, on any edge of any screen.

Two extras are included, and both are off until you switch them on in Settings:

Nookly Taskbar shows a taskbar in the notch's shape and theme, or in one of four other styles, with live widgets, in place of Windows' own. Switch it off, or close Nookly, and the Windows taskbar comes back as it was.

Nookly Ambience (beta) lets snow, rain, petals, leaves or sand drift over your desktop and settle on the edges of your windows. It never takes a click.

Nookly is light: a small download, about 30 MB of memory in everyday use and next to no CPU while it rests.

It's private too: no account, no ads and no tracking. Your data stays on your PC. The few things that go online are listed in the privacy policy.

Nookly doesn't start with Windows until you switch that on in Settings > General.

Free and open source (MIT License).

## What's new in this version (1,500 characters at most)

Version 1.1.0

- Three new notch styles: Floating, Islands and Bare. In Islands, each thing that runs has an island of its own; rest on one and its card opens.
- Nookly Taskbar has four new styles: Islands, Floating, Classic and Bare, on any edge of the screen. Arrange it in sections of your own, and take its colours from your wallpaper.
- Nookly Ambience (beta) is much lighter, falls more like the real thing, and petals and leaves never stop falling.
- Nookly tells you once when a new version is in the Store, and you can install it from Settings > General.
- The Settings window can be minimized, and wears Liquid Glass with that theme.
- Fixed: with Liquid Glass, some screen recorders refused to start.
- Over 80% less processor time at rest than 1.0.3 (measured shortly after starting): Nookly sleeps until something is due.

## Features

- Music from any app, with synced lyrics
- Calendar and "next meeting" with a Join button
- Notes, to-do, timers, stopwatch and Pomodoro
- Weather, countdowns and prayer times
- Clipboard history, snippets and a file shelf
- Volume mixer and quick toggles
- Colour picker, calculator, converter, QR codes
- Live widgets on the closed notch
- Ten themes, Liquid Glass included, and your own
- Optional taskbar with live widgets
- Optional snow, rain, petals, leaves and sand (beta)

## Search terms (seven at most)

notch, dynamic notch, taskbar, widgets, lyrics, pomodoro, desktop customization

## Screenshots (store/screenshots, in this order)

The pictures from docs/images without their captions: Microsoft asks for
no marketing text in them.

| File | Caption |
|---|---|
| 1-music.png | Music from any app, with a seek bar |
| 2-widgets.png | Widgets on the closed notch, in the order you like |
| 3-calendar.png | Your calendar and tasks, with the next meeting on the notch |
| 4-weather.png | Weather now, hour by hour and for the week |
| 5-styles.png | Eight notch styles |
| 6-glass.png | Liquid Glass |
| 7-themes.png | Ten themes, or your own colours |
| 8-taskbar-styles.png | The optional taskbar, in five styles |
| 9-settings.png | Every setting in one place |
| 10-ambience.png | Optional Ambience (beta): snow, rain, petals, leaves or sand that settle on your windows |

## Logos (store/logos, drawn by store/logos.py)

| File | Slot |
|---|---|
| poster-1440x2160.png | 9:16 Poster art |
| box-1080.png | 1:1 Box art |
| tile-300.png | 1:1 App tile icon |

## Why it needs runFullTrust (asked in the submission)

Nookly is a Win32 desktop app written in Rust. It draws its own always-on-top window at the edge of the screen and uses desktop APIs that need full trust: media sessions, the audio mixer, global shortcuts, window positions and the notification area.

## Notes for certification

- No account or sign-in is needed. After it starts, rest the mouse on the notch at the top centre of the screen to open it. Right-click it, or its icon in the notification area, for Settings.
- The Taskbar and Ambience features are inside the package and off by default. They are switched on in Settings > Taskbar and Settings > Ambience. Nothing is downloaded and run.
- While Nookly Taskbar is on, the Windows taskbar is set to auto-hide and hidden. Switching it off or closing Nookly puts it back exactly as it was. No Windows file or process is changed.
- Location, camera, radios, Bluetooth and notification access are used only by the features named after them (weather, Mirror, quick toggles, the AirPods battery, Notifications), which the user switches on.
- "Start with Windows" is a startup task, off until the user switches it on.
