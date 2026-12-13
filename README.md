# Pulse

![The Pulse wallpaper: a glass clock, world clocks and the orb over a space scene](docs/screenshot.png)

A live wallpaper for Windows: a large glass clock, date, world clocks, a daily quote over animated
scenes, and Pulse, a glowing orb you can ask questions.

## Requirements

- **Windows 11**, 64-bit. Other versions of Windows have not been tested.
- **[Claude Code](https://code.claude.com/docs/en/setup)**, installed with its native installer and signed in.
  Pulse needs `claude.exe`. Questions count against your own plan's limits.
- **Rust** and the **Microsoft C++ Build Tools**, to build Pulse.
- **A microphone** and Windows' **English (United States) speech recognition**, for the wake word. Typing works
  without them.
- **A few GB of free disk space** for the build, the speech model and the voice.

## Download and install

Open **PowerShell** and do these once.

1. Install the build tools. Skip any you already have.

       winget install Rustlang.Rustup
       winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"

2. Install Claude Code, then run it once to sign in.

       irm https://claude.ai/install.ps1 | iex
       claude

3. Close PowerShell and open it again, so it finds the new programs.

4. Download Pulse. Either press **Code > Download ZIP** at the top of this page and unzip it, or, with
   [Git](https://git-scm.com/) installed, clone it:

       git clone https://github.com/lukewind32/pulse.git pulse

5. Go into the folder that contains `install.ps1` and run it:

       cd pulse
       powershell -ExecutionPolicy Bypass -File .\install.ps1

The first install builds Pulse, then downloads the Whisper speech engine and model (about 500 MB) and the Kokoro
natural voice and its engine (about 350 MB), checking each against a known fingerprint. It installs for your
account only, needs no administrator rights for Pulse itself, starts Pulse, and sets it to start with Windows.

## First steps

1. Look for the glowing orb on your desktop and the Pulse icon near the taskbar clock.
2. Click the orb and type a question, or say **"Pulse"**, wait for "Listening", and ask.
3. Double-click the tray icon for settings: your city for weather, world clocks, calendar link, voice and more.
4. **Decide what Pulse may do.** Using your files, apps and games is **on** to begin with; untick it in settings
   if you only want to ask questions. Seeing the screen and controlling apps is **off**; tick it in settings to
   let Pulse play music in Spotify, arrange windows and operate other programs.

## Update

Download the new version (or run `git pull` in the folder), then run `install.ps1` again. Your settings are kept.

## Uninstall

This stops Pulse and removes the program and its startup entry:

    powershell -ExecutionPolicy Bypass -File .\install.ps1 -Uninstall

Your settings stay in `%APPDATA%\Pulse`. Delete that folder and `%LOCALAPPDATA%\Pulse` to remove everything.

## Privacy

- Speech is turned into text on your PC, and recordings are deleted right after.
- Your questions, the files you drop on Pulse, and whatever it reads or sees to carry out a request are sent to
  Claude through your own Claude Code. Pulse never handles your sign-in.
- Weather sends the chosen city's coordinates to Open-Meteo. A calendar link is fetched from your calendar provider.

## Troubleshooting

- **"Claude Code was not found":** install it as in step 2, run `claude` once, then restart Pulse.
- **The wake word does nothing:** check that Windows allows desktop apps to use the microphone (Settings >
  Privacy & security > Microphone), and that English (United States) speech is installed (Settings > Time &
  language > Speech).
- **The build fails mentioning `link.exe`:** the C++ Build Tools from step 1 are missing.
- **The taskbar stays hidden:** run `restore-taskbar.ps1`.

Pulse is a personal project. It is not made or endorsed by Anthropic, Microsoft or Spotify.

## Using Pulse

- **Ask by typing:** click the orb on the desktop (or run `Pulse.exe --pulse`, handy for a shortcut key).
- **Move the box:** drag it by its title bar; it reopens there. Double-click the title bar to put it back.
- **Open from anywhere:** Ctrl+Shift+Space opens or closes the box.
- **Timers and reminders:** "set a timer for 10 minutes", "remind me at 7pm to call home". The next one
  counts down in the corner. They ring only while Pulse is running; missed ones ring when it starts.
- **To-do list:** "add laundry to my list". Say it's done, or click its circle on the wallpaper.
- **Focus:** "focus for 25 minutes". The background dims and slows, and reminders wait until it ends.
- **Spotify:** asking for an artist, song or genre starts playing it. Pulse presses Play in the Spotify app,
  the way you would; it does not use Spotify's developer platform.
- **The orb** ripples while listening, spins while thinking and moves with Pulse's voice.
- **Good morning:** say it for a short briefing of weather, calendar and reminders.
- **Ask by voice:** say "Pulse" (or "Hey Pulse"), wait for the box to show "Listening", then ask. It keeps
  listening for follow-ups until you close the box, say "goodbye", say "thanks" (the box stays open), type, or stay quiet for 3 minutes.
  Start talking while it speaks to interrupt.
- **Settings:** double-click the tray icon near the taskbar clock, or right-click it.
- **Microphone off:** right-click the tray icon and untick "Listen for Pulse".

## Glass taskbar

Replaces the Windows taskbar with a dock on the main screen that slides up when the pointer touches the
bottom edge. It has Start, Search, your pinned and open apps, Pulse, quick settings and the clock. Click an app
to open, switch to or minimize it; right-click for its windows. The arrow button shows the real taskbar for
background-app icons. It has no thumbnails, jump lists or badge counts, and pins are changed on the real taskbar.

The Windows taskbar comes back when Pulse quits, or when you switch to it (the Taskbar slider in settings, or Pulse's tray menu).
If it is ever left hidden, run `restore-taskbar.ps1`.

Hover over an open app on the dock to see pictures of its windows (refreshed about once a second; a
minimized window has none). Scroll over the sound button to change the volume. Drag an app to move it;
this changes the dock's order only, not the real taskbar's.

## Routines, countdowns and dropped files

- **Routines** (settings): say or type a routine's name, such as "game time". Steps are app names, https
  addresses, "play music", "pause music", "focus 25" or "lock".
- **Window arranging:** "put Chrome on the left and Discord on the right" (needs screen control on).
- **Countdowns:** add them in settings or ask Pulse.
- **Drop a file** on the orb or Pulse's box to ask about it: pictures, PDFs, Word documents and text files.
  Its contents are sent to Claude, and file, app and screen actions are off while it is attached.

## Ambient sounds, photos and the system monitor

Ambient sounds are off until you switch them on (settings or the tray menu). They are generated on the
spot, play from the main screen, and go quiet for other audio, Pulse's box and full-screen games. For your
own backgrounds, choose "My photos" and put pictures in the folder it opens. The CPU, memory and graphics
rings can be switched off in settings.

## Closing Pulse

Use **Quit Pulse** at the bottom of settings, or in the tray menu. Start it again from the Start menu.

## Playing music

"Play some Daft Punk" or "play 2000s hip hop" opens Spotify's search and presses Play on the top result
(this needs screen control switched on). Pulse then waits for its wake word, so it does not answer the lyrics.

## Desktop icons

Icons are hidden until you point at the tab in the top-left corner of the main screen, and hide again shortly
after the pointer leaves them. Nothing is moved or deleted. They come back when Pulse quits; turn hiding off
in settings.

## Live extras

- **Weather** comes from [Open-Meteo](https://open-meteo.com/) (free for personal use), which receives the
  chosen city's coordinates. Clouds, rain and snow appear on every scene except space.
- **Calendar:** paste your private iCal link in settings. Pulse reads it every ten minutes.
- **Now playing** shows whatever Windows reports (Spotify, a browser…), with clickable controls.
- **Full screen:** while a game or video fills the screen, the wake word is ignored.

## What Pulse can do on your PC

Find, open, rename and move files; open apps; launch and close Steam games; open Settings; and see and
operate other apps (click, type, keys, scroll, close). It asks before deleting (which
goes to the Recycle Bin) and before opening or creating program files. It works only inside your user folder.
What it did is listed in `%LOCALAPPDATA%\Pulse\actions.log`. Turn all of this off in settings.

## Code

| File | What it does |
|---|---|
| `src/main.rs` | Windows, tray icon, settings, the orb and question box |
| `src/desktop.rs` | Placing the window behind the desktop icons, mouse checks |
| `src/claude.rs` | Asking Claude through Claude Code |
| `src/voice.rs` | Wake words and speech to text |
| `src/dock.rs`, `src/apps.rs` | The glass taskbar, and the list of apps on it |
| `src/guard.rs` | Puts the taskbar and icons back if Pulse is ended suddenly |
| `src/tts.rs` | The natural voice |
| `src/actions.rs`, `src/mcp.rs` | What Pulse can do on the PC, and how Claude calls it |
| `ui/wallpaper.js` | Clock layout and the glass shader |
| `ui/panel.html` | The question box |
| `ui/scenes.js` | The animated backgrounds |
| `ui/astro.js`, `ui/places.js` | Real sun and moon positions |
| `ui/quotes.js` | Daily quotes (`text\|author`, one per line) |
| `ui/settings.html` | Settings window |

To preview a scene in a browser, open `ui/wallpaper.html?bg=desert&t=10:28`.

## Licence

Pulse's own code is released under the [MIT licence](LICENSE). The speech engines, models and voice that the
installer downloads are not part of this repository and keep their own licences.
