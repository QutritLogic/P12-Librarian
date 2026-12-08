<script lang="ts">
  import { onMount, tick } from 'svelte';
  import Modal from './Modal.svelte';
  import { api, errorText, type AppearanceOptions, type FileTheme, type FontId, type ThemeId } from './api';
  import { fileThemes, loadFileThemes, THEME_VARS } from './themes.svelte';

  interface Props {
    theme: ThemeId;
    font: FontId;
    favourites: ThemeId[];
    onClose: () => void;
  }

  let { theme, font, favourites, onClose }: Props = $props();
  let options = $state<AppearanceOptions>({ themes: [], fonts: [] });
  /** The theme picked in the list; differs from `theme` when its file can't be used. */
  let at = $state('');
  let list = $state<HTMLDivElement>();
  /** The name typed for "Save current theme as…", while that is open. */
  let saveName = $state<string | null>(null);
  let status = $state<{ text: string; error?: boolean } | null>(null);

  interface Entry {
    id: ThemeId;
    name: string;
    group: string;
    file?: FileTheme;
    fav?: boolean;
  }

  /** Every theme, favourites first in their own group; the rest keep their places. */
  const entries = $derived.by((): Entry[] => {
    const all: Entry[] = [
      ...options.themes.map((t) => ({ id: t.id, name: t.name, group: 'Themes' })),
      ...fileThemes.list.map((t) => ({
        id: t.id,
        name: t.name,
        file: t,
        group: t.credit ? 'More themes' : 'Your themes',
      })),
    ];
    const favs = new Set(favourites);
    return [
      ...all.filter((t) => favs.has(t.id)).map((t) => ({ ...t, fav: true, group: 'Favourites' })),
      ...all.filter((t) => !favs.has(t.id)),
    ];
  });
  const current = $derived(entries.find((t) => t.id === at));

  $effect(() => {
    at = theme;
  });

  onMount(() => {
    api.appearanceOptions().then((o) => (options = o));
    loadFileThemes();
    list?.focus();
  });

  /** Keeps the picked theme in view, with its group's heading when it is the first of it. */
  $effect(() => {
    void at;
    void entries;
    tick().then(() => {
      const sel = list?.querySelector('[aria-selected="true"]');
      const before = sel?.previousElementSibling;
      if (before?.classList.contains('group')) before.scrollIntoView({ block: 'nearest' });
      sel?.scrollIntoView({ block: 'nearest' });
    });
  });

  /** Moves to a theme and uses it, unless its file can't be used. */
  function pick(id: ThemeId) {
    at = id;
    status = null;
    const entry = entries.find((t) => t.id === id);
    if (entry && !entry.file?.error) api.setAppearance({ theme: id });
  }

  function toggleFavourite(id: ThemeId) {
    api.setThemeFavourite(id, !favourites.includes(id));
  }

  function listKey(event: KeyboardEvent) {
    const i = entries.findIndex((t) => t.id === at);
    if (['f', 'F', '*'].includes(event.key) && !event.ctrlKey && !event.altKey && i >= 0) {
      event.preventDefault();
      event.stopPropagation();
      toggleFavourite(at);
      return;
    }
    const page = Math.max(1, Math.floor((list?.clientHeight ?? 260) / 26) - 1);
    const to = {
      ArrowDown: i + 1,
      ArrowUp: i - 1,
      Home: 0,
      End: entries.length - 1,
      PageDown: i + page,
      PageUp: i - page,
    }[event.key];
    if (to === undefined) return;
    event.preventDefault();
    event.stopPropagation();
    pick(entries[Math.max(0, Math.min(entries.length - 1, to))].id);
  }

  function startSave() {
    const name = entries.find((t) => t.id === theme)?.name ?? 'My theme';
    saveName = `${name.replace(/ \(light or dark\)$/, '')} (mine)`;
    status = null;
  }

  /** Writes the colours shown now as a theme file of the user's, and uses it. */
  async function save() {
    if (!saveName?.trim()) return;
    const css = getComputedStyle(document.documentElement);
    const vars = Object.fromEntries(THEME_VARS.map((v) => [v, css.getPropertyValue(v).trim()]));
    try {
      const [id, path] = await api.saveTheme(saveName, css.colorScheme !== 'light', vars);
      saveName = null;
      await loadFileThemes();
      pick(id);
      list?.focus();
      status = { text: `Saved as ${path}. Edit it, and the colours change as you save.` };
    } catch (e) {
      status = { text: errorText(e), error: true };
    }
  }

  async function openFolder() {
    try {
      await api.openThemesFolder();
    } catch (e) {
      status = { text: errorText(e), error: true };
    }
  }
</script>

