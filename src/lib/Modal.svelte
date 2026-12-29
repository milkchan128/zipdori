<script lang="ts">
  import type { Snippet } from "svelte";
  let { children, oncancel }: { children: Snippet; oncancel?: () => void } = $props();
  const show = (el: HTMLDialogElement) => {
    el.showModal();
    return () => el.close();
  };
</script>

<dialog {@attach show} oncancel={(e) => { e.preventDefault(); oncancel?.(); }}>{@render children()}</dialog>
