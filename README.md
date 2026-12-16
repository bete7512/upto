<img src="src-tauri/icons/icon.svg" width="104" alt="The Upto logo: a teal ring around a dot">

# Upto

**See what you've really been up to on your computer.**

[![CI](https://github.com/bete7512/upto/actions/workflows/ci.yml/badge.svg)](https://github.com/bete7512/upto/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/bete7512/upto)](https://github.com/bete7512/upto/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Upto is a private, local-first desktop app that turns your computer use into one
simple timeline: what you opened first, where your time went, what you watched
and listened to, and how you felt. Over time, it helps you understand your
own habits and focus.

![A made-up day in Upto](docs/screenshots/day.png)

> **Status: early version.** The timeline works on Ubuntu. Windows and macOS builds
> are new and haven't been tried on real computers yet. Encryption, the browser
> extension and AI are planned. See [what works today](#what-works-today).

## Install

**Linux and macOS**

```sh
curl -fsSL https://raw.githubusercontent.com/bete7512/upto/main/install.sh | sh
```

Or with wget:

```sh
wget -qO- https://raw.githubusercontent.com/bete7512/upto/main/install.sh | sh
```

The script picks the right package for your system (`.deb`, `.rpm` or `.dmg`) and
verifies its checksum. You can also [download `install.sh`](install.sh), read it, and
run `sh install.sh`.

**macOS (Homebrew)**

```sh
brew tap bete7512/upto https://github.com/bete7512/upto
brew trust --cask bete7512/upto/upto
brew install --cask bete7512/upto/upto
```

**Windows (PowerShell)**

```powershell
irm https://raw.githubusercontent.com/bete7512/upto/main/install.ps1 | iex
```

Installs for your user only. No administrator rights needed.

**Manual download**

Get the installer for your system from the
[latest release](https://github.com/bete7512/upto/releases/latest):

| System | File |
|---|---|
| Ubuntu, Debian | `.deb` (amd64 or arm64) |
| Fedora, openSUSE | `.rpm` (x86_64 or aarch64) |
| macOS | `.dmg` (Apple Silicon: `aarch64`, Intel: `x64`) |
| Windows 10/11 | `-setup.exe` |

> **First launch:** the installers are not code-signed yet. On macOS, if the app won't
> open, run `xattr -dr com.apple.quarantine /Applications/Upto.app` (Homebrew and
> `install.sh` do this for you). On Windows, if SmartScreen warns you, choose
> **More info → Run anyway**.

To build it yourself, see [BUILDING.md](BUILDING.md).

## Use

Open Upto and choose **Start recording**. While it records, its icon is in the top bar,
with Pause and Quit. You can close the window and recording continues.

After a restart, Upto records again only if you turn on **Start when I log in** in
Settings. It's off until you do. A pause lasts until you resume or Upto restarts.

To look at one app, click its name. For a browser, you see every page you had open and for
how long.

![Only Google Chrome, on the same made-up day](docs/screenshots/app.png)

There is also a command line:

| Command | What it does |
|---|---|
| `upto run` | Record until stopped |
| `upto today` | Show your day (`--date 2026-12-31` for another) |
| `upto checkin 4` | Save how you feel, from 1 (low) to 5 (great). Choosing again within 10 minutes replaces it |
| `upto pause`, `upto resume` | Take a break from recording |
| `upto status`, `upto stop` | Check or stop the recorder |
| `upto autostart on`, `upto autostart off` | Choose whether it starts when you log in |

Your data is one file. To remove everything, stop Upto and delete its folder:
`~/.local/share/upto` (Linux), `~/Library/Application Support/upto` (macOS) or
`%LOCALAPPDATA%\upto` (Windows).

## What works today

| | Ubuntu (X11) | Windows | macOS |
|---|---|---|---|
| Time per app, idle and lock | Yes | Yes | Yes |
| Window titles | Yes | Yes | If you allow Upto under Accessibility |
| Page titles from Chrome, Chromium | Yes, never from incognito | Not yet | Not yet |
| Page titles from Firefox | Yes, never from private windows | Yes, never from private windows | Not yet |
| Music and videos | Yes | Yes | Not yet |
| Watching a video on another screen than the window in use | Yes | Not yet | Not yet |
| Check-in, timeline, pause, delete | Yes | Yes | Yes |
| Tried on a real computer | Yes | No | No |

- **Wayland isn't supported yet.** On Ubuntu's login screen, choose "Ubuntu on Xorg".
- **The data isn't encrypted yet.** Only your user account can read it, but so can any
  program you run.
- On a Mac, a video counts as "away" after 3 minutes without input, because Upto can't
  see that it's playing.

## Why

Most of us spend hours a day on a computer and can't say where the time went.
Screen time apps answer "how many hours in Chrome?", but not the questions that
matter more:

- What do I do first when I open my computer?
- When am I actually focused, and what breaks it?
- What do I watch and listen to late at night?
- What do I keep asking AI about?
- How do my late nights change the next day?

## What a day could look like

A made-up example:

```text
09:55  Computer on
09:57  First app: browser, YouTube (22 min)
10:20  Code editor, project X (1h 45m)
12:10  AI chat: "Go database bug" (30 min, work)
15:00  Check-in: 4/5
23:40  Music: 9 songs, mostly sad (48 min)

Focus 4h10 | Entertainment 2h30 | App switches 212
```

After a few weeks, it could also show patterns, such as "you switch apps twice as
often the day after you're online past 1am".

## What it tracks

This is the full plan. The [table above](#what-works-today) shows what's ready.

| What | How |
|---|---|
| Computer on, lock and unlock | System events |
| Time per app | The focused window, with idle time left out |
| Keyboard and mouse activity | How much you type, click and scroll, never which keys |
| Music and videos | Title and artist from the media player |
| Websites and searches | A small browser extension |
| AI conversations | The topic, from chat titles or local logs |
| Chats | Who or which channel, never the messages |
| How you feel | Only if you say so: an optional one-tap check-in, 1 to 5 |
| Hosts each app connects to | Network events from the system (later version) |

**No screen recording, screenshots or keylogging.** Upto only reads small text
events, so it stays light: the recorder uses about 10 MB of memory. The window
uses more, but only while it's open.

### When does time count?

Leaving the screen open doesn't count as using it:

- **Active:** you're typing, clicking or scrolling.
- **Watching:** no input, but a video is playing in the window you're on.
- **Away:** no input for 3 minutes and no video playing. Away time starts from
  your last input, so those 3 minutes aren't counted either.

If a video keeps playing for an hour with no input, Upto marks the time after
that as "maybe away", in case you fell asleep. You can change both limits in Settings,
and past days are counted again with the new ones.

## Privacy

This data is very personal, so privacy is part of the design:

- **Local by default.** No account and no cloud. Nothing leaves your computer
  unless you connect an AI and choose what it can see.
- **Encrypted** on disk (planned).
- **Private windows stay private.** If Upto can't tell that a browser window is a
  normal one, it doesn't save the title.
- **Less is better.** Message contents are never stored. For sensitive
  categories, such as adult sites, only the category and duration are saved.
- **You're in control.** Pause at any time, keep any app private and delete any
  entry. Excluding single sites and removing old data automatically are planned.
- **Never hidden.** Upto is always visible while it runs. It's for understanding
  yourself, not for watching someone else.

## Choosing what AI can see

AI is optional, and there would be two ways to connect one:

- **Your AI app, through MCP.** Upto includes a small local MCP server, a standard
  way for AI apps such as Claude to ask other programs for data. You could then
  ask "how was my week?" in the app you already use.
- **Your own API key.** Upto calls the AI itself, for example to write a summary
  every evening. The key is kept in your system's password store, and you pay the
  AI provider directly.

The same permissions apply to both. Everything starts **off**. You choose a level for each kind of data:

| Level | What the AI gets | Example for music |
|---|---|---|
| Off | Nothing, and it isn't told the data exists | |
| Totals | Only sums and averages | "Music: 48 min" |
| Details | Single entries | "Song X, 23:40" |

- **Upto enforces the choice, not the AI.** Blocked data is never sent.
- **Time limit:** for example, only the last 7 days.
- **Access log:** see what was read and when, and disconnect at any time.
- **Sensitive categories** can never go above totals.

Whatever you allow goes to the AI you connect. With an online AI, that data
leaves your computer. With a local model, it doesn't.

## What it can't know

- **Mood can't be read from activity alone.** Sad music doesn't always mean you
  feel sad. That's why there is a check-in, and why Upto shows patterns, not
  conclusions.
- **Labels can be wrong**, especially for lesser-known songs. You can correct
  them.
- **It isn't a medical tool** and doesn't diagnose anything.

## How it works

```mermaid
flowchart LR
    A[Apps, idle time and lock] --> D[Recorder]
    B[Music and videos] --> D
    C[Browser extension, planned] -.-> D
    D --> E[(Local database)]
    M[Check-in] --> E
    E --> G[Timeline]
    E -.-> P{Your permissions, planned}
    P -.-> F[Your AI app, through MCP]
    P -.-> K[AI provider, with your API key]
```

Two small Rust programs share one SQLite file. The recorder runs in the
background. The window, made with Tauri, only runs while it's open. Neither
connects to the internet.

The database keeps plain facts, such as "this window from 10:20 to 10:45". What
counts as active or away is worked out when you look, on your computer and
without any AI. Connecting an AI would add topics, music mood and written
summaries.

## Later: your phone too

Your computer is only half of the story, so a later version would add a phone
app and show both devices in one timeline.

1. **Pair once** by scanning a QR code shown on the desktop.
2. **The phone keeps its own log** while you're away from home.
3. **It syncs directly** to your computer when both are on the same network,
   encrypted, with no cloud in between. Only paired devices can connect.

Android would come first, because it lets an app read time per app and what is
playing, once you give permission. iPhone is much more restricted and may never
offer the same detail.

## Roadmap

- [x] **1. Timeline:** startup, lock, apps, idle time, media and check-in
- [ ] **Next:** encryption, and keyboard and mouse counts
- [ ] **2. Browser extension:** sites, searches, videos and AI chat titles
- [ ] **3. My Patterns:** focus, late nights, music and where time goes, with labels
  from an AI you connect and only the data you allow
- [ ] **4. Network:** which hosts each app connects to
- [ ] **5. Phone:** Android app that syncs over the local network
- [ ] **6. Wearables:** heart rate and sleep, through the phone
- [ ] **7. Maybe later:** limits and blocking, Wayland

## How is this different?

- [ActivityWatch](https://activitywatch.net) is a mature open source tracker for
  apps, websites and idle time, with Android support, sync and add-ons for media,
  input counts and more. It shows what you did.
- [OpenSnitch](https://github.com/evilsocket/opensnitch) is a per-app firewall for
  Linux.

Upto's goal is to connect what you did with how you felt, and to let you decide
exactly how much of it an AI can see.

## Feedback wanted

1. Would you use this yourself? What would stop you?
2. Which part is the most useful: time, focus, music or patterns?
3. Is there anything here you would never want tracked?
4. Would you check in with how you feel every day?
5. What is missing?

## License

[MIT](LICENSE)
