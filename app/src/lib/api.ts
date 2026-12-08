import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export interface Patch {
  id: number;
  /** `U1:05` style, or null for an edit buffer dump. */
  location: string | null;
  name: string;
  layerB: string;
  /** Identifies the sound (not the name), for tags and favourites. */
  fingerprint: string;
}

/** A sound's tags and favourite mark. */
export interface TagEntry {
  tags?: string[];
  favourite?: boolean;
  /** The name it had when last tagged. */
  name: string;
}

/** A change to one patch's tags: tags to add and remove, and optionally its favourite mark. */
export interface TagChange {
  fingerprint: string;
  name: string;
  add?: string[];
  remove?: string[];
  favourite?: boolean;
}

/** A tag as the app stores it (same rules as clean_tag in tags.rs), or null if nothing is left. */
export function cleanTag(tag: string): string | null {
  const cleaned = tag.trim().replace(/^#+/, '').trim().split(/\s+/).filter(Boolean).join('-').slice(0, 32);
  return cleaned || null;
}

/** Offered in the Tags dialog alongside the user's own tags. */
export const STARTER_TAGS = ['Pad', 'Bass', 'Lead', 'Keys', 'Strings', 'Brass', 'Pluck', 'FX', 'Arp', 'Split'];

export interface Ports {
  inputs: string[];
  outputs: string[];
}

export interface Progress {
  label: string;
  done: number;
  total: number;
}

export type ThemeId = string;
export type FontId = string;

export interface AuditionSettings {
  play_note: boolean;
  /** MIDI note number; 60 is C3, the Prophet 12's middle C. */
  note: number;
  length_ms: number;
  /** 1-16, or 0 for the channel set on the synth. */
  channel: number;
  /** Audition each patch the arrow keys move to. */
  on_move: boolean;
}

export interface Settings {
  zoom: number;
  font: FontId;
  theme: ThemeId;
  /** Themes marked as favourites, listed first. */
  theme_favourites: ThemeId[];
  audition: AuditionSettings;
  /** The Prophet 12 pane's share of the window width. */
  split: number;
  recent_files: string[];
  rearrange: Rearrange;
}

/** What a drop within the Prophet 12 pane does: swap slots, or move and shift the patches in between. */
export type Rearrange = 'swap' | 'move';

/** Note name as the Prophet 12 shows it: C3 is middle C (MIDI note 60). */
export function noteName(note: number): string {
  const names = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];
  return `${names[note % 12]}${Math.floor(note / 12) - 2}`;
}

/** A theme from a file: one that comes with the app (`kitty:…`) or the user's own (`user:…`). */
export interface FileTheme {
  id: ThemeId;
  name: string;
  /** The user's file; empty for themes that come with the app. */
  file: string;
  dark: boolean;
  /** CSS variable and colour. */
  vars: [string, string][];
  /** Readability notes about colours the theme sets. */
  notes: string[];
  /** Why the file can't be used. */
  error: string | null;
  /** For a theme that comes with the app: author and licence. */
  credit: string | null;
}

export interface AppearanceOptions {
  themes: { id: ThemeId; name: string }[];
  fonts: { id: FontId; name: string }[];
}

/** An automatic backup made before a change on the synth. */
export interface RestorePoint {
  path: string;
  /** What was about to be done, e.g. "Rename". */
  kind: string;
  /** Local time, "2026-10-08 21:18:58". */
  time: string;
  /** The slots it holds, with the names they had then. */
  slots: { location: string; name: string }[];
}

export interface WriteRequest {
  id: number;
  target: string;
}

export interface RenameRequest {
  id: number;
  name: string;
}

/** A list of patches to export as a bank sheet (see sheet.rs). */
export interface Sheet {
  /** "Prophet 12", or the file name. */
  title: string;
  /** One line under the title. */
  note: string;
  /** One per bank, or one with bank "" for a list. */
  sections: {
    bank: string;
    rows: { slot: string; name: string; layerB: string; favourite: boolean; tags: string[] }[];
  }[];
}

