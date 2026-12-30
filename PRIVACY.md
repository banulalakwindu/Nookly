# Privacy policy

_Last updated: 24 December 2026. Applies to Nookly 0.5.0 and later._

Nookly is a free, open-source app that runs on your PC. It has no
accounts, no ads, no analytics and no telemetry. The developer receives no
data about you or how you use it. You can check everything below in the
source code in this repository.

## What stays on your PC

Everything Nookly keeps is stored as plain text files in
`%APPDATA%\Nookly` on your own computer:

| File | What's in it |
|---|---|
| `settings.txt` | Your settings (style, position, mascot, sound, and so on) |
| `todo.txt` | Your to-do tasks and reminder times |
| `water.txt` | Your water reminder settings and the amounts you logged |
| `tools.txt` | The colors you picked and your converter choices (calculator history is not saved) |
| `prayer.txt` | Your prayer times settings: city or the coordinates you typed, method and reminders |
| `shelf.txt` | The paths of files you put on the shelf (not the files themselves) |
| `clipboard.txt` | Only clipboard entries you pinned, and snippets you saved |

Nothing in these files is sent anywhere. Uninstalling Nookly asks whether
to delete this folder too.

Nookly from the Microsoft Store keeps the same files in its own app folder
(**Settings > General > Open data folder** shows it), and Windows deletes
them when you uninstall it.

## What Nookly reads, and only uses on your PC

- **Now playing:** the title, artist, album art and playback position that
  Windows shares from media apps (Spotify, browsers and others).
- **Clipboard history** (off until you turn it on): what you copy. Unpinned
  entries and all pictures live only in memory and are gone when Nookly
  exits. Copies that password managers mark as private are never recorded.
- **Show what I copy** (off until you turn it on): reads each new copy only
  to show a short preview in the notch for about two seconds. Nothing is
  stored, and copies that password managers mark as private are skipped.
- **Windows notifications** (off until you turn it on): the app name, icon
  and text of notifications in Windows' Notification Center, to show them in
  the notch. They are not stored or sent anywhere.
- **The taskbar's bell** (only with the optional taskbar): how many
  notifications came since you last opened them. They are only counted;
  their app and text are not read.
- **An app's recent files and tasks** (only with the optional taskbar): read
  from Windows' own lists when you open the app's menu, and not kept. If
  recent files are off in Windows, there are none here either.
- **Nookly Ambience** (only with the optional Ambience add-on): where your
  windows and taskbars are on the screen (their rectangles, never what's in
  them), to land snow and leaves on their edges; and, while **Your pointer
  stirs it** is on, where your pointer is and whether its button is down.
  The pointer is only read, never hooked, and clicks always go to your apps.
  None of it is stored or sent anywhere, and Ambience never looks at your
  screen's contents.
- **Mic and camera dots:** Windows' own record of which apps are using your
  microphone or camera. Nookly never accesses the microphone or camera
  itself.
- **System status:** battery, network, volume, Caps Lock, keyboard language
  and Bluetooth state, to show alerts. (To show Caps Lock and language
  switches at once, Windows tells Nookly when a key is let go. It only
  checks whether it's one of those; no other key is looked at or kept.)
- **System monitor:** Windows' CPU, memory, network and disk counters, read
  once a second and kept only in memory (the last minute).
- **AI agents** (off until you connect an agent): when you switch on Hermes,
  Claude Code or Codex, Nookly adds a hook to that agent's own settings
  (Hermes' `hooks:` through `hermes config set` plus its hook allowlist;
  `~/.claude/settings.json`, with a backup kept next to it;
  `~/.codex/config.toml`). The hook passes on only the event name,
  session id, project folder name, tool name and Claude's notice text;
  prompts, code and tool output are never read. Nothing is stored or sent
  anywhere, and switching it off (or uninstalling) removes the hook.
- **Screenshots** (only when you click Screenshot): saved as PNG files in
  your Pictures\Screenshots folder and listed on the Shelf.

## Bluetooth, Wi-Fi and sound widgets

Settings > Widgets can show the battery of connected Bluetooth devices, your
Wi-Fi network and signal, and the speaker volume and microphone mute. They
are read from Windows on your PC, only while those widgets are on or
Settings > Widgets is open. AirPods don't tell Windows their battery, so for them
Nookly listens for about 3 seconds once a minute to the battery
broadcast AirPods send nearby. Nothing from any of this is saved or sent.

## When Nookly goes online

Nookly connects to only these services, and never sends personal
information to them:

1. **[LRCLIB](https://lrclib.net)** (lyrics), only while the lyrics view is
   open: the title, artist, album and length of the song that's playing, so
   it can find matching lyrics. LRCLIB's own privacy terms apply to that
   request.
2. **GitHub** (updates), shortly after start and about twice a day: it asks
   for the latest release number, and when you click **Update**, downloads
   the installer. When you download an add-on in Settings (Taskbar or
   Ambience), that add-on's file comes from the same release, and again
   when Nookly updates. GitHub's privacy statement applies to those
   requests.
   The automatic checks can be turned off in the installer ("Check for
   updates automatically") or in Settings > General; **Check for updates**
   still works when you click it.
   Nookly from the Microsoft Store asks the Store instead of GitHub, through
   Windows, and the Store installs the update when you click **Update** (or
   by itself, as you set it there). The add-ons come with it. Microsoft's
   privacy statement applies to those requests.
3. **[Open-Meteo](https://open-meteo.com)** (weather), only while you have
   the **Weather** widget switched on in Settings > Widgets: about every 30
   minutes it asks for the current weather at your place (Settings > Location),
   with the latitude and longitude rounded to one decimal (about 10 km).
   It's off until you switch it on. When you search for a city in
   Settings > Location, the text you type goes to Open-Meteo's place search. Open-Meteo's
   own terms apply to those requests.

4. **Your calendar** (Google, Outlook or any iCal link), only if you
   paste your calendar's private iCal link in the Calendar tab: about every
   15 minutes Nookly downloads that calendar straight from where it lives,
   to show your events and the next meeting. The link stays in your
   settings file on your PC; remove it in the Calendar tab.
5. **[Open-Meteo](https://open-meteo.com)** again for the **Weather** panel,
   only while that panel is switched on: the forecast for your place.
6. **[open.er-api.com](https://www.exchangerate-api.com)** (currency rates),
   only after you click **Get today's rates** in Tools > Converter > Money,
   then at most once a day while you use it. Nothing about you is sent.

If you pick **Windows location** in Settings > Location, Nookly asks Windows'
location service for your position (on your PC; Windows itself may use
your network to work it out). It's only used for the weather and, if you
choose, prayer times, and is saved in your settings file on your PC.

Like any internet request, these services can see your IP address.
Nookly sends no identifiers, cookies or usage data with them.

## Camera, screen time and commands

- **Mirror** turns the camera on only while its panel is on screen, to show
  you a preview. Frames stay in memory and are never saved or sent.
- **Health** counts screen time from the app in front, while you use the
  PC. It keeps today's totals per app name in `screentime.txt` on your PC.
- **Commands** runs the commands you type, on your PC, with cmd.exe, on
  the schedule you pick, only while the Commands panel is switched on.

## Children

Nookly collects no personal information from anyone, including children.

## Changes

Changes to this policy are made in this file and are visible in its history
on GitHub.

## Contact

Questions? Open an issue at
[github.com/banulalakwindu/Nookly/issues](https://github.com/banulalakwindu/Nookly/issues).
