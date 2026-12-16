# Upto

**See what you've really been up to on your computer.**

Upto is a private, local-first desktop app that turns your computer use into one
simple timeline: what you opened first, where your time went, what you watched
and listened to, and how you felt. Over time, it helps you understand your
habits, focus and mood.

> **Status: idea stage.** Nothing is built yet. This document describes the plan,
> and feedback is welcome.

## Why

Most of us spend hours a day on a computer and can't say where the time went.
Screen time apps answer "how many hours in Chrome?", but not the questions that
matter more:

- What do I do first when I open my computer?
- When am I actually focused, and what breaks it?
- What do I watch and listen to late at night?
- What do I keep asking AI about?
- Do my habits change when my mood does?

## What a day could look like

A made-up example:

```text
09:55  Computer on
09:57  First app: browser, YouTube (22 min)
10:20  Code editor, project X (1h 45m)
12:10  AI chat: "Go database bug" (30 min, work)
15:00  Mood check-in: 4/5
23:40  Music: 9 songs, mostly sad (48 min)

Focus 4h10 | Entertainment 2h30 | App switches 212
```

After a few weeks, it could also show patterns, such as "your mood is usually
lower the day after you're online past 1am".

## What it tracks

| What | How |
|---|---|
| Computer on, lock and unlock | System events |
| Time per app | The focused window, with idle time left out |
| Keyboard and mouse activity | How much you type, click and scroll, never which keys |
| Music and videos | Title and artist from the media player |
| Websites and searches | A small browser extension |
| AI conversations | The topic, from chat titles or local logs |
| Chats | Who or which channel, never the messages |
| Mood | A one-tap check-in, 1 to 5, once or twice a day |
| Hosts each app connects to | Network events from the system (later version) |

**No screen recording, screenshots or keylogging.** Upto only reads small text
events, so it should stay light. The target is under 50 MB of memory and a few
MB of storage per month.

### When does time count?

Leaving the screen open doesn't count as using it:

- **Active:** you're typing, clicking or scrolling.
- **Watching:** no input, but a video is playing in the window you're on.
- **Away:** no input for 3 minutes and no video playing. Away time starts from
  your last input, so those 3 minutes aren't counted either.

If a video keeps playing for an hour with no input, Upto marks the time after
that as "maybe away", in case you fell asleep. You could change both limits.

## Privacy

This data is very personal, so privacy is part of the design:

- **Local by default.** No account and no cloud. Nothing leaves your computer
  unless you connect an AI and choose what it can see.
- **Encrypted** on disk.
- **Less is better.** Message contents are never stored. For sensitive
  categories, such as adult sites, only the category and duration are saved.
- **You're in control.** Pause at any time, exclude any app or site, delete any
  entry, and have old data removed automatically.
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

## How it would work

```mermaid
flowchart LR
    A[Apps and idle time] --> D[Upto background service]
    B[Music and videos] --> D
    C[Browser extension] --> D
    M[Mood check-in] --> D
    D --> E[(Encrypted local database)]
    E --> G[Timeline and patterns]
    E --> P{Your permissions}
    P --> F[Your AI app, through MCP]
    P --> K[AI provider, with your API key]
```

The plan is a small background service written in Rust, with SQLite for storage.
Time, focus and mood patterns are calculated on your computer and work without
any AI. Connecting an AI adds topics, music mood and written summaries.

The first version targets Ubuntu with GNOME on X11. Wayland doesn't let apps see
the active window, so support for it would come later through a GNOME extension.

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

- [ ] **1. Timeline:** startup, lock, apps, idle time, media and mood check-in
- [ ] **2. Browser extension:** sites, searches, videos and AI chat titles
- [ ] **3. Insights:** focus and mood patterns, plus AI through MCP or your own API
  key, with permissions
- [ ] **4. Network:** which hosts each app connects to
- [ ] **5. Phone:** Android app that syncs over the local network
- [ ] **6. Wearables:** heart rate and sleep, through the phone
- [ ] **7. Maybe later:** limits and blocking, Wayland, other systems

## How is this different?

- [ActivityWatch](https://activitywatch.net) is a mature open source tracker for
  apps, websites and idle time, with Android support, sync and add-ons for media,
  input counts and more. It shows what you did.
- [Synheart](https://synheart.ai) focuses on body and attention signals, such as
  heart rate and typing patterns, on phones and wearables.
- [OpenSnitch](https://github.com/evilsocket/opensnitch) is a per-app firewall for
  Linux.

Upto's goal is to connect what you did with how you felt, and to let you decide
exactly how much of it an AI can see.

## Feedback wanted

1. Would you use this yourself? What would stop you?
2. Which part is the most useful: time, focus, music or mood?
3. Is there anything here you would never want tracked?
4. Would you do a mood check-in every day?
5. What is missing?
