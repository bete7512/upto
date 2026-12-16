<script lang="ts">
  import { api, type Day, type Status } from "./api";
  import DayStrip from "./DayStrip.svelte";
  import DeleteButton from "./DeleteButton.svelte";
  import { MINUTE, MOODS, MOOD_CORRECTION, clock, duration, mediaName } from "./format";

  let { day, status, isToday, change }: {
    day: Day;
    status: Status | null;
    isToday: boolean;
    /** Runs an action, then loads the day again. */
    change: (action: () => Promise<unknown>) => void;
  } = $props();

  let showShort = $state(false);
  let showAllApps = $state(false);
  let showAllPages = $state(false);
  /** The one app being looked at, or null for all. Stays when the day changes. */
  let picked = $state<string | null>(null);

  function pick(app: string | null) {
    picked = app;
    showAllPages = false;
    window.scrollTo({ top: 0 });
  }

  // An app keeps its color while this day is open, even when its rank changes.
  const SLOTS = ["var(--c1)", "var(--c2)", "var(--c3)"];
  let kept: { date: string; colors: Map<string, string> } = { date: "", colors: new Map() };
  const colors = $derived.by(() => {
    const top = day.apps.slice(0, SLOTS.length).map((a) => a.name);
    const next = new Map<string, string>();
    if (kept.date === day.date) {
      for (const name of top) if (kept.colors.has(name)) next.set(name, kept.colors.get(name)!);
    }
    const free = SLOTS.filter((c) => ![...next.values()].includes(c));
    for (const name of top) if (!next.has(name)) next.set(name, free.shift()!);
    kept = { date: day.date, colors: next };
    return next;
  });

  const entries = $derived(picked ? day.entries.filter((e) => e.app === picked) : day.entries);
  const total = $derived(entries.reduce((sum, e) => sum + e.ms, 0));

  const tiles = $derived(
    picked
      ? [
          { name: "Showing only", value: picked },
          { name: "Time", value: duration(total) },
          { name: "Visits", value: String(entries.length) },
          ...(entries.length
            ? [
                { name: "First used", value: clock(entries[0].start) },
                { name: "Last used", value: clock(entries[entries.length - 1].end) },
              ]
            : []),
        ]
      : [
          { name: "Active", value: duration(day.totals.active_ms) },
          { name: "Watching", value: duration(day.totals.watching_ms) },
          { name: "Away", value: duration(day.totals.away_ms + day.totals.maybe_away_ms) },
          { name: "Music and video", value: duration(day.totals.media_ms) },
          ...(day.first_app ? [{ name: "First app", value: day.first_app.app }] : []),
        ],
  );

  // Every page or window of the picked app, added up over the day.
  const pages = $derived.by(() => {
    if (!picked) return [];
    const sums = new Map<string, number>();
    for (const e of entries) for (const t of e.titles) sums.set(t.name, (sums.get(t.name) ?? 0) + t.ms);
    const list = [...sums].map(([name, ms]) => ({ name, ms }));
    const unnamed = total - list.reduce((sum, p) => sum + p.ms, 0);
    if (list.length && unnamed >= 1000) list.push({ name: "", ms: unnamed });
    return list.filter((p) => p.ms >= 1000).sort((a, b) => b.ms - a.ms);
  });
  const PAGES = 12;

  const anyLong = $derived(entries.some((e) => e.ms >= MINUTE));
  const visible = $derived(entries.filter((e) => showShort || !anyLong || e.ms >= MINUTE));
  const short = $derived(anyLong ? entries.filter((e) => e.ms < MINUTE).length : 0);

  type Row =
    | { at: number; kind: "entry"; entry: Day["entries"][number] }
    | { at: number; kind: "mood"; mood: Day["moods"][number] }
    | { at: number; kind: "boot" };
  // Newest first, so the present is at the top.
  const rows = $derived(
    [
      ...visible.map((entry): Row => ({ at: entry.start, kind: "entry", entry })),
      ...(picked ? [] : day.moods).map((mood): Row => ({ at: mood.at, kind: "mood", mood })),
      ...(picked ? [] : day.boots).map((at): Row => ({ at, kind: "boot" })),
    ].sort((a, b) => b.at - a.at),
  );

  // The mood that another click would change.
  const mood = $derived(day.moods.filter((m) => Date.now() - m.at < MOOD_CORRECTION).at(-1));

  const media = $derived(day.media.filter((m) => !picked || m.app === picked).sort((a, b) => b.ms - a.ms));
  const longest = $derived(day.apps[0]?.ms ?? 1);
  const APPS = 10;
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && picked && pick(null)} />

