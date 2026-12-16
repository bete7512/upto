# Changelog

All notable changes to Upto are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.2] - 2026-12-16

### Added

- Click an app to see only that app: its pages or windows with the time for each,
  and every visit.

### Changed

- "Mood" is now called "Check-in", because it's only what you tell Upto. The command
  is `upto checkin`; `upto mood` still works.

### Fixed

- Saying how you feel again within 10 minutes now replaces the last answer, instead
  of saving every click. The window shows which one is saved.
- VS Code installed as a snap is no longer called "Code code". Days already
  recorded are corrected too.

## [0.1.1] - 2026-12-16

### Added

- A "Start when I log in" setting, off until you turn it on. Also
  `upto autostart on` and `off`.

### Fixed

- Watching a video on one screen while the last window you clicked is on another
  no longer counts as away. The time goes to the app that plays the video. Linux
  only for now.
- The tray icon now appears even if Upto starts before the top bar does.

### Changed

- Upto now has a license: MIT.

## [0.1.0] - 2026-12-16

First version.

### Added

- A recorder that notes the app and window in use, time without keyboard or
  mouse, the lock screen, sleep, computer starts, and what is playing. It only
  runs when you start it, and shows an icon while it does.
- A window with your day: a timeline, time per app, what you listened to and
  watched, and a mood check-in. Any entry can be deleted.
- Active, watching and away time, with limits you can change.
- Pause, private apps, and no titles from private browser windows.
- Commands: `upto run`, `today`, `mood`, `pause`, `resume`, `status` and `stop`.
- Packages for Linux (X11), macOS and Windows. The macOS and Windows versions
  haven't been tried on real computers yet.

[Unreleased]: https://github.com/bete7512/upto/compare/v0.1.2...HEAD
[0.1.2]: https://github.com/bete7512/upto/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/bete7512/upto/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/bete7512/upto/releases/tag/v0.1.0
