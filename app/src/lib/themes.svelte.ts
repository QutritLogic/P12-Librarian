import { api, type FileTheme, type ThemeId } from './api';

/** The CSS variables a theme sets (see app.css). */
export const THEME_VARS = [
  '--bg',
  '--surface',
  '--surface-2',
  '--hover',
  '--border',
  '--text',
  '--muted',
  '--accent',
  '--on-accent',
  '--ok',
  '--danger',
  '--highlight',
];

/** Themes from files (src-tauri/src/themes.rs): those that come with the app, then the user's. */
export const fileThemes = $state<{ list: FileTheme[] }>({ list: [] });

/** Whether a theme can be shown: built-in ones always, file ones if they read without error. */
export function usableTheme(id: ThemeId): boolean {
  if (!id.startsWith('kitty:') && !id.startsWith('user:')) return true;
  return fileThemes.list.some((t) => t.id === id && !t.error);
}

/** Reads the file themes and puts their colours on the page as [data-theme] rules, as app.css
 *  does for the built-in ones. */
export async function loadFileThemes() {
  try {
    fileThemes.list = await api.fileThemes();
  } catch (e) {
    console.warn(e);
    fileThemes.list = [];
  }
  let style = document.getElementById('file-themes');
  if (!style) {
    style = document.createElement('style');
    style.id = 'file-themes';
    document.head.append(style);
  }
  style.textContent = fileThemes.list
    .filter((t) => !t.error)
    .map(
      (t) =>
        `[data-theme="${CSS.escape(t.id)}"] {\n${t.vars.map(([k, v]) => `  ${k}: ${v};`).join('\n')}\n` +
        `  color-scheme: ${t.dark ? 'dark' : 'light'};\n}`,
    )
    .join('\n');
}
