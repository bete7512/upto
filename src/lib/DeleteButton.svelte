<script lang="ts">
  // Asks once more in place, because deleting can't be undone.
  let { what, ondelete }: { what: string; ondelete: () => void } = $props();
  let asking = $state(false);
</script>

{#if asking}
  <!-- svelte-ignore a11y_autofocus -->
  <button class="sure" autofocus onblur={() => (asking = false)} onclick={() => { asking = false; ondelete(); }}>
    Delete
  </button>
{:else}
  <button class="plain ask" aria-label="Delete {what}" title="Delete" onclick={() => (asking = true)}>✕</button>
{/if}

<style>
  .ask {
    opacity: 0.55;
  }
  .ask:hover,
  .ask:focus-visible {
    opacity: 1;
  }
  .sure {
    padding: 1px 8px;
    border-color: var(--danger);
    color: var(--danger);
  }
</style>
