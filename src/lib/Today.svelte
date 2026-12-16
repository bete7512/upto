<script lang="ts">
  import { api, type Day, type Status } from "./api";
  import DayStrip from "./DayStrip.svelte";
  import DeleteButton from "./DeleteButton.svelte";
  import { MINUTE, MOODS, clock, duration, mediaName } from "./format";

  let { day, status, isToday, change }: {
    day: Day;
    status: Status | null;
    isToday: boolean;
    /** Runs an action, then loads the day again. */
    change: (action: () => Promise<unknown>) => void;
  } = $props();

  let showShort = $state(false);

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

  const tiles = $derived([
    { name: "Active", ms: day.totals.active_ms },
    { name: "Watching", ms: day.totals.watching_ms },
    { name: "Away", ms: day.totals.away_ms + day.totals.maybe_away_ms },
    { name: "Music and video", ms: day.totals.media_ms },
  ]);

  const visible = $derived(day.entries.filter((e) => showShort || e.ms >= MINUTE));
  const short = $derived(day.entries.filter((e) => e.ms < MINUTE).length);

  type Row =
    | { at: number; kind: "entry"; entry: Day["entries"][number] }
    | { at: number; kind: "mood"; mood: Day["moods"][number] }
    | { at: number; kind: "boot" };
  // Newest first, so the present is at the top.
  const rows = $derived(
    [
      ...visible.map((entry): Row => ({ at: entry.start, kind: "entry", entry })),
      ...day.moods.map((mood): Row => ({ at: mood.at, kind: "mood", mood })),
      ...day.boots.map((at): Row => ({ at, kind: "boot" })),
    ].sort((a, b) => b.at - a.at),
  );

  const media = $derived([...day.media].sort((a, b) => b.ms - a.ms));
  const longest = $derived(day.apps[0]?.ms ?? 1);
</script>

{#if isToday}
  <section class="card mood">
    <h2 id="mood">How do you feel?</h2>
    <div role="group" aria-labelledby="mood">
      {#each MOODS as name, i (name)}
        <button onclick={() => change(() => api.addMood(i + 1))}><strong>{i + 1}</strong> {name}</button>
      {/each}
    </div>
    {#if status?.playing.length}
      {@const p = status.playing[0]}
      <p class="playing cut" title="{mediaName(p)}{p.artist ? `, ${p.artist}` : ''}">
        <span class="muted">Playing</span> {mediaName(p)}{#if p.artist}<span class="muted">, {p.artist}</span>{/if}
      </p>
    {/if}
  </section>
{/if}

<section class="card overview">
  <dl>
    {#each tiles as t (t.name)}
      <div><dt class="muted">{t.name}</dt><dd>{duration(t.ms)}</dd></div>
    {/each}
    {#if day.first_app}
      <div><dt class="muted">First app</dt><dd class="cut" title={day.first_app.app}>{day.first_app.app}</dd></div>
    {/if}
  </dl>
  {#if day.segments.length}
    <DayStrip {day} {colors} now={Date.now()} />
    <ul class="legend muted">
      {#each colors as [name, color] (name)}<li><span style:background={color}></span>{name}</li>{/each}
      {#if day.apps.length > colors.size}<li><span style:background="var(--other)"></span>Other apps</li>{/if}
      <li><span style:background="var(--away)"></span>Away</li>
      {#if day.moods.length}<li><span class="dot"></span>Mood</li>{/if}
    </ul>
  {:else}
    <p class="muted empty">Nothing recorded {isToday ? "yet today" : "on this day"}.</p>
  {/if}
</section>

<div class="columns">
  <section class="card">
    <h2>Timeline</h2>
    <ul class="timeline">
      {#each rows as r (r.kind + r.at)}
        <li>
          <span class="num muted">{clock(r.at)}</span>
          {#if r.kind === "entry"}
            {@const e = r.entry}
            <div class="cut">
              {e.app}
              {#if e.titles.length}
                <div class="muted cut" title={e.titles.slice(0, 12).map((t) => `${duration(t.ms)}  ${t.name}`).join("\n")}>
                  {e.titles[0].name}{e.titles.length > 1 ? ` and ${e.titles.length - 1} more` : ""}
                </div>
              {/if}
            </div>
            <span class="num">{duration(e.ms)}</span>
            <DeleteButton what="{e.app} at {clock(e.start)}" ondelete={() => change(() => api.deleteApp(e.app, e.start, e.end))} />
          {:else if r.kind === "mood"}
            <div>Mood: {r.mood.score}/5, {MOODS[r.mood.score - 1].toLowerCase()}</div>
            <span></span>
            <DeleteButton what="mood at {clock(r.at)}" ondelete={() => change(() => api.deleteMood(r.mood.id))} />
          {:else}
            <div class="muted">Computer on</div>
          {/if}
        </li>
      {/each}
    </ul>
    {#if short}
      <button class="plain" onclick={() => (showShort = !showShort)}>
        {showShort ? "Hide" : "Show"} {short} {short === 1 ? "visit" : "visits"} under a minute
      </button>
    {/if}
  </section>

  <div class="side">
    <section class="card">
      <h2>Apps</h2>
      <ul class="apps">
        {#each day.apps.slice(0, 10) as a (a.name)}
          <li>
            <span class="cut" title={a.name}>{a.name}</span>
            <span class="num">{duration(a.ms)}</span>
            <div style:width="{Math.max(1, (a.ms / longest) * 100)}%" style:background={colors.get(a.name) ?? "var(--other)"}></div>
          </li>
        {:else}
          <li class="muted">No apps yet.</li>
        {/each}
      </ul>
    </section>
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
  .apps {
    margin-top: 8px;
  }
  .apps li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 2px 10px;
    padding: 5px 0;
  }
  .apps div {
    grid-column: 1 / -1;
    height: 8px;
    border-radius: 0 4px 4px 0;
  }
</style>
