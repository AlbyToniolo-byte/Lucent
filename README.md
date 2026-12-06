# Lucent

A floating widget dock that replaces the Windows 10/11 taskbar (x64).

Pinned and open apps, built-in search, music, calendar, weather, AI usage, system stats, volume and clock in one bar, with liquid glass, live window previews and a music player you can pull off the dock.

Fork of [Ayoub-Yone/Lucent](https://github.com/Ayoub-Yone/Lucent) (formerly WinGlass).

![The Lucent bar at the bottom of the screen](docs/lucent-dock.png)

<p align="center"><img src="docs/gifs/dock-magnify.gif" alt="Hovering the app icons magnifies them" width="480"></p>

> The animations below were recorded from Lucent's own interface with sample data (music, calendar, weather and usage figures are not real).

## Install

1. Download `Lucent_<version>_x64-setup.exe` from the latest [release](https://github.com/AlbyToniolo-byte/Lucent/releases/latest), under **Assets**.
2. Run it. The app is not signed: if SmartScreen warns you, click **More info**, then **Run anyway**.
3. The bar appears at the bottom of the screen. Press **Ctrl + Alt + Shift + R** at any time to get the Windows taskbar back.

## Contents

- [The dock](#the-dock)
- [Music and the detachable mini-player](#music-and-the-detachable-mini-player)
- [Search](#search)
- [Widgets](#widgets)
- [Themes and customization](#themes-and-customization)
- [Automations](#automations)
- [Keyboard shortcuts](#keyboard-shortcuts)
- [Supported systems](#supported-systems-x64), [Good to know](#good-to-know), [Build from source](#build-from-source), [Antivirus transparency](#antivirus-transparency)

## The dock

<table>
<tr>
<td width="50%" valign="top"><img src="docs/gifs/window-previews.gif" alt="Window previews when hovering a running app"><br><b>Live window previews.</b> Hover a running app to see one thumbnail per window. Click one to focus it (minimized windows are restored), the × closes it.</td>
<td width="50%" valign="top"><img src="docs/gifs/start-menu.gif" alt="The Lucent menu opened from the start button"><br><b>Lucent menu.</b> The start button (or the Windows key) opens app search, up to 12 pinned apps, Wi-Fi, Bluetooth, Hotspot, microphone, Night light, Do Not Disturb and power options.</td>
</tr>
<tr>
<td valign="top"><img src="docs/gifs/context-menu.gif" alt="Right-click menu of a widget with its size submenu"><br><b>Right-click menus.</b> Resize or remove a widget, add widgets, open Settings, report a bug, or restore the Windows taskbar and quit.</td>
<td valign="top"><img src="docs/gifs/widget-picker.gif" alt="The widget picker with live previews"><br><b>Widget picker.</b> Searchable, by category, with live previews of each widget in its sizes (1×1, 2×1, 3×1).</td>
</tr>
</table>

- **Pinned and running apps** with focus dots and macOS-style magnification (the hovered icon grows, its neighbours shrink so the bar keeps its width).
- **App menu** (right-click an icon): new window, run as administrator, open file location, browser profiles, recent items, close, end task, pin or unpin, pin to the Lucent menu.
- **Drag to arrange**: drag an icon or a widget sideways to reorder it; drag the bar up or down to snap it to the top or bottom edge.
- **Position**: bottom, top, left or right; floating capsule or full-width bar; distance from the edge (0–48 px).
- **Auto-hide**: the bar slides away when the cursor leaves and comes back at the edge of any screen.
- **Windows and the dock**: float over windows, or reserve space so maximized windows stay clear of it.
- **Fullscreen**: the bar hides in front of a fullscreen game or video; hold the cursor still at the edge to peek at it.
- **Multiple monitors**: the dock follows the cursor to other screens, or stays pinned to the one you choose.
- **Live Island**: a small pill springs out of the bar for a moment when the track changes or a USB drive is plugged in or removed.
- **Window animations** (optional): minimize and restore with Genie, Spatial Pop, Crystal Glide or Windows 11 style, at three speeds.
- A **show desktop** strip at the end of the bar, like Windows.

## Music and the detachable mini-player

<table>
<tr>
<td width="34%" valign="top"><img src="docs/gifs/widget-media.gif" alt="The Now Playing flyout with a large cover"><br>Click the <b>Now Playing</b> tile for a large cover, controls and a seek bar. It works with any app that reports to Windows media controls.</td>
<td width="66%" valign="top"><img src="docs/gifs/mini-player-detach.gif" alt="Dragging the music tile off the dock into a floating mini-player, then double-clicking it to put it back"><br><b>Pull the player off the dock.</b> Drag the Now Playing tile up out of the bar (or use <b>Detach to desktop</b> in its flyout): it becomes a small floating player you can put anywhere on the desktop.</td>
</tr>
</table>

- The mini-player shows the cover, title and previous / play-pause / next buttons, tinted with the cover's colours.
- Drag it anywhere (not on the buttons); its spot is remembered, and kept on screen if a monitor is unplugged.
- **Put it back** in the dock: double-click it, click the × that appears on hover, or drop it on the bar.
- **Music ambiance** (optional): colours from the cover art tint the glow behind the bar.

## Search

<table>
<tr>
<td width="50%" valign="top"><img src="docs/gifs/search-calc.gif" alt="Calculator and unit conversion in the search"><br>Calculator and unit conversions right in the bar. Enter copies the result.</td>
<td width="50%" valign="top"><img src="docs/gifs/search-apps.gif" alt="Searching apps and open windows"><br>Apps, open windows and a web search, chosen with the arrow keys.</td>
</tr>
</table>

- **Apps** from the Start menu, desktop shortcuts and App Paths, with fuzzy matching and one typo tolerated.
- **Paths and files**: type a path (`C:\Projects`, `%APPDATA%`) to list a folder, or `/name` to search files in your profile.
- **Calculator** (`+ - * / ^ !`, percentages, `sqrt`, `sin`, `log`, `pi`...) and **unit conversions** (length, mass, time, data, speed, temperature), e.g. `5 km to mi`.
- **Open windows** by title, and **clipboard** texts when the Clipboard widget is on the dock.
- **System actions**: Lock, Sleep, Restart, Shut down, New desktop. Type `kill` to list apps that stopped responding.
- **URLs** open directly; anything else gets a web search.
- **Ctrl + Shift + Enter** runs the selected app as administrator. **Alt + Space** can open the search from anywhere (Settings).

## Widgets

<table>
<tr>
<td width="50%" valign="top"><img src="docs/gifs/widget-calendar.gif" alt="Calendar month view and agenda"><br><b>Calendar</b>: month grid, agenda and quick add, from ICS feeds and local events.</td>
<td width="50%" valign="top"><img src="docs/gifs/widget-system.gif" alt="System monitor flyout"><br><b>System monitor</b>: CPU, RAM, GPU, network and disks over the last minute.</td>
</tr>
<tr>
<td valign="top"><img src="docs/gifs/widget-weather.gif" alt="Weather forecast flyout"><br><b>Weather</b>: hourly and 7-day forecast (Open-Meteo).</td>
<td valign="top"><img src="docs/gifs/widget-volume.gif" alt="Volume flyout with output devices and per-app mixer"><br><b>Volume</b>: output device and per-app mixer.</td>
</tr>
<tr>
<td valign="top" colspan="2" align="center"><img src="docs/gifs/widget-ai-usage.gif" alt="Claude usage limits flyout" width="365"><br><b>AI usage</b>: session, weekly and model limits with reset times.</td>
</tr>
</table>

58 widgets, each in one or more sizes:

| Category | Widgets |
|---|---|
| Apps | Pinned & running apps |
| AI usage | Claude, ChatGPT / Codex, Gemini, Grok, DeepSeek, GLM |
| Media | Now Playing, Image Frame (picture, GIF or WebP) |
| Productivity | Calendar, Day Timeline, Screen Time, Pomodoro, Todos, Quick Notes, Clipboard history, File Shelf |
| Revenue | Stripe, Polar, Dodo Payments, DataFast |
| Social | Gmail, X, YouTube, Instagram, TikTok, Steam Friends |
| Developer | GitHub (contribution heatmap, notifications), LeetCode, API Counter (any JSON endpoint) |
| System | Quick Toggles, CPU, Memory, GPU, CPU temperature, Network, Battery, Free storage, Top CPU, Top RAM, Microphone, Hidden tray icons, USB eject, Brightness (laptop and DDC/CI monitors), Volume, Keyboard layout, Virtual desktops, Razer mouse battery, Tapo LED strip |
| Utilities | Search, Clock, World Clocks, Stopwatch, Weather, Prayer Times, Sunrise & Sunset, Recently opened, Quick folders |

## Themes and customization

<p align="center"><img src="docs/themes.png" alt="The left half of the dock in each of the 14 themes, with the theme name" width="800"></p>

- **14 themes**: iOS Liquid Glass, Matte Liquid Glass, Frost White, Beige, Pure OLED Black, Fully transparent, Obsidian Black, Cobalt Blue, Deep Purple, Deep Teal, Pearl, Rose Pink, Tangerine Orange, Cerulean Blue.
- **Liquid glass**: the bar refracts what is behind it, live. Six one-click styles, eight tints, frost, refraction, corner radius and bulge. (\*Live glass needs a real desktop, so in the image and animations above it shows its frosted fallback.)
- **Sizes**: extra small, compact, medium, large. **Clear mode** drops the bar background and keeps each widget's capsule.
- **Start button**: right-click it to use your own image or GIF, as a square icon or a wide banner.
- **Recipes**: export or import the layout and appearance in one `.lucent-recipe.json` file.
- **Custom CSS** in Settings, for anything else.
- **14 languages**: English, French, Spanish, German, Italian, Portuguese, Dutch, Turkish, Russian, Japanese, Korean, Chinese, Arabic and Persian (right to left).

<table>
<tr>
<td width="50%" valign="top"><img src="docs/setup-wizard.png" alt="Setup wizard"><br>A setup wizard on first run: language, glass style, dock, window motion.</td>
<td width="50%" valign="top"><img src="docs/settings.png" alt="Settings window"><br>Settings, with search (<b>Ctrl + K</b>).</td>
</tr>
</table>

## Automations

Optional, in Settings › Automations:

- **Pre-meeting pause**: a few minutes before a calendar event, the music pauses and a toast opens the meeting.
- **Renewal reminder**: a toast before events whose title contains your keywords.
- **AI limit warning**: a warning when a provider's usage passes your thresholds, with an estimate of when it runs out.
- **Revenue milestones**: a toast when revenue crosses each milestone you set.
- **Prayer alerts** from the Prayer Times widget (Mawaqit or city).

Do Not Disturb silences them.

## Keyboard shortcuts

| Keys | Action |
|---|---|
| **Ctrl + Alt + Shift + R** | Restore the Windows taskbar |
| **Ctrl + Alt + Shift + B** | Take a bug-report snapshot |
| **Windows key** | Open or close the Lucent menu (or the search, see Settings). A lone press no longer opens the Windows Start menu |
| **Alt + Space** | Open the search (off by default) |
| **↑ / ↓**, **Enter**, **Esc** | Move in, open and close search results, menus and flyouts |
| **Ctrl + Shift + Enter** | Run the selected search result as administrator |
| **Ctrl + K** | Search the settings |

## Supported systems (x64)

- **Windows 11** and **Windows 10**: every feature. Live liquid glass needs Windows 10 version 2004 or later; on older builds the dock keeps a frosted surface.
- **Windows 8.1**: experimental, not yet tested on a real PC. The dock starts with the frosted surface. It needs the WebView2 runtime (version 109, the last one for Windows 8.1) and the Universal C Runtime update (KB2999226).

## Verify the download

On each release page, GitHub shows the SHA-256 of every file next to its name. Compare it with:

```powershell
Get-FileHash .\Lucent_*_x64-setup.exe -Algorithm SHA256
```

## Good to know

- **Ctrl + Alt + Shift + R** restores the Windows taskbar at any time (also: right-click the dock › "Restore and quit").
- Automatic updates: the app checks GitHub Releases for new versions (no other data is sent).
- No telemetry. Your data stays in `%APPDATA%\lucent`.
- **Coming from WinGloss or WinGlass** (the former names): installing Lucent removes the old app, and the first start copies your settings, layout, pinned apps and images from `%APPDATA%\wingloss` (or `%APPDATA%\winglass`). The old folder stays as a backup.

## Build from source

Requirements: Windows 10/11 x64, Node 20+, Rust stable (MSVC), WebView2.

```bash
npm ci
npm run build                       # TypeScript check + bundle
cd src-tauri && cargo test --lib    # backend tests
cd .. && npm run tauri build        # NSIS + MSI installers in <target>/release/bundle/
npm run tauri dev                   # run in development
```

Standard release profile (`opt-level = "z"`, thin LTO, stripped symbols), no packer and no unusual linker options. The executable embeds a Windows manifest: `asInvoker` (never admin rights) and the supported Windows versions.

Stack: Tauri v2 (Rust, `windows` crate), React 19, TypeScript, Tailwind CSS v4, WebGL2.

## Antivirus transparency

An unsigned NSIS installer is sometimes flagged by one or two antivirus heuristics (false positive). These are the sensitive system APIs Lucent uses, and why:

| API | Why | When |
|---|---|---|
| DXGI desktop duplication + `WDA_EXCLUDEFROMCAPTURE` | The liquid glass shows what is behind the dock. Frames stay in memory, never saved or sent. | Liquid glass theme or Settings open, Windows 10 2004+ |
| `SetWinEventHook` (out of process) | Know which window comes to the foreground, to hide the dock in front of a fullscreen game. | Always |
| `SetWindowsHookEx(WH_MOUSE_LL)`, read-only | Spot a click on a window's Minimize button for the window animation. | Only when window animations are on |
| `SendInput` | Ctrl+V to paste a clipboard item back, media keys, Windows key. | On a user click |
| `AddClipboardFormatListener` | Clipboard history. Copies from password managers are ignored. | Only with the Clipboard widget |
| Registry `NotifyIconSettings` / `TrayNotify\IconStreams` | List the hidden notification-area icons. | When the ^ chevron opens |
| SetupAPI, `DeviceIoControl` (disk number), `CM_Request_Device_EjectW` | List USB sticks and drives, "Safely remove hardware". Nothing is forced: a drive in use is refused. | Only with the Eject USB widget |

Lucent never reads or writes another process's memory, injects no code and creates no remote threads. Network: GitHub Releases (updates) and the services you configure (Open-Meteo weather by default). No telemetry.

## Code signing policy

The installers are built by GitHub Actions from this public repository (`.github/workflows/release.yml`). Automatic updates are signed with a dedicated key; this fork's releases are published by AlbyToniolo-byte with its own key.

Lucent collects no personal data and contains no malicious code.

## Credits

See [CREDITS.md](CREDITS.md). License: [MIT](LICENSE).
