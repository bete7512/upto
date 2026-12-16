<script lang="ts">
  import { api, type Settings } from "./api";

  let { settings, autostart, onsaved }: {
    settings: Settings;
    autostart: boolean;
    onsaved: (s: Settings) => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  let atLogin = $state(autostart);

  // svelte-ignore state_referenced_locally
  let form = $state({ ...settings, apps: settings.private_apps.join(", ") });
  let message = $state("");

  async function save(e: SubmitEvent) {
    e.preventDefault();
    try {
      const { apps, ...rest } = form;
      const saved = await api.saveSettings({ ...rest, private_apps: apps.split(",") });
      form = { ...saved, apps: saved.private_apps.join(", ") };
      await api.setAutostart(atLogin);
      message = "Saved";
      onsaved(saved);
    } catch (err) {
      message = String(err);
    }
  }
</script>

<form class="card" onsubmit={save} oninput={() => (message = "")}>
  <h2>Recording</h2>
  <label>
    <span>
      Start when I log in
      <span class="muted">Upto's icon shows that it's recording. You can pause or quit from there.</span>
    </span>
    <input type="checkbox" bind:checked={atLogin} />
  </label>

  <h2>When time counts</h2>
  <label>
    <span>Away after <span class="muted">minutes without keyboard, mouse or video</span></span>
    <input type="number" min="1" max="60" required bind:value={form.away_after_min} />
  </label>
  <label>
    <span>Maybe away after <span class="muted">minutes of video without keyboard or mouse</span></span>
    <input type="number" min="5" max="600" required bind:value={form.video_limit_min} />
  </label>
  <p class="muted">These also change how past days are shown.</p>

  <h2>What is saved</h2>
  <label>
    <span>
      Page titles from browsers
      <span class="muted">Never from private windows. Turning this off also leaves out what browsers play.</span>
    </span>
    <input type="checkbox" bind:checked={form.browser_titles} />
  </label>
  <label class="wide">
    <span>Private apps <span class="muted">Separate names with commas. Their time is saved as "Private", without name or title.</span></span>
    <input type="text" placeholder="Telegram, Signal" bind:value={form.apps} />
  </label>
  <p class="muted">These apply from now on. To remove something already saved, delete it from the timeline.</p>

  <div class="end">
    <button class="primary">Save</button>
    <span role="status">{message}</span>
  </div>
</form>

<style>
  form {
    display: grid;
    gap: 14px;
    max-width: 680px;
  }
  h2:not(:first-child) {
    margin-top: 10px;
  }
  label {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
  }
  label span .muted {
    display: block;
    font-size: 13px;
  }
  .wide {
    display: grid;
    gap: 6px;
  }
  input[type="number"] {
    width: 84px;
  }
  input[type="checkbox"] {
    width: 18px;
    height: 18px;
    accent-color: var(--accent);
  }
  .end {
    display: flex;
    align-items: center;
    gap: 12px;
  }
</style>
