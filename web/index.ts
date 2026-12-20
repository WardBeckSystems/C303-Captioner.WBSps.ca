/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The faces of the captioners of the INTERCOM:
 * - C303 CAPTIONING MODULE, one module wide: the last one of each announcer turret's bucket (after the M466M, as the
 *   signal goes), and a bucket each for the M7880 panels and the lines. The words, the state, MODEL, LANGUAGE, CAPTION,
 *   SEND (turrets: the captions on the air to the network, ST 2110-40) and CLEAR.
 * - C304 CAPTIONING REMOTE: a strip on the terminal itself (the M7886 turret, the M7880 panel), also in its own window:
 *   CAPTION of its C303, and the last words.
 *
 * Why: the user asked for it (user, 2026-12-16: "I would like each announcer to go through a closed caption module. So
 * we need a C303", "each whisper module should be independent", "the C304 is a remote for this and should be on the
 * terminal").
 *
 * Each face is drawn one time and starts dark; `paint` writes what changed. Why: a word must not draw a module again.
 * Used by: COMS.WBSps.ca/web, through src/app/captioner-feed.ts.
 */
import type { ApiTarget } from '../../src/app/api-hover';
import { dotNameSvg, type DotColour } from '../../src/views/xtm/lib/dot-name';
import { openDotMenu, dotMenuOpenFrom, closeDotMenu, type DotChoice } from '../../src/views/xtm/lib/dot-select';
import { captioner } from './state';
import type { C303 } from './api-types';
export { captioner };

/** The window of words of a C303: characters across and rows; and of a C304. */
const WINDOW_COLUMNS = 12, ROWS = 12, REMOTE_COLUMNS = 20, REMOTE_ROWS = 2;
/** The names of the languages. Why: the Tap gives Whisper's codes. */
const LANGUAGE_NAMES: Record<string, string> = { en: 'ENGLISH', fr: 'FRANCAIS', es: 'ESPANOL', de: 'DEUTSCH', it: 'ITALIANO', pt: 'PORTUG', nl: 'NEDERL', sv: 'SVENSKA', pl: 'POLSKI', uk: 'UKRAIN', ja: 'JAPANESE', zh: 'CHINESE' };
const escapeHtml = (value: unknown): string => String(value ?? '').replace(/[&<>"]/g, (character) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[character]!));

/** Gives the plain name of a talker: ANNOUNCER 3, PANEL 1, LINE 2. */
const plain = (id: string): string => `${id.startsWith('stn') ? 'ANNOUNCER' : id.startsWith('pnl') ? 'PANEL' : 'LINE'} ${id.replace(/\D/g, '')}`;

/** Gives the C303 of `id` in its slot. `name` is the talker's own name, `rack` starts a bucket or a tab with it. */
export function c303Html(id: string, name: string, rack = ''): string {
  const air = id.startsWith('stn'), who = name || plain(id);
  const key = (action: string, label: string) => `<button type="button" class="wbs-key" data-c303-do="${action}" aria-pressed="false">${label}</button>`;
  const ring = (action: string, title: string) => `<div class="wbs-mod-grp" data-title="${title}"><span class="c303-glass c303-pick" data-c303-do="${action}" role="button" tabindex="0" aria-haspopup="listbox"></span></div>`;
  return `<div class="ir-slot coms-slot c303-slot" data-rack-units="1"${rack ? ` data-rack-break="${rack}"` : ''}>
    <section class="wbs-mod ir-mod c303" data-c303="${id}" aria-label="${escapeHtml(`C303 ${who} captions`)}">
      <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>C303</span></div>
      <div class="wbs-mod-does">Captioning</div>
      <div class="wbs-mod-grp"><span class="c303-glass c303-who" title="${escapeHtml(`${plain(id)}: what this C303 hears`)}">${dotNameSvg(who, WINDOW_COLUMNS, 'red')}</span></div>
      <div class="wbs-mod-grp c303-words" data-title="CAPTIONS"><div class="c303-glass c303-text" role="log" aria-label="${escapeHtml(`The words of ${who}`)}"></div></div>
      <div class="wbs-mod-grp" data-title="WHISPER"><div class="c303-state"><i class="c303-lamp" data-c303-lamp="live"></i><span class="c303-glass" data-c303-state></span></div></div>
      <div class="c303-two">${ring('size', 'MODEL')}${ring('lang', 'LANGUAGE')}</div>
      <div class="wbs-mod-grp c303-foot"><div class="wbs-keys" style="--wbs-keys:${air ? 3 : 2}">${key('enable', 'CAPTION')}${air ? key('send', 'SEND') : ''}<button type="button" class="wbs-key" data-c303-do="clear">CLEAR</button></div></div>
    </section></div>`;
}

/** Gives the C304 of `id`, a strip at `style` on the face of its terminal. */
export const c304Html = (id: string, style: string): string => `<div class="c304" data-c304="${id}" style="${style}" role="group" aria-label="${escapeHtml(`C304 remote: captions of ${plain(id)}`)}">
  <button type="button" class="wbs-key" data-c303-do="enable" aria-pressed="false">CAPTION</button>
  <i class="c303-lamp" data-c303-lamp="live"></i><span class="c304-no">C304</span>
  <div class="c303-glass c304-text" role="log" aria-label="The last words"></div></div>`;

/** Cuts a text into rows of `cols` characters, between words (a longer word is cut). */
function rowsOf(text: string, columns: number): string[] {
  const out: string[] = [];
  for (let word of text.split(/\s+/).filter(Boolean)) {
    const last = out[out.length - 1];
    if (last !== undefined && last.length + 1 + word.length <= columns) { out[out.length - 1] = `${last} ${word}`; continue; }
    while (word.length > columns) { out.push(word.slice(0, columns)); word = word.slice(columns); }
    if (word) out.push(word);
  }
  return out;
}

/** Gives the state in words, its colour, and the lamp: green while it hears or writes, red for a fault. */
export function stateOf(unit: C303 | undefined): [string, DotColour, '' | 'lit' | 'bad'] {
  if (!unit) return [captioner.gone, 'red', ''];
  const fault = captioner.failed[unit.id] || unit.error;
  if (unit.state === 'download') return [`LOAD ${Math.round(unit.progress * 100)}%`, 'yellow', ''];
  if (fault) return ['FAULT', 'red', 'bad'];
  if (unit.state === 'loading') return ['LOADING', 'yellow', ''];
  const on = unit.state === 'listening' || unit.state === 'writing';
  return [on && !unit.talking ? 'READY' : unit.state.toUpperCase(), on ? 'green' : 'red', on && unit.talking ? 'lit' : ''];
}

/**
 * Writes the last words into a window, newest at the foot. Words on the air are green, words to people only are red,
 * dim and with a bar at their left (.c303-private). Why: a look can draw the red screens green (Ward-Beck.com).
 */
function words(element: HTMLElement | null, unit: C303 | undefined, columns: number, rows: number): void {
  if (!element) return;
  const all: { text: string; ink: DotColour }[] = [];
  // The rows of one talk flow on as one text. Why: a 32-letter row cut again would leave half rows.
  for (const row of unit?.rows ?? []) {
    const ink: DotColour = row.air ? 'green' : 'red', last = all[all.length - 1];
    if (last && last.ink === ink) last.text += ` ${row.text}`; else all.push({ text: row.text, ink });
  }
  const cut = all.flatMap((part) => rowsOf(part.text, columns).map((text) => ({ text, ink: part.ink }))).slice(-rows);
  const key = JSON.stringify(cut);
  if (element.dataset.shown === key && element.firstElementChild) return;
  element.dataset.shown = key;
  while (cut.length < rows) cut.unshift({ text: '', ink: 'red' });
  element.innerHTML = cut.map((row) => `<span${row.text && row.ink === 'red' ? ' class="c303-private"' : ''}>${dotNameSvg(row.text, columns, row.ink)}</span>`).join('');
}

/** Writes a text into a screen when it changed. */
function screen(element: HTMLElement | null, text: string, columns: number, ink: DotColour): void {
  if (!element || (element.dataset.shown === `${text}|${ink}` && element.firstElementChild)) return;
  element.dataset.shown = `${text}|${ink}`;
  element.innerHTML = dotNameSvg(text, columns, ink);
}

/** Writes the state of each C303 and C304 under `root`. Why: after a poll, and after a face is drawn. */
export function paint(root: HTMLElement): void {
  root.querySelectorAll<HTMLElement>('[data-c303], [data-c304]').forEach((face) => {
    const id = (face.dataset.c303 ?? face.dataset.c304)!, unit = captioner.unit(id), [stateWords, ink, lamp] = stateOf(unit);
    const find = (selector: string) => face.querySelector<HTMLElement>(selector);
    const fault = (unit && (captioner.failed[id] || unit.error)) || '';
    const says = fault || (unit ? `${stateWords}: ${unit.lag_s} s from the last word to the text${unit.dropped ? `, ${unit.dropped} phrases lost: take a smaller model` : ''}` : stateWords);
    face.querySelectorAll<HTMLElement>('[data-c303-lamp]').forEach((lampElement) => { lampElement.classList.toggle('lit', lamp === 'lit'); lampElement.classList.toggle('bad', lamp === 'bad'); lampElement.title = says; });
    for (const [action, on, title] of [
      ['enable', !!unit?.enable, unit ? `CAPTION: ${unit.enable ? 'writing down what is said: press to stop' : 'write down what is said, on this machine'}` : stateWords],
      ['send', !!unit?.send, captioner.reply?.refused || (unit ? `SEND: ${unit.send ? `the captions on the air go to ${unit.dest} (ST 2110-40): press to stop` : `send the captions on the air to the network too, ST 2110-40 to ${unit.dest}`}` : stateWords)],
    ] as const) {
      const button = find(`button[data-c303-do="${action}"]`);
      if (!button) continue;
      button.classList.toggle('active', on);
      if (button.getAttribute('aria-pressed') !== String(on)) button.setAttribute('aria-pressed', String(on));
      button.title = title;
    }
    if (face.dataset.c304) { words(find('.c304-text'), unit, REMOTE_COLUMNS, REMOTE_ROWS); return; }
    words(find('.c303-text'), unit, WINDOW_COLUMNS, ROWS);
    const stateScreen = find('[data-c303-state]');
    screen(stateScreen, stateWords, 10, ink);
    if (stateScreen) stateScreen.title = says;
    screen(find('[data-c303-do="size"]'), unit?.size.toUpperCase() ?? '', 6, 'red');
    screen(find('[data-c303-do="lang"]'), unit ? LANGUAGE_NAMES[unit.lang] ?? unit.lang.toUpperCase() : '', 8, 'red');
  });
}

/** Handles a click or a key press on a C303 or a C304. Gives true when it was one. */
export function press(clickEvent: Event): boolean {
  const control = (clickEvent.target as HTMLElement).closest<HTMLElement>('[data-c303-do]');
  const face = control?.closest<HTMLElement>('[data-c303], [data-c304]');
  if (!control || !face) return false;
  const id = (face.dataset.c303 ?? face.dataset.c304)!, unit = captioner.unit(id), action = control.dataset.c303Do!;
  // Enter on a real button makes a click of its own.
  if (clickEvent.type === 'keydown' && control instanceof HTMLButtonElement) return false;
  clickEvent.preventDefault();
  if (!unit) return true;
  if (action === 'enable') void captioner.set({ id, enable: !unit.enable });
  else if (action === 'send') void captioner.set({ id, send: !unit.send });
  else if (action === 'clear') void captioner.set({ id, clear: true });
  else if (dotMenuOpenFrom(control)) closeDotMenu();
  else {
    const choices: DotChoice[] = action === 'size'
      ? captioner.reply!.models.map((model) => ({ value: model.size, label: `${model.size.toUpperCase()} ${model.mb} MB${model.here ? '' : ' DOWNLOAD'}`, title: model.here ? 'On this machine' : 'Downloaded from huggingface.co at the next word' }))
      : captioner.reply!.langs.map((language) => ({ value: language, label: LANGUAGE_NAMES[language] ?? language.toUpperCase() }));
    openDotMenu(control, choices, action === 'size' ? unit.size : unit.lang, (value) => void captioner.set({ id, [action]: value }), undefined, `C303 ${plain(id)} ${action === 'size' ? 'model' : 'language'}`);
  }
  return true;
}

/** Gives the API (Application Programming Interface) call of a control, for the API hover. */
export function api(hovered: HTMLElement): ApiTarget | null {
  const action = hovered.dataset?.c303Do, face = hovered.closest<HTMLElement>('[data-c303], [data-c304]');
  const id = face?.dataset.c303 ?? face?.dataset.c304, unit = id ? captioner.unit(id) : undefined;
  if (!action || !id || !unit) return null;
  const value = action === 'clear' ? `${unit.rows.length} rows` : String(unit[action as 'enable' | 'send' | 'size' | 'lang']);
  const body = { id, [action]: action === 'clear' ? true : action === 'enable' || action === 'send' ? !unit[action] : unit[action as 'size' | 'lang'] };
  const range = { size: 'tiny | base | small', lang: captioner.reply!.langs.join(' | ') }[action] ?? 'true | false';
  return { module: `${face!.dataset.c304 ? 'C304 remote' : 'C303 captioning'}, ${plain(id)}`, does: 'Speech to text of one talker, its own Whisper on this machine', control: action.toUpperCase(), value, range, method: 'POST', path: '/api/c303', body, read: `/api/c303 → .units[id=${id}].${action}` } as ApiTarget;
}
