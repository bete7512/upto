// The commands in src-tauri/src/main.rs. Times are milliseconds since 1970.
import { invoke } from "@tauri-apps/api/core";

export type State = "active" | "watching" | "maybe_away" | "away" | "locked" | "asleep" | "paused";

export interface Segment { start: number; end: number; state: State; app: string | null }
export interface Amount { name: string; ms: number }
export interface Entry { start: number; end: number; app: string; ms: number; titles: Amount[] }
export interface Mood { id: string; at: number; score: number }

export interface Label {
  app: string;
  title: string | null;
  artist: string | null;
  category: string | null;
}

export interface MediaItem extends Label { first: number; ms: number }

export interface Day {
  date: string;
  from: number;
  to: number;
  boots: number[];
  first_app: Entry | null;
  totals: { active_ms: number; watching_ms: number; maybe_away_ms: number; away_ms: number; media_ms: number };
  apps: Amount[];
  segments: Segment[];
  entries: Entry[];
  media: MediaItem[];
  moods: Mood[];
}

export interface Status { paused: boolean; playing: Label[] }

export interface Settings {
  away_after_min: number;
  video_limit_min: number;
  browser_titles: boolean;
  private_apps: string[];
}

export const api = {
  day: (date: string | null) => invoke<Day>("get_day", { date }),
  status: () => invoke<Status | null>("get_status"),
  setPaused: (paused: boolean) => invoke<Status | null>("set_paused", { paused }),
  start: () => invoke<Status>("start_recorder"),
  addMood: (score: number) => invoke<void>("add_mood", { score }),
  deleteMood: (id: string) => invoke<void>("delete_mood", { id }),
  deleteApp: (name: string, from: number, to: number) => invoke<void>("delete_app", { name, from, to }),
  deleteMedia: (m: MediaItem, from: number, to: number) =>
    invoke<void>("delete_media", { name: m.app, title: m.title, artist: m.artist, from, to }),
  settings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  autostart: () => invoke<boolean>("get_autostart"),
  setAutostart: (on: boolean) => invoke<void>("set_autostart", { on }),
};
