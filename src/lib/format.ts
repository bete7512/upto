import type { Label, State } from "./api";

export const MINUTE = 60_000;
export const HOUR = 60 * MINUTE;

export function duration(ms: number): string {
  const m = Math.floor(ms / MINUTE);
  if (m < 1) return `${Math.floor(ms / 1000)}s`;
  if (m < 60) return `${m}m`;
  return `${Math.floor(m / 60)}h ${String(m % 60).padStart(2, "0")}m`;
}

export function clock(ms: number): string {
  return new Date(ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
}

/** Local calendar date as YYYY-MM-DD. */
export function isoDate(d: Date): string {
  const two = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
}

export function addDays(date: string, days: number): string {
  // Noon, so a clock change can't move it to another day.
  const d = new Date(`${date}T12:00:00`);
  d.setDate(d.getDate() + days);
  return isoDate(d);
}

export function longDate(date: string): string {
  return new Date(`${date}T12:00:00`).toLocaleDateString([], { weekday: "long", day: "numeric", month: "long" });
}

export const STATE_NAMES: Record<State, string> = {
  active: "Active",
  watching: "Watching",
  maybe_away: "Maybe away",
  away: "Away",
  locked: "Locked",
  asleep: "Computer asleep",
  paused: "Recording paused",
};

/** Choosing a mood again this soon corrects it. The same as in store.rs. */
export const MOOD_CORRECTION = 10 * MINUTE;

export const MOODS = ["Low", "Meh", "Okay", "Good", "Great"];

export function mediaName(m: Label): string {
  if (m.category === "adult") return "Adult content";
  return m.title ?? "Title not saved";
}