<!-- Choices apply at once; the backend saves them and updates the View menu. -->
<Modal title="Appearance" width="860px" {onClose}>
  <h3>Theme</h3>
  <div class="theme-pick">
    <div
      class="theme-list"
      role="listbox"
      tabindex="0"
      aria-label="Themes"
      bind:this={list}
      onkeydown={listKey}
    >
      {#each entries as t, i (t.id + (t.fav ? '*' : ''))}
        {#if t.group !== entries[i - 1]?.group && (t.group !== 'Themes' || entries[0]?.fav)}
          <div class="group" aria-hidden="true">{t.group}</div>
        {/if}
        <!-- svelte-ignore a11y_click_events_have_key_events (the list handles the keys) -->
        <div
          role="option"
          class="item"
          class:bad={t.file?.error}
          class:fav={t.fav}
          aria-selected={t.id === at}
          tabindex="-1"
          onclick={() => {
            list?.focus();
            pick(t.id);
          }}
        >
          <span class="name">{t.name}{#if t.file?.error}<span class="muted">{' (can’t be used)'}</span>{/if}</span>
          <button
            type="button"
            class="star"
            tabindex="-1"
            title={t.fav ? 'Remove from favourites (F)' : 'Add to favourites (F)'}
            aria-label="Favourite"
            aria-pressed={!!t.fav}
            onclick={(e) => {
              e.stopPropagation();
              list?.focus();
              toggleFavourite(t.id);
            }}>{t.fav ? '★' : '☆'}</button
          >
        </div>
      {/each}
    </div>

    <div class="side">
      <!-- The dialog covers the app, so this shows what the theme changes, in the page's colours. -->
      <div class="preview" aria-hidden="true">
        <div class="pv-bar"><span>Prophet 12</span><span class="pv-ok">● Connected</span></div>
        <div class="pv-search">dirty</div>
        <div class="pv-table">
          <div class="pv-head"><span>Slot</span><span></span><span>Name</span></div>
          <div class="pv-row"><span class="pv-loc">U1:01</span><span class="pv-star on">★</span><span>It's a Prophet</span></div>
          <div class="pv-row selected">
            <span class="pv-loc">U1:02</span><span class="pv-star">☆</span><span>Big<mark>Dirty</mark>Choir</span>
          </div>
          <div class="pv-row selected cursor">
            <span class="pv-loc">U1:03</span><span class="pv-star">☆</span><span>Dirty Bass <span class="pv-tag">bass</span></span>
          </div>
          <div class="pv-row hover">
            <span class="pv-loc">U1:04</span><span class="pv-star">☆</span><span>TinAttackLead <span class="pv-tag match">dirty</span></span>
          </div>
          <div class="pv-row"><span class="pv-loc">U1:05</span><span class="pv-star">☆</span><span>InstantCuemaker</span></div>
          <div class="pv-row unread"><span class="pv-loc">U1:06</span><span class="pv-star">☆</span><span>(not read)</span></div>
        </div>
        <div class="pv-foot">
          <span class="pv-ok">✓ 2 patches verified</span>
          <span class="pv-err">1 slot differs</span>
          <span class="pv-btn">Read</span><span class="pv-btn primary">Write</span>
        </div>
      </div>
      <div class="info" aria-live="polite">
        {#if current?.file}
          <div class="muted">{current.file.credit || current.file.file}</div>
          {#if current.file.error}
            <div class="err">{current.file.error}</div>
          {:else}
            {#each current.file.notes as note (note)}<div>{note}</div>{/each}
          {/if}
        {/if}
        {#if status}<div class:err={status.error}>{status.text}</div>{/if}
      </div>
    </div>
  </div>

  {#if saveName === null}
    <div class="actions">
      <button onclick={startSave}>Save current theme as…</button>
      <button onclick={openFolder}>Open themes folder</button>
    </div>
  {:else}
    <form
      class="actions"
      onsubmit={(e) => {
        e.preventDefault();
        save();
      }}
    >
      <label for="theme-name">Name</label>
      <!-- svelte-ignore a11y_autofocus -->
      <input
        id="theme-name"
        bind:value={saveName}
        autofocus
        onkeydown={(e) => {
          if (e.key === 'Escape') {
            e.stopPropagation();
            saveName = null;
            list?.focus();
          }
        }}
      />
      <button class="primary" type="submit" disabled={!saveName.trim()}>Save</button>
      <button type="button" onclick={() => ((saveName = null), list?.focus())}>Cancel</button>
    </form>
  {/if}
  <p class="muted hint">
    ↑ ↓ or a click changes the theme at once; F or ☆ makes it a favourite, at the top of the list and in View → Theme.
    Your own themes are TOML files, or kitty terminal themes (.conf), in the themes folder; a saved change shows at
    once. The user guide (F1) describes the format.
  </p>

  <h3>Font</h3>
  <div class="fonts" role="radiogroup" aria-label="Font">
    {#each options.fonts as f (f.id)}
      <button
        class="font"
        class:active={f.id === font}
        data-font={f.id}
        role="radio"
        aria-checked={f.id === font}
        onclick={() => api.setAppearance({ font: f.id })}
      >
        <span class="font-name">{f.name}</span>
        <span class="sample">U1:05 InstantCuemaker · 0O 1lI {'{}'} =&gt; 0123456789</span>
      </button>
    {/each}
  </div>

  {#snippet buttons()}
    <button class="primary" onclick={onClose} title="Close (Esc)">Close</button>
  {/snippet}
</Modal>

<style>
  h3 {
    margin: 4px 0 0;
    font-size: 13px;
  }
  /* The dialog's body scrolls when the window is small, rather than squeezing these. */
  h3,
  .theme-pick,
  .actions,
  .hint,
  .fonts {
    flex-shrink: 0;
  }
  .theme-pick {
    display: grid;
    grid-template-columns: minmax(200px, 250px) 1fr;
    gap: 14px;
    min-height: 0;
  }
  .theme-list {
    height: 330px;
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 4px;
    background: var(--bg);
    outline: none;
  }
  .theme-list:focus {
    border-color: var(--accent);
  }
  .group {
    padding: 8px 8px 2px;
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--muted);
  }
  .item {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 3px 6px 3px 8px;
    border-radius: 4px;
    cursor: pointer;
    white-space: nowrap;
  }
  .item:hover {
    background: var(--hover);
  }
  .item.bad {
    color: var(--muted);
  }
  .item[aria-selected='true'] {
    background: var(--accent);
    color: var(--on-accent);
  }
  .item[aria-selected='true'] .muted {
    color: inherit;
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* The favourite star: hidden until hovered, solid on favourites. */
  .star {
    flex: none;
    border: 0;
    background: none;
    padding: 0 4px;
    line-height: 1;
    color: inherit;
    opacity: 0;
  }
  .item:hover .star,
  .item[aria-selected='true'] .star {
    opacity: 0.55;
  }
  .item.fav .star,
  .star:hover {
    opacity: 1;
  }
  .item.fav:not([aria-selected='true']) .star {
    color: var(--accent);
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
  }
  .preview {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg);
    font-size: 12px;
  }
  .pv-bar {
    display: flex;
    justify-content: space-between;
    font-weight: 600;
  }
  .pv-ok {
    color: var(--ok);
    font-weight: normal;
  }
  .pv-err {
    color: var(--danger);
  }
  .pv-search {
    padding: 2px 8px;
    border: 1px solid var(--accent);
    border-radius: 5px;
    background: var(--surface);
  }
  .pv-table {
    border: 1px solid var(--accent);
    border-radius: 6px;
    background: var(--surface);
    overflow: hidden;
  }
  .pv-head,
  .pv-row {
    display: grid;
    grid-template-columns: 4em 1.4em 1fr;
    padding: 2px 8px;
    white-space: nowrap;
  }
  .pv-head {
    background: var(--surface-2);
    border-bottom: 1px solid var(--border);
    font-weight: 600;
  }
  .pv-loc {
    font-family: var(--mono);
  }
  .pv-star {
    color: var(--muted);
    opacity: 0.45;
  }
  .pv-star.on {
    color: var(--accent);
    opacity: 1;
  }
  .pv-row.hover {
    background: var(--hover);
  }
  .pv-row.selected {
    background: var(--accent);
    color: var(--on-accent);
  }
  .pv-row.selected .pv-star {
    color: inherit;
  }
  .pv-row.cursor {
    outline: 2px solid var(--on-accent);
    outline-offset: -2px;
  }
  .pv-row.unread {
    color: var(--muted);
  }
  .pv-row mark {
    background: rgb(255 255 255 / 0.3);
    color: inherit;
    border-radius: 2px;
  }
  .pv-tag {
    margin-left: 4px;
    padding: 0 6px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--surface-2);
    color: var(--muted);
    font-size: 11px;
  }
  .selected .pv-tag {
    background: transparent;
    border-color: currentColor;
    color: inherit;
  }
  .pv-tag.match {
    background: var(--highlight);
    color: var(--text);
  }
  .pv-foot {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .pv-foot .pv-err {
    margin-right: auto;
  }
  .pv-btn {
    padding: 1px 10px;
    border: 1px solid var(--border);
    border-radius: 5px;
    background: var(--surface);
  }
  .pv-btn.primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
  }
  .info {
    font-size: 12px;
    overflow-wrap: anywhere;
  }
  .info > div + div {
    margin-top: 4px;
  }
  .err {
    color: var(--danger);
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .actions input {
    flex: 1;
    max-width: 22em;
  }
  .hint {
    margin: 0;
    font-size: 12px;
  }
  .muted {
    color: var(--muted);
  }
  .fonts {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  /* Each row carries data-font, so var(--ui-font) is that font. */
  .font {
    display: flex;
    align-items: baseline;
    gap: 16px;
    padding: 6px 10px;
    text-align: left;
    font-family: var(--ui-font);
    border-width: 2px;
  }
  .font.active {
    border-color: var(--accent);
  }
  .font-name {
    min-width: 9.5em;
    font-weight: 600;
  }
  .sample {
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
