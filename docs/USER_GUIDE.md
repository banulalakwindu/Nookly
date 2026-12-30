# Nookly user guide

- [Getting started](#getting-started)
- [Open and close](#open-and-close)
- [Move it to any edge](#move-it-to-any-edge)
- [Notch styles](#notch-styles)
- [Now playing and lyrics](#now-playing-and-lyrics)
- [Timer and stopwatch](#timer-and-stopwatch)
- [Pomodoro](#pomodoro)
- [To-do with reminders](#to-do-with-reminders)
- [Water reminder](#water-reminder)
- [Prayer times](#prayer-times)
- [Tools](#tools)
- [AI agents](#ai-agents)
- [System monitor](#system-monitor)
- [Widgets: what the closed notch shows](#widgets-what-the-closed-notch-shows)
- [Calendar](#calendar)
- [Themes and seconds](#themes-and-seconds)
- [Uninstalling](#uninstalling)
- [File shelf](#file-shelf)
- [Clipboard history](#clipboard-history)
- [Mic and camera dots](#mic-and-camera-dots)
- [Windows notifications in the notch](#windows-notifications-in-the-notch)
- [Alerts and overlays](#alerts-and-overlays)
- [The mascot](#the-mascot)
- [Settings and your data](#settings-and-your-data)
- [Updates](#updates)
- [Troubleshooting](#troubleshooting)

## Getting started

1. Run `NooklySetup-<version>.exe`. Nookly's own install window installs it just for you, in `%LOCALAPPDATA%\Programs\Nookly`, with no admin rights. Choose **Start with Windows**, a **Desktop shortcut** and **Check for updates automatically**, then **Install**; **Open Nookly** starts it. Running a newer setup over an installed Nookly says **Update** and keeps your choices and data.
2. The notch opens with a 30-second **welcome tour** in five steps: a hello, how it looks when closed (all eight styles) and which edge it sits on, a colour theme, what you want in it (Minimal, Student, Work or Everything), and four things to know (hover to open, scroll to switch panels, **Win+Alt+N** from anywhere, the gear or a right-click for Settings). You can skip it, and replay it later from the tray icon's menu (**Welcome tour**). Everything you pick can be changed later in Settings.

   <img src="images/tour.png" alt="Welcome tour">

3. A tray icon (an amber "n" on a dark tile) appears near the clock.
4. To quit, right-click the tray icon and choose **Exit**, or use **Quit Nookly** in Settings.

## Open and close

- **Hover** the notch to open it. Move the mouse away and it closes.
- **Click** the notch to open it straight away.
- The icons along the top of the open panel switch between features. The **mouse wheel** does too: roll down for the next panel, up for the previous one. To switch without clicking, turn on **Switch panels on hover** in Settings > Appearance and rest on an icon. On a list that scrolls (to-do, clipboard, lyrics) the wheel scrolls the list; over the icons it always switches.
- It always opens on the panel you last picked, even after a restart. (A reminder can open another panel for a moment; next time it's back to yours.)
- Don't use a panel? Switch it off in **Settings > Features**. When more panels are on than fit in the tab bar, the rest sit under **⋯**.
- **Win+Alt+N** opens and closes the notch from anywhere (change it in Settings > Shortcuts).
- The smaller styles (Compact, Pill, Hidden) wait a moment before opening, so reaching for browser tabs does not open them by accident.

<img src="images/music.png" alt="Open panel">

## Move it to any edge

<img src="images/positions.png" alt="Positions">

- **Right-click and drag** the notch. It snaps to the nearest edge of whichever screen the mouse is on: top, bottom, left or right. Let go to place it.
- Or open **Settings > Appearance** and pick an edge under **Position**. **Center** puts it back in the middle.
- On the left and right edges the closed notch becomes a vertical tab. Panels always open upright.
- A plain right-click (without dragging) opens Settings.

## Notch styles

<img src="images/styles.png" alt="Styles">

<img src="images/settings-styles.png" alt="Settings > Appearance: the Islands style and its options">

Open **Settings** and pick one under **Notch style**:

| Style | Looks like | Best for |
|---|---|---|
| Full | Black notch with the clock, music and timers | Seeing everything at a glance |
| Slim | Full, but narrower (120 at rest, 200 while music or a timer runs), and the open panel is a little smaller | Full's look in less space |
| Compact | A smaller notch | Less space, still glanceable |
| Pill | A thin bar, tinted while music or a timer runs | Almost invisible |
| Hidden | Nothing | Rest the mouse at the edge to open |
| Floating | A rounded pill, a little away from the edge | A lighter look; opens as a rounded panel |
| Islands | The clock, and an island beside it for each thing that runs | Seeing several things at once |
| Bare | Only the text, with no background | The least on your screen while it's closed |

**Floating, Islands and Bare** have options of their own under the styles: how far they sit from the edge, how round they are, and **Match my taskbar** to share the look of Nookly Taskbar. Islands also has **Gap between islands** and **Most islands at once** (1 to 6).

**Islands:** rest on an island and a card with just that thing opens under it, with a button for its panel in the full notch. The clock opens the full notch. Short alerts (volume, network, battery) show as a small pill in the row.

**Windows under the notch (smart hide):** when a window's top (title bar, tabs, address bar) is under the notch, for example a maximized browser or one dragged to the top, the notch steps aside to a thin line and clicks go straight through to the window. After about 2.5 seconds it comes back, still click-through. When your mouse comes near it (to reach the tabs or address bar), it steps aside again and comes back 2 seconds after the mouse leaves. Rest the mouse on the notch itself to open it. Switching to a window under it, or dragging a window across the top, makes it step aside too. Alerts still drop down as usual. Turn this off with **Step aside for windows** in Settings > Appearance.

## Now playing and lyrics

<img src="images/lyrics.png" alt="Lyrics">

- Works with anything that shows in the Windows media overlay: Spotify, YouTube and other sites in Chrome, Edge or Firefox, Media Player and more.
- **Click the progress bar** to seek. Use the previous, play/pause and next buttons.
- If a player turns down a skip (some web players), Nookly presses the media key for you instead. The previous and next buttons look dimmed when the player says it can't skip right now (a single video, the first track). Most players restart the song when you press previous a few seconds in; press it twice to go back a track.
- **Lyrics**: click the lines button on the right. The panel splits and the current line lights up. Click a line to jump to it, or scroll to look ahead.
- When music plays, the closed notch shows the album art on the left, a small equaliser on the right and the clock in the middle (on the top and bottom edges, unless a centred mascot sits there). Timers, Pomodoro, prayer times, due tasks, AI agents and the system monitor keep the clock in the middle the same way.
- Some songs have no lyrics on LRCLIB yet; the panel then says *Lyrics not available*.

## Timer and stopwatch

<img src="images/timer.png" alt="Timer">

**Countdown**

1. Open the **Timer** tab (the clock icon).
2. Pick a preset (1 min to 1 h) or use **-1 min** / **+1 min**. While it is stopped you can also scroll over the panel to change it by a minute.
3. Press **Start**. The time left and *Ends at* show in the panel, and a countdown ring stays in the closed notch.
4. **+1 min / -1 min** also work while it is running, without restarting.
5. When it finishes it chimes and drops an alert with **Restart** and **Dismiss**.

Nookly remembers your last duration.

<img src="images/stopwatch.png" alt="Stopwatch">

**Stopwatch**: switch to **Stopwatch**, then **Start**, **Lap** and **Reset**. Laps show the split and the total.

## Pomodoro

<img src="images/pomodoro.png" alt="Pomodoro">

- 25 minutes of focus, then a 5 minute break. Every fourth break is 15 minutes.
- **Start / Pause**, **Reset** and **Skip** control the current phase.
- At the end of each phase it chimes and offers **Start** for the next one, or **Later**.
- The dots show your progress through the cycle of four.

## To-do with reminders

<img src="images/todo.png" alt="To-do">

- **Add Task**, type a title, and optionally give it a time.
- Click a task to edit it. Click the circle to tick it off. Hover a task to delete it.
- When a task is due, the notch drops down with **Done** and **Snooze 10m**.
- Tasks you complete are cleared the next day. **Clear done** removes them now.

<img src="images/todo-editor.png" alt="Add a task">

**Setting a time:** tap **+15m**, **+30m**, **+1h** or **+2h** (they add up), then fine-tune with **-** and **+**. **No time** means no reminder. Press **Enter** to save or **Esc** to cancel. You can paste with **Ctrl+V**.

## Water reminder

<img src="images/water.png" alt="Water">

- **Drink** logs one sip. The arrow button undoes the last one.
- The chart shows what you drank each hour today.
- Reminders are spread evenly across your active hours until you reach your goal. Each one offers **Drank** or **Snooze**.
- When you have drunk a bottle's worth, it asks you to refill.

<img src="images/water-settings.png" alt="Water settings">

The gear button opens settings: bottle size, daily goal, sip size, active hours and reminders on or off. **Reset today** asks before clearing.

## Prayer times

**Ramadan mode** (the *Ramadan* chip in the Prayer tab: auto, on or off): Sehri (ending at Fajr) and Iftar (at Maghrib) come first in the panel, and the closed notch counts down the last hour to each. *Auto* follows the Hijri calendar, which can differ from local moon sighting by a day; use *on* or *off* then.

- Today's Fajr, Sunrise, Dhuhr, Asr, Maghrib and Isha, with the next prayer, a countdown and the current prayer highlighted.
- Times are calculated on your PC from the sun's position for your place and date, so they follow the seasons and need no internet. They use your PC's time zone.
- The **bell** beside a prayer turns its reminder on. Reminders are off until you turn them on.
- The gear opens three pages:
  - **Location**: one of 16 Bangladesh cities, or **Custom location** to type a latitude and longitude (for example `23.81, 90.41`) and press Enter.
  - **Method**: Karachi (University of Islamic Sciences, the usual choice in Bangladesh), MWL, ISNA, Egypt or Makkah; Shafi or Hanafi Asr; reminders on time or 5, 10 or 15 minutes before; and a countdown in the closed notch for the last 15 minutes before a prayer.
  - **Adjust**: move any prayer a minute earlier or later (up to 30) to match your mosque or calendar.
- The default is Dhaka, Karachi method, Hanafi Asr.

## AI agents

<img src="images/agents.png" alt="AI agents">

If you use **Hermes**, **Claude Code** or **Codex CLI**, the notch shows what they're doing while you're in another window.

- Open the **AI agents** tab and switch on **Hermes**, **Claude Code** and/or **Codex**. Nookly adds a hook to the agent's own settings: Hermes shell hooks through `hermes config set` (and Hermes' hook allowlist, so it doesn't ask again), `~/.claude/settings.json`, `~/.codex/config.toml`. Hermes picks it up within a minute; Claude Code and Codex from their next session. Switching it off removes exactly what was added, and so does uninstalling Nookly.
- **Working**: the closed notch shows the agent icon and how long it has been at it, with the project folder on the other side.
- **Needs you**: when Hermes wants your OK for a command, asks a question or needs a password, or Claude Code asks for permission, the notch pops up (with your chime) and turns orange until you answer.
- **Done**: a short "finished, took 3 min" notice when a turn ends. Codex reports only this one. Stopping Hermes with Esc shows Stopped, without a notice.
- The tab lists recent sessions; click one to clear it. A session that goes quiet for 20 minutes (you pressed Esc, say) drops back to Ready.
- Privacy: the hook passes on only the event name, session id, project folder (or where Hermes runs, like desktop), model and tool name, and the agent's notice text. Prompts, code and tool output are never read or stored, and nothing leaves your PC. If Codex already runs its own `notify` program, Nookly leaves it alone and says so.

## System monitor

<img src="images/monitor.png" alt="System monitor">

- **CPU**, **memory** and **network** (download and upload) with a one-minute graph, plus free space on the Windows drive and how long the PC has been on.
- CPU, memory and download speed are also widgets: switch them on in the **Widgets** tab to keep them on the closed notch.
- It reads Windows' own counters once a second, so it adds no load.

## Widgets: what the closed notch shows

<img src="images/widgets.png" alt="Widgets">

The **Widgets** tab decides what the closed notch shows. It has four pages; most people only need the first. The Show and Order pages open a little taller, to fit their lists.

### Show (simple)

Click a card to switch it on or off. The cards come in three groups:
- **Live activities**, shown only while they run: Music, Timer, Pomodoro, Prayer countdown, Due tasks, AI agents.
- **System**: Battery, Bluetooth (a connected device's battery), Weather, Wi-Fi, Volume, Microphone, CPU, Memory, Network, Free space, Uptime, Date.
- **From your panels**: Water, Focus today, Tasks, Next prayer.

Out of the box only the live activities are on: Music, Timer, Pomodoro, Prayer countdown, AI agents and Due tasks, each across both sides of the clock. Switch on any widget you want.

Nookly puts them in order for you. Whatever is running wins, the most urgent first (an AI agent that needs your OK goes above music). When nothing is running, your widgets show, two at a time, around the clock.

**Only when it matters** (on by default) hides a widget with nothing to say: the battery on the charger, good Wi-Fi, sound that isn't muted, Water once the goal is reached, no open tasks.

**Reset to default** puts back the default items and order. Click it twice: the first click asks.

### Order (advanced)

Switch on **Custom order** to arrange things yourself on the **Order** page. The notch reads its rows from the top and shows the first one with something to show:
- A **Both sides** row uses both sides of the clock (music: art, clock, equaliser).
- A **One side** row holds two items, one on each side of the clock (`[art ▮▮]  4:20  [🤖 3:44]`).
- **Drag** an item onto an empty side to pair it, onto another item to swap them, or between two rows to give it a row of its own. Drag a row by its handle, or use ▲ ▼.
- If a one-side row has an empty or idle side, the next one-side item below with something to show fills it.
- **×** removes an item.
- Each widget has a **when to show** tag. Click it to change: **Always**, **Matters** (only when it has something to say), or **Changes** (for a few seconds after its value changes).

Examples:
- **Music** above **AI agents**: only the song while it plays; the agent once it stops. Swap them to see the agent on top of the song. Make both **One side** in one row to see both at once.
- **Music** both sides, then **Volume** set to **Changes**: the song stays; volume appears when you change it. (Or use the Alerts page below.)

Turning Custom order off keeps your order for later.

### Alerts

Each alert (Volume, Copied, Battery, Network, Caps Lock, Language, Bluetooth, Mic & camera) can be:
- **Off**,
- **Small**: a few seconds inside the closed notch, on the right of what it shows (music stays on the left), and nothing opens,
- **Pop-up**: the card that drops out of the notch (the default).

Volume and Copied are the same settings as **Volume overlay** and **Show what I copy** in Settings. Notifications, reminders and timers, which have buttons, stay pop-ups.

### Place

Where you are, for the **Weather** (and prayer times, if you switch on **Use it for prayer times too**):
- **Auto (time zone)**: the main city of Windows' time zone. Works offline and isn't fooled by a VPN, but it's only a city per time zone.
- **Windows location**: Windows' location service. It needs **Settings > Privacy & security > Location > Let desktop apps access your location**. On a PC without GPS, Windows may itself guess from your network, so a VPN can move it.
- **Choose a city**: type a city, press Enter and pick it. Searching asks [Open-Meteo](https://open-meteo.com).

The page always shows the place in use, by name, so you can see when it's wrong.

### Notes

- A panel turned off in **Settings > Features** drops out of Settings > Live & status too.
- Clicking the closed notch opens the panel of what it's showing.
- With the mascot in the **Slim** style: in the middle it takes the clock's place; at the left or right it takes that side, and the notch stays the same size. Only beside an item using both sides does the notch grow to make room.
- **Bluetooth** shows the battery Windows knows for connected headsets, mice and keyboards. AirPods don't share theirs with Windows, so Nookly listens for about 3 seconds once a minute to the battery broadcast AirPods send (left, right and case, in 10% steps). It only does this while the Bluetooth widget is on (or the Widgets tab is open) and AirPods are connected. Nothing is saved or sent. In a crowded place it may sometimes pick up someone else's AirPods.
- **Weather** is the only widget that goes online by itself: while it's on, Nookly asks Open-Meteo about every 30 minutes, with the place rounded to about 10 km. Temperatures are in °C; switch to °F on the **Place** page.
- **Wi-Fi** shows the signal, and the network's name when Windows allows it (the same location setting as above).

## Calendar

The **Calendar** tab shows the month. Today has a red circle; days with to-do tasks due get a small dot (yellow while one is still open).
- **‹ ›** (or the mouse wheel over the panel) go to the previous or next month; **Today** jumps back.
- Click a day to see it on the right: how far away it is, and the tasks due that day with their times. Clicking a greyed day from the month before or after goes there.
- The week starts on the day set in Windows' region settings.

## Themes and seconds

**Settings > Theme** also has **your own theme** (the *Yours* tile: pick a background and a text colour; it shows the contrast and **Fix it** picks a readable text colour), and **Song colour around the notch**; **Size** and **Reduce motion** are in Settings > Appearance, and **Hide the notch for these apps** (it offers the last app you used; click to add it) in Settings > Privacy.

**Settings > Theme** has the themes, the clock and the seconds switch.
- **Themes**: **Black** (the default), **Graphite**, **Midnight**, **Rose**, **Forest**, **Ocean**, **Light**, **Blossom** (light pink), **Paper** (old paper) and **Liquid Glass**. A theme changes the notch and every panel. On the light themes, coloured labels are a little darker so they stay readable.
<img src="images/glass.png" alt="Liquid Glass">

- **Liquid Glass** is real-looking glass with no outline: a blurred, slightly more colourful view of what's behind the notch, with a soft light along the edge and from above. Very bright or dark patches behind it are toned down, so the text stays readable. Being see-through, it has a little less contrast than the solid themes. Over a bright window it turns into light glass with dark text, over a dark one into dark glass with white text. The notch still shows in screenshots and screen recordings (it hides only for the instant it looks behind itself). The Settings window is the same glass, a little deeper so its small text is easy to read.
- **Show seconds** puts seconds on the clock (4:20:15). The Slim and Compact notches get a little wider so nothing gets squeezed.

## Tools

The Tools tab has four small tools; the chips at the top switch between them. Everything works offline.

<img src="images/tools.png" alt="Color picker">

- **Color picker**: **Pick from screen**, then click anywhere. A magnifier under the cursor shows the exact pixel; arrow keys move it one pixel (Shift for ten), and Esc or a right-click cancels. The color is copied as HEX straight away; click HEX, RGB or HSL to copy that form instead. It also shows how readable text in that color is on white and on black, and keeps your last eight colors.

<img src="images/tools-calc.png" alt="Calculator">

- **Calculator**: type a sum and the answer appears as you type. `1250*15%` is 15 % of 1250, `200+10%` adds 10 %, and `2^10`, `sqrt(2)`, `sin(30)` (degrees), `5!`, `pi`, `0xFF` and `0b1010` work too. Enter keeps the result in the history (click one to reuse it), Esc clears, Ctrl+C copies the answer.

<img src="images/tools-qr.png" alt="QR code">

- **QR code**: shows what you last copied as a QR code, so a link gets to your phone with one scan. **Type text** makes one from your own text, and **Copy image** puts the code on the clipboard as a picture.

<img src="images/tools-convert.png" alt="Converter">

- **Converter**: length, weight, temperature, area, volume, speed and data. It includes Bangladesh's units: katha (720 ft²), bigha (20 katha), decimal (1/100 acre), maund (40 seer), seer and tola (vori). Type a number (or a sum), click the units, **Swap** flips them, and clicking the answer copies it. **Money** converts USD, EUR, GBP, LKR, BDT, INR, SAR and AED at today's rates: the first time, click **Get today's rates** (it goes online once a day from then on, only while you use it).
- **Zones** shows the time in 12 cities (Dhaka, Kolkata, Dubai, Riyadh, London, Paris, New York, Toronto, Los Angeles, Tokyo, Sydney, Kuala Lumpur), using Windows' own daylight-saving rules. Click a city to compare from it, and use the hour buttons to see "what time will it be there at 6 pm here".

## File shelf

<img src="images/shelf.png" alt="Shelf">

- **Drag files, folders or browser links onto the notch.** It opens the Shelf and shows *Release to add*.
- **Click** an item to open it. **Drag** it out into a chat, an email or a folder.
- Hover an item and click the **x** to remove it. **Clear** empties the shelf.
- The shelf keeps links to your files, not copies.
- **Screenshot**: the notch hides and the screen freezes; drag over the part you want (or just click for the whole screen), Esc cancels. The picture is saved as a PNG in **Pictures\Screenshots**, added to the Shelf (drag it into a chat) and copied to the clipboard.

## Clipboard history

<img src="images/clipboard.png" alt="Clipboard history">

- Clipboard history is **off** until you turn it on: open the **Clipboard** tab and click **Turn on clipboard history**, or use the switch in Settings.
- **What it records** (Settings > Privacy > Clipboard history): **Text** (the default), **Text + files** (files you copy in Explorer), or **Everything** (also pictures, shown as thumbnails).
- What you copy appears here, newest first. The last 30 are kept, and up to 10 pictures.
- **Search** (magnifier icon): type to filter the history; **Enter** pastes the first match, **Esc** clears, Esc again closes.
- **Snippets** (+ icon): type text you paste often (your address, bKash number, an email signature) and press Enter. It's kept like a pinned entry, even with recording off.
- **Click** an entry to paste it straight into the app you were using (it presses Ctrl+V for you). Hold **Shift** while clicking to paste as plain text in apps that support Ctrl+Shift+V. Files paste into Explorer too.
- To only copy it, hover the entry and click the **copy** icon; then paste wherever you like with Ctrl+V.
- Apps running as administrator don't accept typing from normal apps, so for those the entry is only copied and the notch says **press Ctrl+V**.
- Hover an entry to **copy** it without pasting, **pin** it (pinned entries stay at the top and are kept after a restart) or **remove** it. **Clear** removes everything that isn't pinned. The switch in the tab header stops and starts recording.
- **Show what I copy** (Settings > Privacy, off by default): every time you copy something, a small toast shows it for two seconds, like on Android: the text, the file names, or a thumbnail of the picture. It works even with clipboard history off and keeps nothing. Nookly's own copies (pasting an entry, a color, a screenshot) don't show.
- Privacy: unpinned entries and all pictures live in memory only and are gone when Nookly exits. Pinned text and files are saved in `clipboard.txt`. Passwords and codes copied from password managers that mark them private (KeePass, Bitwarden, 1Password and others) are never recorded.

## Mic and camera dots

- While any app is using your **microphone**, an orange dot appears beside the notch; a green dot means the **camera** is on. The notch also drops a short notice naming the app when it starts.
- The dots show in every notch style, including Pill and Hidden, and next to the clock when the panel is open.
- Nookly reads this from Windows' own privacy records; it does not listen to or watch anything itself. Turn the dots off with **Mic & camera dots** in Settings.

## Windows notifications in the notch

<img src="images/notifications.png" alt="Windows notifications">

Nookly can show other apps' notifications (messages, mail, calendar, browser sites) in the notch, with the app's icon and colour, instead of Windows' banner in the corner.

- Turn it on in **Settings > Alerts > Show them in the notch**. It's off until you do.
- Windows keeps showing its own banner too, unless you turn banners off: click **Windows banners** in the same place (or open Windows **Settings > System > Notifications**) and turn off **Show notification banners** for the apps you want in the notch only. Notifications still go to Notification Center as usual.
- **Click** a notification (or **Open**) to open the app that sent it. **Mute app** stops that app's notifications appearing in the notch; **Unmute** in Settings brings them all back. Buttons inside a notification (Reply, Accept) only work in Windows' own banner.
- **Include message text** off shows only the app's name, handy if you share your screen.
- Notifications that arrive while **Do Not Disturb** or focus is on, or during a full-screen game or video, wait until it's over, then the newest shows with a count of the rest ("+2 more"). Windows 11 turns focus on by itself during games and full-screen apps.
- How it works: Nookly asks Windows for the notifications in Notification Center, the same permission other notification tools use (Windows **Settings > Privacy & security > Notifications**). It checks only when Windows records a new one. Nothing is stored or sent anywhere.

## Alerts and overlays

<img src="images/alerts.png" alt="Alerts">

The notch briefly drops down for:

- charger connected or unplugged, low battery (20%), critical battery (10%) and fully charged
- internet connected, no internet access, or disconnected
- Caps Lock on or off, and keyboard language changes
- volume changes (turn off with **Volume overlay** in Settings)
- Bluetooth devices connecting or disconnecting

## The mascot

<img src="images/mascot.png" alt="Mascot">

In the **Full** style, after a while with nothing going on, the clock turns into a little companion that follows your mouse with its eyes. After two minutes away it dozes off, and it waves when you come back.

Pick one in **Settings > Mascot**: Eyes, Cat, Ghost, Robot, Sparky (an electric hamster), Sprout (a tiny tree), Owl or Panda. Hover a tile to see it wave. **Clock** turns the mascot off.

- **Always** shows the mascot all the time instead of waiting for a quiet moment, even next to music or a timer.
- **Left**, **Center** or **Right** places it in the notch. At the left or right, the clock (or the music, timer or prayer countdown) sits beside it; the notch grows a little to make room. This applies on the top and bottom edges.
- **Taskbar** moves the mascot onto the Windows taskbar instead, into the empty corner where the Widgets weather goes (to the right of the weather if you have it on). The notch at the screen edge then hides:
  - **Hover** the mascot and the panel opens right above it; move away and it closes. **Click** opens it too, **right-click** opens Settings.
  - Alerts (timers, reminders, notifications) pop up above the mascot.
  - With the taskbar icons on the left, the corner holds Start, so the mascot sits just left of the clock instead.
  - With an auto-hidden taskbar, or during a full-screen game or video, the mascot hides and the notch comes back to its usual place.
  - To go back to the notch, click **Taskbar** again, or pick a style or position (or right-drag the notch).

## Features: switch on only what you use

<img src="images/settings-features.png" alt="Settings > Features">

**Settings > Features** lists everything Nookly can do, in four groups: **Everyday**, **Focus & health**, **Work & tools** and **System**. Click one to switch it on or off; rest the mouse on it to read what it does.

- A feature that's off is really off: no tab, no reminders, and it does no work in the background, so it costs nothing.
- **Start from** sets everything at once: **Minimal** (music, timer, to-do, calendar and widgets), **Student** (adds Pomodoro, water, shelf, clipboard and tools), **Work** (adds Pomodoro, shelf, clipboard, tools, AI agents and the system monitor) or **Everything**. Change any of it afterwards. A new install starts on Minimal, and the welcome tour lets you pick.
- At least one panel always stays on.
- With more panels on than fit in the tab bar, the rest sit under **⋯** at the end of the bar. The panel you're on always shows in the bar.

**Shortcuts** (Settings > Shortcuts):

| Shortcut | What it does |
|---|---|
| **Win+Alt+N** (on by default) | Opens the notch, or closes it |
| Clipboard (none until you set one) | Opens clipboard history with search ready |
| Screenshot (none until you set one) | Starts a screenshot (needs the Shelf on) |

Click a shortcut, then press the keys you want: it needs Ctrl, Alt or Win (or use an F key alone). **Backspace** removes it, **Esc** cancels. If another app already uses those keys, it shows **In use**; pick others.

## Notes, countdowns, launcher and toggles

- **Notes**: type anything; it's saved as you go. Click or drag to place the caret and select; arrows (with Shift to select, Ctrl to jump words), Home / End, Ctrl+A, Ctrl+C, Ctrl+X and Ctrl+V work as usual, and the wheel scrolls. **Copy** copies the selection, or the whole note. Give it a keyboard shortcut in Settings > Shortcuts.
- **Countdowns**: type a name, pick the date with the arrows (or roll the mouse wheel over the day, month or year) and click **Add**. **Every year** repeats it (birthdays, holidays); the **↻** button on a countdown switches that later. Switch on the **Countdown** widget in the Widgets tab for "12 days" on the closed notch.
- **Launcher**: **Add apps...** opens a file picker in the Start menu folder (pick several at once), **Folder...** pins folders, or drag apps, folders or files onto the notch while the Launcher tab is open, or paste a link and press **Pin**. Click one to open it.
- **Commands**: type a command, pick how often it runs (1 minute to daily) and click **Add**. Each shows the first line it printed and when; ▶ runs it now. Switch them on in the Widgets tab to see the output on the closed notch. They run with cmd.exe on your PC, only while the Commands panel is on.
- **Toggles**: Wi-Fi, Bluetooth, dark mode and the microphone (muted for every app). Night light, hotspot and Focus can only be switched in Windows' Settings, so those buttons take you there.

## Your calendar and the next meeting

In the **Calendar** tab, click the **link** button and paste your calendar's private iCal link (it stays up to date), or click **Choose file...** to use an `.ics` file you exported (it's read again every 15 minutes, so re-exporting over it updates it):
- **Google Calendar**: Settings > your calendar > *Secret address in iCal format*.
- **Outlook**: Settings > Calendar > Shared calendars > *Publish a calendar* > the ICS link.

Your events then show in the month (a blue dot) and the day panel, with **Join** for Teams, Zoom and Meet links. 15 minutes before a meeting the closed notch shows "Standup in 8 min", and a minute before it drops down with **Join**. It refreshes every 15 minutes; **Remove** forgets the link.

## Weather and Volume

- **Weather** shows the weather now (temperature, feels like, humidity, wind), the hours around now with the rain chance ahead, and yesterday to six days ahead, for your place (Widgets > Place). It's read from Open-Meteo only while the panel is on: when you open it, then at most every 30 minutes. °C or °F follows Widgets > Place.
- **Volume** lists the master volume and every app playing sound. Drag or click a slider to change it, click the speaker to mute.

## Health

The **Health** tab shows your **screen time today** (only while you use the PC, from the app in front) and your top apps. Switch on **eye breaks** (every 20 minutes: look about 6 m away for 20 seconds), **stand-up reminders** (every 30, 45, 60 or 90 minutes) and **battery care** (on the charger at 80%: a reminder to unplug). Time away from the PC counts as a break. Reminders wait while you're in a game, a full-screen video or a call.

## Mirror and Share

- **Mirror** shows your camera, to check how you look before a call. The camera runs only while the panel is on screen (the green dot shows).
- **Share**: drag files onto the notch; besides the Shelf there's a **Share** zone. Drop them there to open Windows' Share window (Nearby Share, Phone Link, mail and chat apps).

## Profiles

At the bottom of **Settings > Features**, **Home**, **Work** and **Focus** each keep their own features, closed-notch widgets and theme. Switch with a click; what you change saves into the profile you're on. **Auto** switches to Work on weekdays from 9 to 5 and back to Home (Focus is only ever picked by hand).

## Settings and your data

<img src="images/settings.png" alt="Settings">

<img src="images/settings-privacy.png" alt="Settings > Privacy">

<img src="images/settings-panels.png" alt="Settings > Panels">

<img src="images/settings-location.png" alt="Settings > Location">

<img src="images/settings-taskbar.png" alt="Settings > Taskbar > Sections">

Open Settings with the **gear** at the end of the tab bar, a plain **right-click** on the notch (or on the taskbar mascot), or a **left-click** on the tray icon. Settings opens in a small window of its own, in your notch's theme (Liquid Glass included); drag it by its header, minimize it with the **-** button (it waits on the taskbar), close it with the **x** or Esc. It exists only while it's open, so it costs nothing the rest of the time.

The window has three tabs, each with a **master switch** at the top of its sidebar:

- **Notch**: the switch turns the whole notch on or off. Off, the notch hides and none of its features run (no reminders, no shortcuts); the tray icon stays so you can come back and turn it on.
- **Taskbar**: the optional **Nookly Taskbar** (see [Nookly Taskbar](#nookly-taskbar-optional)), off until you switch it on.
- **Ambience**: the optional weather on your desktop (see [Nookly Ambience](#nookly-ambience-optional-beta)), off until you switch it on.

Under the Notch tab's switch are its eleven sections. At the bottom of each, a line explains whatever control the mouse is on.

| Section | What's in it |
|---|---|
| **Appearance** | Style (Full, Slim, Compact, Pill, Hidden, Floating, Islands or Bare); position (Top, Bottom, Left, Right, Center); **Size** (smaller, normal or larger notch and panels); **Step aside for windows** (smart hide, on by default); **Reduce motion**; **Switch panels on hover** (off by default: rest on an icon at the top of the open notch to open its panel; Mirror still takes a click, as it turns on the camera) |
| **Theme** | Ten themes including Liquid Glass, and **Yours** (pick a background and a text colour; it shows the contrast and **Fix it** picks a readable text colour); **12-hour clock** (4:20 PM, the default, or 16:20); **Seconds on the clock**; **Song colour around the notch** |
| **Mascot** | Which companion shows, or Clock for none; where it sits (Left / Center / Right); **Always out**; **On the taskbar** |
| **Panels** | The order of the panels in the notch's tab bar: drag a panel to its new place (the number shows its position). **Reset order** puts them back |
| **Features** | Switch each feature on or off, **Start from** a preset, and **Profile** (Home, Work, Focus, or Auto by work hours). See [Features](#features-switch-on-only-what-you-use) |
| **Widgets** | What the closed notch shows: **Show** and, with Custom order on, **Order** (see [Widgets](#widgets-what-the-closed-notch-shows)) |
| **Alerts** | Two pages. **Sounds & notifications**: reminder sound (Chime, Bell, Pop, Marimba, Windows or Off; picking one plays it), **Volume overlay**, Windows notifications (show them in the notch, include message text, Windows banners, unmute apps). **How each alert shows**: off, small inside the closed notch, or a pop-up, for each kind of alert |
| **Location** | Your place, used by the weather and, if you like, prayer times: **Auto** (your Windows time zone's main city, offline), **Windows location**, or a city you search for; °C or °F |
| **Privacy** | **Mic & camera dots**; clipboard history: record on/off, Text, Text + files or Everything; **Show what I copy** (off by default); **Hide the notch while these apps are in front** |
| **Shortcuts** | Keyboard shortcuts that work anywhere in Windows, and what the scroll wheel, middle click and double-click do on the closed notch |
| **General** | **Start with Windows**; **Check for updates** automatically (about twice a day, on by default) or now, and **Update to** the version that's waiting; **Open data folder** (`%APPDATA%\Nookly`); **Welcome tour**; **Export settings / Import settings** (one `.nookly` file for another PC; import shows what's in the file and asks before replacing anything, then Nookly starts again); About: GitHub page, Privacy policy ([PRIVACY.md](../PRIVACY.md)), Quit Nookly |

Right-clicking the tray icon shows a short menu: Settings, Welcome tour, Check for updates, About and Exit. Resting the mouse on any icon button shows what it does.

Everything is stored as plain text in `%APPDATA%\Nookly` (`settings.txt`, `todo.txt`, `water.txt`, `prayer.txt`, `tools.txt`, `shelf.txt`, `clipboard.txt`). Uninstalling from **Settings > Apps** asks whether to delete it too.

## Nookly Taskbar (optional)

<img src="images/taskbar-widgets.png" alt="Taskbar widgets at every size">

A taskbar that replaces Windows' own, in the notch's shape and theme or a style of its own. It comes with Nookly, switched off: turn it on at the top left of **Settings > Taskbar**. Until then nothing of it runs. While it's on it's its own small process; Windows' taskbar is hidden and always comes back when you switch it off, when it quits or if it crashes.

- **Style** (Settings > Taskbar > Style): **Notch** (grown out of the edge, like the notch), **Islands** (a few rounded islands; clicks between them reach what's behind), **Floating** (one rounded bar a little off the edge), **Classic** (along the whole edge, like Windows' own) and **Bare** (no background). All but Notch have options of their own, such as thickness, corners, gap and background, depending on the style, and go on any **screen edge** (bottom, top, left or right).

<img src="images/taskbar-styles.png" alt="Taskbar styles">

<img src="images/taskbar-edges.png" alt="The taskbar on the left and the right edge">

- **Sections** (Settings > Taskbar > Sections): everything on the bar in one list, in sections of your own. Drag a row by its six dots, or a section's start to take everything in it along; click a section's name to rename it. Each section has its own width and either scrolls with the wheel or shrinks when it's full, and they can sit at the start, in the middle, at the end or spread out. **Split apps between sections** puts pinned apps in any of them. On the bar, drag an island by an empty part of it. Items (Start, Search, Hidden icons, keyboard language, Wi-Fi / sound / battery, Date and time, Notifications) have an on / off switch; widgets have their sizes and an x to take them off.
- **Widgets** (Settings > Taskbar > Add widgets): 32 in five groups; click one to add it, again to remove it. Sizes S, M, L and W: the bigger, the more it shows. Hover (or click, if **Open on hover** is off) to open its own view in a bubble; inside, buttons go to the right place (Task Manager, Wi-Fi settings, Storage settings, Timer...). World clock and Currency are set up in their bubbles: pick up to four cities, or the base and the currency the widget shows.
- **Hidden icons**: the ^ opens every app's tray icon; left- and right-click them as usual.
- **Apps** (Settings > Taskbar > Apps): previews or a list on hover, how many apps show before the ⋯ tile, and collections (drag an app onto the middle of another).
  - Rest on a window in an app's pop-up to see it on the screen; click to open it, or move away and everything is as it was.
  - Drag an app between others to move it, into the ⋯ tile, out of it onto the bar, or within it.
  - Right-click an app for its menu (its recent files and own tasks on top, new window, run as administrator, open file location, pin, close, end task), or an empty part of the bar for Taskbar settings, Task Manager, Show desktop and Auto-hide. Esc, the arrows and Enter work in a menu.
  - Drag a file onto an app and rest there to bring it forward (or onto a window in its pop-up), or let go to open the file with it.
  - A download's or copy's progress fills a bar under the app's icon: green, red for an error, yellow when paused; an app's badge shows on its icon.
  - An app that flashes glows red. Administrator requests that wait minimized show as a shield, first on the bar: click it to answer.
- **Auto-hide off**: the bar takes the full width and maximized windows stop above it. Click the screen's far right corner to show the desktop.
- **The bell** shows how many notifications came since you last opened them (they're only counted, never read).
- **Other screens** (Settings > Taskbar > Other screens): a taskbar on your other screens, and a switch for each thing it shows there. To begin with that's the apps and your widgets. The order and sizes are the main taskbar's.
- **Typing**: click into a field in a widget's view (a new task, say) and type; the notch stays closed. Click elsewhere to go back.
- **From the keyboard**: **Win+Alt+J** (Settings > Shortcuts > Taskbar from the keyboard) puts the keyboard on the taskbar. Left and Right move along it, Enter opens, Up shows an app's windows (the arrows then move through them), Shift+F10 opens its menu, 1 to 9 go straight to one of the first nine apps, and Esc goes back to what you were doing. What it's on has a ring around it, and screen readers are given its name.
- **Without the notch**: switch the notch off in Settings > Notch and the taskbar goes on by itself, its widgets too.
- **General**: Auto-hide (the Windows key brings it out with Start; **Auto-hide each screen by itself** sets it for one screen at a time), Open on hover, three sizes. Off until you want them: **Solid bar when a window is maximized** (in Islands, Floating and Bare), **Volume with the wheel** (turn the wheel over an app for only its volume) and a **Show-desktop button** (in the new styles).
- **Theme**: the same as the notch, or the taskbar's own: every theme, Liquid Glass and your own colours, just like the notch's. **Colours from your wallpaper** takes a deep shade of its strongest colour; the picture stays on your PC.
- A widget works even when its feature's notch panel is hidden: the notch and the taskbar are separate.

## Nookly Ambience (optional, beta)

Weather on your desktop: snow, rain, cherry blossom petals, autumn leaves or blowing sand, falling over the desktop and settling on the top edges of your windows. It comes with Nookly, switched off: turn it on with the switch at the top left of **Settings > Ambience**. Until then nothing of it runs. It's in **beta**: it works, and it's still being tuned.

<img src="images/settings-ambience.png" alt="Settings > Ambience">

- **What falls** (pick one or more): **Snow** settles and piles up on window tops, rounds off at the corners, and once an edge is full it pushes outward and slides off the corners now and then; it melts away slowly. **Rain** falls in streaks along the wind, splashes, and leaves a thin film of water along the edges that runs round the corners, trickles down the windows' sides and drips off the bottom. **Petals** flutter down rocking to and fro and come to rest on edges for a while. **Leaves** swing and tumble down in autumn colours. Both stack where they meet, slip off round the corners, slide along in the wind, and a strong gust lifts them off again. When many lie there, the ones that landed longest ago fade away, and new ones keep falling. **Sand** falls straight down in still air and blows across in the wind, and piles up where it settles.
- **Together** they act on each other: rain turns snow to slush and melts it, darkens sand and holds it down in the wind, and makes petals and leaves stick or float along; sand that falls on snow lies in it and is left when the snow melts; snow and sand cover the petals and leaves lying there.
- **How much**: Light, Normal or Heavy.
- **Wind**: Still, from the left, from the right, or **Stormy** (strong gusts that turn about now and then). Snow and petals go with the wind almost at once; rain bends with it slowly. Stormy wind also blows settled snow and dry sand along the edges and off the end.
- **Settles on window edges**: things land on the edges of your windows, the taskbar (Nookly's or Windows', while it shows) and the notch where it has a top. Off: they fall past. Drag a window slowly and what lies on it goes along; drag it fast and it's shaken off. Close or minimize it and it falls.
- **Only over the desktop** (on): falling things are drawn only over the desktop, never across your windows; what lies on the edges still shows. Off: some of them fall in front of your windows too, and the rest still settle on the edges. Nookly's own windows, the taskbar and open menus are always kept clear.
- **Your pointer stirs it** (on): move through it and things get out of your way (rain breaks on your pointer, and it's dry under it); click and a gust blows out from it; move along an edge and what lies there is pushed ahead of your pointer: snow and sand into a heap, petals and leaves together, water in a wave. Push it over the end and it flies off the corner, further the faster you push. Your clicks always go to the app under the pointer as usual: Ambience never takes a click.
- **Rests in full screen** (on): while a game, a video or a presentation fills a screen, nothing is drawn or worked out there (nor while your PC is locked). **Rests on battery** (off): stops while your PC is unplugged.
- **30 fps · lighter** or **60 fps · smoother**.
- It covers every screen. Each screen has its own; how much falls follows its size.

**What it costs**: a little CPU while things fall: about 1% of a 12-thread PC for heavy snow on two screens at 60 fps, less with the lighter settings. Like a moving wallpaper, it keeps your graphics chip a little busier while things are moving; once everything has settled and nothing moves, it draws nothing. Its graphics memory is given back a few seconds after the effects are off or hidden. Fewer effects, Light, 30 fps and the rest switches keep it lowest.

## Uninstalling

<img src="images/windows.png" alt="Nookly's own install, uninstall, About and tray menu windows">

- **Settings > Apps > Nookly > Uninstall**, as usual, or **Uninstall Nookly...** in the tray icon's menu. Both open Nookly's own uninstall window.
- It asks (with a switch to delete your data too), closes Nookly and its taskbar (Windows' own comes back), takes it out of startup, disconnects Hermes, Claude Code and Codex, removes the Start menu and desktop shortcuts and the Apps entry, then removes the app. From a command line: `nookly.exe --uninstall` (`--keep-data`, `--quiet`).
- Screenshots in Pictures\Screenshots are never deleted.

## Updates

Nookly checks for a new version shortly after it starts and then twice a day: the Store's Nookly asks the Microsoft Store, the one from GitHub asks GitHub. When there is one, the notch shows **Update available**:

- **Update** installs it (through the Store, or with the installer from GitHub) and starts the new version, with the taskbar and Ambience in it. Your data and settings stay.
- **Later** closes the message. Settings keeps a green dot and an **Update to** button in General until you update, so you're not asked over and over. An important fix is offered again once a day.
- **Skip** ignores that version (newer ones are still offered).

To check yourself, open Settings and click **Check for updates**. The check only asks GitHub for the latest release number; nothing about you is sent. If GitHub is busy or you're offline, it tries again within the hour. Before running a downloaded update, Nookly checks it against the fingerprint (SHA-256) GitHub publishes for it.

## Troubleshooting

- **Nothing in Now playing.** Make sure the player shows up in the Windows media overlay (press a media key and look at the volume flyout).
- **The notch disappeared.** It hides while a full-screen game, video or presentation is running, and comes back as soon as you leave it. Reminders that arrive meanwhile wait and show (with their sound) when it returns.
- **It opens when I reach for my tabs.** Switch to the Compact, Pill or Hidden style, or move it to another edge.
- **Found a bug or have an idea?** Open an [issue](https://github.com/banulalakwindu/Nookly/issues/new/choose); the form asks for what helps.
- **Lyrics not available.** The song is not on LRCLIB yet, or the title from the player is too unusual to match.