export const api = {
  listPorts: () => invoke<Ports>('list_ports'),
  /** Returns the synth's OS version, e.g. "1.4.2". */
  connect: (input: number, output: number) => invoke<string>('connect', { input, output }),
  disconnect: () => invoke<void>('disconnect'),
  /** Whether Ctrl is held now, or null where drag events' ctrlKey can be trusted. */
  ctrlHeld: () => invoke<boolean | null>('ctrl_held'),
  readPrograms: (selection: string) =>
    invoke<{ patches: Patch[]; complete: boolean }>('read_programs', { selection }),
  cancel: () => invoke<void>('cancel'),
  addSyx: (path: string) => invoke<{ patches: Patch[]; skipped: number }>('add_syx', { path }),
  closeFile: () => invoke<void>('close_file'),
  copyToFile: (ids: number[]) => invoke<Patch[]>('copy_to_file', { ids }),
  removeFromFile: (ids: number[]) => invoke<void>('remove_from_file', { ids }),
  setFileLocations: (changes: { id: number; location: string }[]) =>
    invoke<Patch[]>('set_file_locations', { changes }),
  openSyx: (path: string) => invoke<{ patches: Patch[]; skipped: number }>('open_syx', { path }),
  saveSyx: (ids: number[], path: string) => invoke<void>('save_syx', { ids, path }),
  saveSyxSplit: (ids: number[], dir: string) => invoke<void>('save_syx_split', { ids, dir }),
  audition: (id: number) => invoke<void>('audition', { id }),
  writePrograms: (writes: WriteRequest[]) =>
    invoke<{ backupPath: string; written: Patch[] }>('write_programs', { writes }),
  cleanifyNames: (names: string[]) => invoke<string[]>('cleanify_names', { names }),
  renamePrograms: (renames: RenameRequest[]) =>
    invoke<{ backupPath: string | null; patches: Patch[] }>('rename_programs', { renames }),
  hasInitTemplate: () => invoke<boolean>('has_init_template'),
  captureInitTemplate: () => invoke<string>('capture_init_template'),
  initPrograms: (locations: string[]) =>
    invoke<{ backupPath: string; written: Patch[] }>('init_programs', { locations }),
  swapPrograms: (pairs: [string, string][]) =>
    invoke<{ backupPath: string; written: Patch[] }>('swap_programs', { pairs }),
  /** Each [from, to] pair writes the program in `from` to `to`. */
  movePrograms: (moves: [string, string][]) =>
    invoke<{ backupPath: string; written: Patch[] }>('move_programs', { moves }),
  copyToLayerB: (id: number, target: string) =>
    invoke<{ backupPath: string; written: Patch[] }>('copy_to_layer_b', { id, target }),
  /** Writes CSV or PDF, by the path's extension. */
  exportSheet: (sheet: Sheet, path: string) => invoke<void>('export_sheet', { sheet, path }),
  backupDir: () => invoke<string>('backup_dir'),
  listRestorePoints: () => invoke<RestorePoint[]>('list_restore_points'),
  restore: (path: string) => invoke<{ backupPath: string; written: Patch[] }>('restore', { path }),
  deleteRestorePoint: (path: string) => invoke<void>('delete_restore_point', { path }),
  getSettings: () => invoke<Settings>('get_settings'),
  /** +1 zooms in, -1 out, 0 back to actual size. */
  zoom: (direction: number) => invoke<void>('zoom', { direction }),
  appearanceOptions: () => invoke<AppearanceOptions>('appearance_options'),
  setAppearance: (change: { theme?: ThemeId; font?: FontId }) => invoke<void>('set_appearance', change),
  setThemeFavourite: (id: ThemeId, favourite: boolean) => invoke<void>('set_theme_favourite', { id, favourite }),
  fileThemes: () => invoke<FileTheme[]>('file_themes'),
  openThemesFolder: () => invoke<void>('open_themes_folder'),
  /** Writes the colours shown as a theme file; returns its id and path. */
  saveTheme: (name: string, dark: boolean, vars: Record<string, string>) =>
    invoke<[ThemeId, string]>('save_theme', { name, dark, vars }),
  setAudition: (audition: AuditionSettings) => invoke<void>('set_audition', { audition }),
  setSplit: (split: number) => invoke<void>('set_split', { split }),
  setRearrange: (rearrange: Rearrange) => invoke<void>('set_rearrange', { rearrange }),
  recentFile: (path: string, remove = false) => invoke<void>('recent_file', { path, remove }),
  disclaimerAccepted: () => invoke<boolean>('disclaimer_accepted'),
  acceptDisclaimer: () => invoke<void>('accept_disclaimer'),
  quit: () => invoke<void>('quit'),
  getTags: () => invoke<Record<string, TagEntry>>('get_tags'),
  updateTags: (changes: TagChange[]) => invoke<Record<string, TagEntry>>('update_tags', { changes }),
};

export function onProgress(handler: (p: Progress) => void): Promise<UnlistenFn> {
  return listen<Progress>('progress', (event) => handler(event.payload));
}

export const USER_BANKS = ['U1', 'U2', 'U3', 'U4'] as const;
export const FACTORY_BANKS = ['F1', 'F2', 'F3', 'F4'] as const;
export const PROGRAMS_PER_BANK = 99;

export function slot(bank: string, program: number): string {
  return `${bank}:${String(program).padStart(2, '0')}`;
}

export function bankSlots(bank: string): string[] {
  return Array.from({ length: PROGRAMS_PER_BANK }, (_, i) => slot(bank, i + 1));
}

/** Every User slot, U1:01 to U4:99, in order. */
export const USER_SLOTS = USER_BANKS.flatMap(bankSlots);

/**
 * Pairs the slots of the dragged patches with consecutive slots from the drop
 * target, to swap them: [source, target] pairs, or why it can't be done.
 */
