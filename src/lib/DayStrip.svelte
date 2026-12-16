<script lang="ts">
  import type { Day, Segment } from "./api";
  import { HOUR, STATE_NAMES, clock, duration } from "./format";

  let { day, colors, now, only }: {
    day: Day;
    colors: Map<string, string>;
    now: number;
    /** Dims everything but this app. */
    only: string | null;
  } = $props();

  type Block = Segment & { left: number; width: number };
  let hover = $state<{ block: Block; x: number } | null>(null);
  let strip = $state<HTMLDivElement>();

  // Whole hours around what was recorded, at least four.
  const range = $derived.by(() => {
    const hour = (t: number) => Math.floor((t - day.from) / HOUR);
    const first = day.segments[0]?.start ?? now;
    const last = day.segments.at(-1)?.end ?? now;
    let a = hour(first);
    let b = hour(last - 1) + 1;
    const hours = Math.round((day.to - day.from) / HOUR);
    b = Math.min(hours, Math.max(b, a + 4));
    a = Math.max(0, Math.min(a, b - 4));
    return { start: day.from + a * HOUR, end: day.from + b * HOUR };
  });

  const x = (t: number) => ((t - range.start) / (range.end - range.start)) * 100;

  // Windows of one app next to each other become one block.
  const blocks = $derived.by(() => {
    const out: Block[] = [];
    for (const s of day.segments) {
      const last = out.at(-1);
      if (last && last.end === s.start && last.app === s.app && last.state === s.state) last.end = s.end;
      else out.push({ ...s, left: 0, width: 0 });
    }
    for (const b of out) {
      b.left = x(b.start);
      b.width = x(b.end) - b.left;
    }
    return out;
  });

  const ticks = $derived.by(() => {
    const hours = (range.end - range.start) / HOUR;
    const step = hours > 14 ? 3 : hours > 8 ? 2 : 1;
    return Array.from({ length: Math.floor(hours / step) + 1 }, (_, i) => range.start + i * step * HOUR);
  });

  const used = (b: Segment) => b.state === "active" || b.state === "watching";
  const color = (b: Segment) => {
    if (b.state === "away" || b.state === "maybe_away") return "var(--away)";
    return used(b) && b.app ? (colors.get(b.app) ?? "var(--other)") : "transparent";
  };

  // The nearest block to the pointer, so thin ones can be reached too.
  function point(e: PointerEvent) {
    if (!strip) return;
    const box = strip.getBoundingClientRect();
    const at = ((e.clientX - box.left) / box.width) * 100;
    const distance = (b: Block) => Math.max(b.left - at, at - b.left - b.width, 0);
    let best: Block | null = null;
    for (const b of blocks) if (!best || distance(b) < distance(best)) best = b;
    hover = best && distance(best) < 1 ? { block: best, x: Math.min(88, Math.max(12, at)) } : null;
  }
</script>

<div class="wrap">
  <div
    class="strip"
    role="img"
    aria-label="Your day from {clock(range.start)} to {clock(range.end)}. The timeline below lists the same entries."
    bind:this={strip}
    onpointermove={point}
    onpointerleave={() => (hover = null)}
  >
    {#each blocks as b (b.start)}
      <span
        class:lit={hover?.block === b}
        class:dim={only && !(used(b) && b.app === only)}
        style:left="{b.left}%"
        style:width="max(1px, calc({b.width}% - 1px))"
        style:background={color(b)}
      ></span>
    {/each}
    {#each only ? [] : day.moods as m (m.id)}
      {#if m.at >= range.start && m.at <= range.end}<i style:left="{x(m.at)}%"></i>{/if}
    {/each}
  </div>
  <div class="axis num" aria-hidden="true">
    {#each ticks as t (t)}<span style:left="{x(t)}%">{clock(t)}</span>{/each}
  </div>
  {#if hover}
    <div class="tip" style:left="{hover.x}%">
      <strong>{duration(hover.block.end - hover.block.start)}</strong>
      {used(hover.block) ? hover.block.app : STATE_NAMES[hover.block.state]}
      <div class="muted num">
        {clock(hover.block.start)} – {clock(hover.block.end)}{hover.block.state === "watching" ? ", watching" : ""}
      </div>
    </div>
  {/if}
</div>

<style>
  .wrap {
    position: relative;
    padding: 0 18px;
  }
  .strip {
    position: relative;
    height: 44px;
    background: var(--panel-2);
    border-radius: 4px;
  }
  .strip span {
    position: absolute;
    top: 0;
    bottom: 0;
    border-radius: 2px;
  }
  .strip .lit {
    filter: brightness(1.25);
  }
  .strip .dim {
    opacity: 0.16;
  }
  .strip i {
    position: absolute;
    top: -5px;
    width: 9px;
    height: 9px;
    margin-left: -4.5px;
    border-radius: 50%;
    background: var(--text);
    box-shadow: 0 0 0 2px var(--panel);
  }
  .axis {
    position: relative;
    height: 20px;
    margin-top: 5px;
    font-size: 12px;
    color: var(--muted);
  }
  .axis span {
    position: absolute;
    transform: translateX(-50%);
  }
  .tip {
    position: absolute;
    bottom: calc(100% + 6px);
    transform: translateX(-50%);
    padding: 6px 10px;
    background: var(--panel-2);
    border: 1px solid var(--line);
    border-radius: 8px;
    white-space: nowrap;
    pointer-events: none;
    z-index: 2;
  }
</style>