{#if isToday}
  <section class="card mood">
    <h2 id="mood">How do you feel?</h2>
    <div role="group" aria-labelledby="mood">
      {#each MOODS as name, i (name)}
        <button aria-pressed={mood?.score === i + 1} onclick={() => change(() => api.addMood(i + 1))}>
          <strong>{i + 1}</strong> {name}
        </button>
      {/each}
    </div>
    <span class="muted" role="status">{mood ? `Saved at ${clock(mood.at)}. Choose another to change it.` : ""}</span>
    {#if status?.playing.length}
      {@const p = status.playing[0]}
      <p class="playing cut" title="{mediaName(p)}{p.artist ? `, ${p.artist}` : ''}">
        <span class="muted">Playing</span> {mediaName(p)}{#if p.artist}<span class="muted">, {p.artist}</span>{/if}
      </p>
    {/if}
  </section>
{/if}

<section class="card overview">
  <div class="top">
    <dl>
      {#each tiles as t (t.name)}
        <div><dt class="muted">{t.name}</dt><dd class="cut" title={t.value}>{t.value}</dd></div>
      {/each}
    </dl>
    {#if picked}<button onclick={() => pick(null)}>Show all apps</button>{/if}
  </div>
  {#if day.segments.length}
    <DayStrip {day} {colors} now={Date.now()} only={picked} />
    <ul class="legend muted">
      {#if picked}
        <li><span style:background={colors.get(picked) ?? "var(--other)"}></span>{picked}</li>
        <li><span style:background="var(--away)"></span>Everything else, dimmed</li>
      {:else}
        {#each colors as [name, color] (name)}<li><span style:background={color}></span>{name}</li>{/each}
        {#if day.apps.length > colors.size}<li><span style:background="var(--other)"></span>Other apps</li>{/if}
        <li><span style:background="var(--away)"></span>Away</li>
        {#if day.moods.length}<li><span class="dot"></span>Check-in</li>{/if}
      {/if}
    </ul>
  {:else}
    <p class="muted empty">Nothing recorded {isToday ? "yet today" : "on this day"}.</p>
  {/if}
</section>

<div class="columns">
  <div class="side">
    {#if picked && pages.length}
      <section class="card">
        <h2>Opened in {picked}</h2>
        <ul class="bars">
          {#each showAllPages ? pages : pages.slice(0, PAGES) as p (p.name)}
            <li>
              <span class="cut" class:muted={!p.name} title={p.name}>{p.name || "Title not saved"}</span>
              <span class="num">{duration(p.ms)}</span>
              <i style:width="{Math.max(1, (p.ms / pages[0].ms) * 100)}%" style:background={colors.get(picked) ?? "var(--other)"}></i>
            </li>
          {/each}
        </ul>
        {#if pages.length > PAGES}
          <button class="plain" onclick={() => (showAllPages = !showAllPages)}>
            {showAllPages ? "Show fewer" : `Show ${pages.length - PAGES} more`}
          </button>
        {/if}
      </section>
    {/if}
    <section class="card">
      <h2>{picked ? "Visits" : "Timeline"}</h2>
      <ul class="timeline">
        {#each rows as r (r.kind + r.at)}
          <li>
            <span class="num muted">{clock(r.at)}</span>
            {#if r.kind === "entry"}
              {@const e = r.entry}
              {#if picked}
                <ul class="titles">
                  {#each e.titles.filter((t) => t.ms >= 1000 || e.titles.length === 1) as t (t.name)}
                    <li><span class="cut" title={t.name}>{t.name}</span>{#if e.titles.length > 1}<span class="num muted">{duration(t.ms)}</span>{/if}</li>
                  {:else}
                    <li class="muted">Title not saved</li>
                  {/each}
                </ul>
              {:else}
                <div class="cut">
                  <button class="app" title="Show only {e.app}" onclick={() => pick(e.app)}>{e.app}</button>
                  {#if e.titles.length}
                    <div class="muted cut" title={e.titles.slice(0, 12).map((t) => `${duration(t.ms)}  ${t.name}`).join("\n")}>
                      {e.titles[0].name}{e.titles.length > 1 ? ` and ${e.titles.length - 1} more` : ""}
                    </div>
                  {/if}
                </div>
              {/if}
              <span class="num">{duration(e.ms)}</span>
              <DeleteButton what="{e.app} at {clock(e.start)}" ondelete={() => change(() => api.deleteApp(e.app, e.start, e.end))} />
            {:else if r.kind === "mood"}
              <div>Check-in: {r.mood.score}/5, {MOODS[r.mood.score - 1].toLowerCase()}</div>
              <span></span>
              <DeleteButton what="check-in at {clock(r.at)}" ondelete={() => change(() => api.deleteMood(r.mood.id))} />
            {:else}
              <div class="muted">Computer on</div>
            {/if}
          </li>
        {:else}
          {#if picked}<li class="none muted">{picked} wasn't used {isToday ? "yet today" : "on this day"}.</li>{/if}
        {/each}
      </ul>
      {#if short}
        <button class="plain" onclick={() => (showShort = !showShort)}>
          {showShort ? "Hide" : "Show"} {short} {short === 1 ? "visit" : "visits"} under a minute
        </button>
      {/if}
    </section>
  </div>

  <div class="side">
    <section class="card">
      <h2>Apps <span class="hint muted">Click one to see only that</span></h2>
      <ul class="bars apps">
        {#each showAllApps ? day.apps : day.apps.slice(0, APPS) as a (a.name)}
          <li>
            <button
              title={picked === a.name ? "Show all apps" : `Show only ${a.name}`}
              aria-pressed={picked === a.name}
              onclick={() => pick(picked === a.name ? null : a.name)}
            >
              <span class="cut">{a.name}</span>
              <span class="num">{duration(a.ms)}</span>
              <i style:width="{Math.max(1, (a.ms / longest) * 100)}%" style:background={colors.get(a.name) ?? "var(--other)"}></i>
            </button>
          </li>
        {:else}
          <li class="muted">No apps yet.</li>
        {/each}
      </ul>
      {#if day.apps.length > APPS}
        <button class="plain" onclick={() => (showAllApps = !showAllApps)}>
          {showAllApps ? "Show fewer" : `Show ${day.apps.length - APPS} more`}
        </button>
      {/if}
    </section>
    {#if !picked || media.length}
      <section class="card">
        <h2>Listened and watched</h2>
        <ul class="media">
          {#each media as m (`${m.app}|${m.title}|${m.artist}|${m.category}`)}
            <li>
              <div class="cut" title={mediaName(m)}>
                {mediaName(m)}
                <div class="muted cut">{[m.artist, m.app].filter(Boolean).join(", ")}</div>
              </div>
              <span class="num">{duration(m.ms)}</span>
              <DeleteButton what={mediaName(m)} ondelete={() => change(() => api.deleteMedia(m, day.from, day.to))} />
            </li>
          {:else}
            <li class="muted">Nothing played.</li>
          {/each}
        </ul>
      </section>
    {/if}
  </div>
</div>

<style>
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .mood {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 16px;
  }
  .mood [role="group"] {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .mood [aria-pressed="true"] {
    border-color: var(--accent);
    box-shadow: inset 0 0 0 1px var(--accent);
  }
  .playing {
    margin-left: auto;
    max-width: 340px;
  }
  dl {
    display: flex;
    flex-wrap: wrap;
    gap: 10px 36px;
    margin: 0 0 22px;
  }
  dl div {
    min-width: 0;
    max-width: 220px;
  }
  dd {
    margin: 0;
    font-size: 22px;
    font-weight: 600;
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
    margin-top: 8px;
    padding: 0 18px;
    font-size: 13px;
  }
  .legend li {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .legend span {
    width: 10px;
    height: 10px;
    border-radius: 2px;
  }
  .legend .dot {
    border-radius: 50%;
    background: var(--text);
  }
  .empty {
    padding: 18px 0 6px;
  }
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 3fr) minmax(0, 2fr);
    gap: 14px;
    align-items: start;
  }
  .side {
    display: grid;
    gap: 14px;
  }
  .timeline li,
  .media li {
    display: grid;
    align-items: center;
    gap: 10px;
    padding: 7px 0;
    border-top: 1px solid var(--line);
  }
  .timeline li:first-child,
  .media li:first-child {
    border-top: 0;
  }
  .timeline li {
    grid-template-columns: 64px minmax(0, 1fr) auto 62px;
  }
  .media li {
    grid-template-columns: minmax(0, 1fr) auto 62px;
  }
  .timeline li > :global(button),
  .media li > :global(button) {
    justify-self: end;
  }
  .timeline .none {
    display: block;
  }
  .app {
    padding: 0;
    background: none;
    border: 0;
    border-radius: 3px;
  }
  .app:hover {
    text-decoration: underline;
  }
  .titles li {
    display: flex;
    justify-content: flex-start;
    gap: 10px;
    padding: 1px 0;
    border: 0;
  }
  .bars {
    margin-top: 8px;
  }
  .bars li:not(:has(button)),
  .bars button {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 2px 10px;
    padding: 5px 0;
  }
  .bars button {
    width: calc(100% + 16px);
    margin: 0 -8px;
    padding: 5px 8px;
    text-align: left;
    background: none;
    border: 0;
  }
  .bars button:hover,
  .bars button[aria-pressed="true"] {
    background: var(--panel-2);
  }
  .bars i {
    grid-column: 1 / -1;
    height: 8px;
    border-radius: 0 4px 4px 0;
  }
  .hint {
    margin-left: 6px;
    font-size: 13px;
    font-weight: 400;
  }
  .top {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 16px;
  }
  .top button {
    flex: none;
  }
</style>