export function swapPlan(sources: string[], target: string): [string, string][] | string {
  if (sources.length === 1 && sources[0] === target) return []; // dropped back where it was
  const bank = target.slice(0, 2);
  const slots = bankSlots(bank);
  const start = slots.indexOf(target);
  const targets = slots.slice(start, start + sources.length);
  if (targets.length < sources.length) return `There aren't ${sources.length} slots from ${target} to the end of ${bank}.`;
  if (targets.some((t) => sources.includes(t))) {
    return 'Those slots overlap the ones being dragged. Drop them on slots outside the selection to swap.';
  }
  return sources.map((s, i) => [s, targets[i]]);
}

/**
 * Moves the patches in User slots `sources` so the first lands on `target` and
 * the rest follow in slot order; the patches in between shift up or down to
 * close the gap. U1 to U4 count as one run of slots. Returns [from, to] pairs
 * for the slots that change, or why it can't be done.
 */
export function movePlan(sources: string[], target: string): [string, string][] | string {
  const moving = USER_SLOTS.filter((s) => sources.includes(s));
  const rest = USER_SLOTS.filter((s) => !sources.includes(s));
  const at = USER_SLOTS.indexOf(target);
  if (at + moving.length > USER_SLOTS.length) {
    return `There aren't ${moving.length} slots from ${target} to the end of U4.`;
  }
  const order = [...rest.slice(0, at), ...moving, ...rest.slice(at)];
  return order.flatMap((from, i): [string, string][] => (from === USER_SLOTS[i] ? [] : [[from, USER_SLOTS[i]]]));
}

/** The slot `offset` places after `start` in the same bank, or null past program 99. */
export function offsetSlot(start: string, offset: number): string | null {
  const [bank, program] = start.split(':');
  const n = Number(program) + offset;
  return n <= PROGRAMS_PER_BANK ? slot(bank, n) : null;
}

export function isUserSlot(location: string): boolean {
  return location.startsWith('U');
}

export const MAX_NAME_LENGTH = 20;

/** Why a name can't be stored on a Prophet 12 (manual p.82), or null if it can. */
export function nameProblem(name: string): string | null {
  if (name.length > MAX_NAME_LENGTH) return `Longer than ${MAX_NAME_LENGTH} characters`;
  const bad = [...name].find((c) => c < ' ' || c > '}' || '*/:<>?\\|'.includes(c));
  return bad === undefined ? null : `“${bad}” can't be used in a name`;
}

export function errorText(e: unknown): string {
  return typeof e === 'string' ? e : e instanceof Error ? e.message : JSON.stringify(e);
}

/** Lowercase search words from a query, leaving out `#tag` and `is:` words; empty when there are none. */
export function searchTerms(query: string): string[] {
  return query
    .toLowerCase()
    .split(/\s+/)
    .filter((w) => w && !w.startsWith('#') && !w.startsWith('is:'));
}

/** What a list can be narrowed to with `is:` words in a search. */
export type SearchFilter = 'dup' | 'same' | 'differs' | 'missing';
const FILTERS: SearchFilter[] = ['dup', 'same', 'differs', 'missing'];

/** The `is:dup`, `is:same`, `is:differs` and `is:missing` words in a query. */
export function searchFilters(query: string): SearchFilter[] {
  return query
    .toLowerCase()
    .split(/\s+/)
    .filter((w) => w.startsWith('is:'))
    .map((w) => w.slice(3) as SearchFilter)
    .filter((f) => FILTERS.includes(f));
}

/** Lowercase tags searched for with `#tag` in a query, without the `#`. */
export function searchTags(query: string): string[] {
  return query
    .toLowerCase()
    .split(/\s+/)
    .filter((w) => w.startsWith('#') && w.length > 1)
    .map((w) => w.slice(1));
}

/** True if every searched tag starts one of the patch's tags, ignoring case. */
export function matchesTags(searched: string[], tags: string[]): boolean {
  return searched.every((s) => tags.some((t) => t.toLowerCase().startsWith(s)));
}

/** True if every term occurs in the patch name or its slot. */
export function matchesSearch(terms: string[], name: string, location: string): boolean {
  const haystack = `${name} ${location}`.toLowerCase();
  return terms.every((t) => haystack.includes(t));
}

/** Splits `text` into parts, marking those that match any search term. */
export function highlightParts(text: string, terms: string[]): { text: string; match: boolean }[] {
  const lower = text.toLowerCase();
  const marked = new Array<boolean>(text.length).fill(false);
  for (const term of terms) {
    for (let i = lower.indexOf(term); i !== -1; i = lower.indexOf(term, i + 1)) {
      marked.fill(true, i, i + term.length);
    }
  }
  const parts: { text: string; match: boolean }[] = [];
  for (let i = 0; i < text.length; i++) {
    const last = parts.at(-1);
    if (last && last.match === marked[i]) last.text += text[i];
    else parts.push({ text: text[i], match: marked[i] });
  }
  return parts;
}
