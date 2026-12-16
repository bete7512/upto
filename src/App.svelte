<script lang="ts">
  import { onMount } from "svelte";
  import { api, type Day, type Settings, type Status } from "./lib/api";
  import { addDays, isoDate, longDate } from "./lib/format";
  import SettingsView from "./lib/SettingsView.svelte";
  import Today from "./lib/Today.svelte";

  let view = $state<"day" | "settings">("day");
  let today = $state(isoDate(new Date()));
  /** The day being shown, or null to follow today past midnight. */
  let picked = $state<string | null>(null);
  let day = $state<Day | null>(null);
  let status = $state<Status | null>(null);
  let known = $state(false);
  let settings = $state<Settings | null>(null);
  let autostart = $state(false);
  let error = $state("");
  let busy = $state(false);

  const shown = $derived(picked ?? today);
  const isToday = $derived(shown === today);

  async function refresh() {
    today = isoDate(new Date());
    const wanted = picked ?? today;
    try {
      const [d, s] = await Promise.all([api.day(wanted), api.status()]);
      // Ignore an answer for a day that is no longer shown.
      if (wanted === (picked ?? today)) day = d;
      status = s;
      known = true;
    } catch (e) {
      error = String(e);
    }
  }

  async function change(action: () => Promise<unknown>) {
    error = "";
    busy = true;
    try {
      await action();
    } catch (e) {
      error = String(e);
    }
    busy = false;
    await refresh();
  }

  function go(date: string) {
    if (!date || date > today) return;
    picked = date === today ? null : date;
    refresh();
  }

  async function openSettings() {
    try {
      [settings, autostart] = await Promise.all([api.settings(), api.autostart()]);
      view = "settings";
    } catch (e) {
      error = String(e);
    }
  }

  onMount(() => {
    refresh();
    const timer = setInterval(() => document.visibilityState === "visible" && refresh(), 10_000);
    window.addEventListener("focus", refresh);
    return () => {
      clearInterval(timer);
      window.removeEventListener("focus", refresh);
    };
  });
</script>

<header>
  {#if view === "day"}
    <nav aria-label="Day">
      <button aria-label="Previous day" onclick={() => go(addDays(shown, -1))}>‹</button>
      <button aria-label="Next day" disabled={isToday} onclick={() => go(addDays(shown, 1))}>›</button>
      <h1>{isToday ? "Today" : longDate(shown)}</h1>
      <input type="date" aria-label="Choose a day" max={today} value={shown} onchange={(e) => go(e.currentTarget.value)} />
      {#if !isToday}<button onclick={() => go(today)}>Today</button>{/if}
    </nav>
  {:else}
    <h1>Settings</h1>
  {/if}
  <div class="right">
    {#if known}
      <span class="state" role="status">
        <i class:on={status && !status.paused}></i>{!status ? "Not recording" : status.paused ? "Paused" : "Recording"}
      </span>
      {#if !status}
        <button class="primary" disabled={busy} onclick={() => change(api.start)}>Start recording</button>
      {:else}
        {@const paused = status.paused}
        <button disabled={busy} onclick={() => change(() => api.setPaused(!paused))}>{paused ? "Resume" : "Pause"}</button>
      {/if}
    {/if}
    {#if view === "day"}
      <button onclick={openSettings}>Settings</button>
    {:else}
      <button onclick={() => { view = "day"; refresh(); }}>Back</button>
    {/if}
  </div>
</header>

<main>
  {#if error}<p class="card error" role="alert">{error}</p>{/if}
  {#if view === "settings" && settings}
    <SettingsView {settings} {autostart} onsaved={(s) => (settings = s)} />
  {:else if day}
    <Today {day} {status} {isToday} {change} />
  {/if}
</main>

<style>
  header {
    position: sticky;
    top: 0;
    z-index: 3;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 12px 18px;
    background: var(--bg);
    border-bottom: 1px solid var(--line);
  }
  nav,
  .right {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  h1 {
    margin: 0 6px;
  }
  .state {
    display: flex;
    align-items: center;
    gap: 7px;
    margin-right: 6px;
  }
  .state i {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    border: 2px solid var(--muted);
  }
  .state i.on {
    background: var(--accent);
    border-color: var(--accent);
  }
  main {
    display: grid;
    gap: 14px;
    max-width: 1240px;
    margin: 0 auto;
    padding: 16px 18px 28px;
  }
  .error {
    border-color: var(--danger);
  }
</style>
