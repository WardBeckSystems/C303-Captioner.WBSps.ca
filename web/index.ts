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
const COLS = 12, ROWS = 12, R_COLS = 20, R_ROWS = 2;
/** The names of the languages. Why: the Tap gives Whisper's codes. */
const LANG: Record<string, string> = { en: 'ENGLISH', fr: 'FRANCAIS', es: 'ESPANOL', de: 'DEUTSCH', it: 'ITALIANO', pt: 'PORTUG', nl: 'NEDERL', sv: 'SVENSKA', pl: 'POLSKI', uk: 'UKRAIN', ja: 'JAPANESE', zh: 'CHINESE' };
const esc = (v: unknown): string => String(v ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]!));

/** Gives the plain name of a talker: ANNOUNCER 3, PANEL 1, LINE 2. */
const plain = (id: string): string => `${id.startsWith('stn') ? 'ANNOUNCER' : id.startsWith('pnl') ? 'PANEL' : 'LINE'} ${id.replace(/\D/g, '')}`;

/** Gives the C303 of `id` in its slot. `name` is the talker's own name, `rack` starts a bucket or a tab with it. */
export function c303Html(id: string, name: string, rack = ''): string {
  const air = id.startsWith('stn'), who = name || plain(id);
  const key = (k: string, label: string) => `<button type="button" class="wbs-key" data-c303-do="${k}" aria-pressed="false">${label}</button>`;
  const ring = (k: string, title: string) => `<div class="wbs-mod-grp" data-title="${title}"><span class="c303-glass c303-pick" data-c303-do="${k}" role="button" tabindex="0" aria-haspopup="listbox"></span></div>`;
  return `<div class="ir-slot coms-slot c303-slot" data-rack-units="1"${rack ? ` data-rack-break="${rack}"` : ''}>
    <section class="wbs-mod ir-mod c303" data-c303="${id}" aria-label="${esc(`C303 ${who} captions`)}">
      <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>C303</span></div>
      <div class="wbs-mod-does">Captioning</div>
      <div class="wbs-mod-grp"><span class="c303-glass c303-who" title="${esc(`${plain(id)}: what this C303 hears`)}">${dotNameSvg(who, COLS, 'red')}</span></div>
      <div class="wbs-mod-grp c303-words" data-title="CAPTIONS"><div class="c303-glass c303-text" role="log" aria-label="${esc(`The words of ${who}`)}"></div></div>
      <div class="wbs-mod-grp" data-title="SPEECH"><div class="c303-state"><i class="c303-lamp" data-c303-lamp="live"></i><span class="c303-glass" data-c303-state></span></div></div>
      <div class="c303-two">${ring('size', 'MODEL')}${ring('lang', 'LANGUAGE')}</div>
      <div class="wbs-mod-grp c303-foot"><div class="wbs-keys" style="--wbs-keys:${air ? 3 : 2}">${key('enable', 'CAPTION')}${air ? key('send', 'SEND') : ''}<button type="button" class="wbs-key" data-c303-do="clear">CLEAR</button></div></div>
    </section></div>`;
}

/** Gives the C304 of `id`, a strip at `style` on the face of its terminal. */
export const c304Html = (id: string, style: string): string => `<div class="c304" data-c304="${id}" style="${style}" role="group" aria-label="${esc(`C304 remote: captions of ${plain(id)}`)}">
  <button type="button" class="wbs-key" data-c303-do="enable" aria-pressed="false">CAPTION</button>
  <i class="c303-lamp" data-c303-lamp="live"></i><span class="c304-no">C304</span>
  <div class="c303-glass c304-text" role="log" aria-label="The last words"></div></div>`;

/** Cuts a text into rows of `cols` characters, between words (a longer word is cut). */
function rowsOf(text: string, cols: number): string[] {
  const out: string[] = [];
  for (let w of text.split(/\s+/).filter(Boolean)) {
    const last = out[out.length - 1];
    if (last !== undefined && last.length + 1 + w.length <= cols) { out[out.length - 1] = `${last} ${w}`; continue; }
    while (w.length > cols) { out.push(w.slice(0, cols)); w = w.slice(cols); }
    if (w) out.push(w);
  }
  return out;
}

/** Gives the state in words, its colour, and the lamp: green while it hears or writes, red for a fault. */
export function stateOf(u: C303 | undefined): [string, DotColour, '' | 'lit' | 'bad'] {
  if (!u) return [captioner.gone, 'red', ''];
  const fault = captioner.failed[u.id] || u.error;
  if (u.state === 'download') return [`LOAD ${Math.round(u.progress * 100)}%`, 'yellow', ''];
  if (fault) return ['FAULT', 'red', 'bad'];
  if (u.state === 'loading') return ['LOADING', 'yellow', ''];
  const on = u.state === 'listening' || u.state === 'writing';
  return [on && !u.talking ? 'READY' : u.state.toUpperCase(), on ? 'green' : 'red', on && u.talking ? 'lit' : ''];
}

/**
 * Writes the last words into a window, newest at the foot. Words on the air are green, words to people only are red,
 * dim and with a bar at their left (.c303-private). Why: a look can draw the red screens green (Ward-Beck.com).
 */
function words(el: HTMLElement | null, u: C303 | undefined, cols: number, rows: number): void {
  if (!el) return;
  const all: { t: string; ink: DotColour }[] = [];
  // The rows of one talk flow on as one text. Why: a 32-letter row cut again would leave half rows.
  for (const r of u?.rows ?? []) {
    const ink: DotColour = r.air ? 'green' : 'red', last = all[all.length - 1];
    if (last && last.ink === ink) last.t += ` ${r.text}`; else all.push({ t: r.text, ink });
  }
  const cut = all.flatMap((x) => rowsOf(x.t, cols).map((t) => ({ t, ink: x.ink }))).slice(-rows);
  const key = JSON.stringify(cut);
  if (el.dataset.shown === key && el.firstElementChild) return;
  el.dataset.shown = key;
  while (cut.length < rows) cut.unshift({ t: '', ink: 'red' });
  el.innerHTML = cut.map((r) => `<span${r.t && r.ink === 'red' ? ' class="c303-private"' : ''}>${dotNameSvg(r.t, cols, r.ink)}</span>`).join('');
}

/** Writes a text into a screen when it changed. */
function screen(el: HTMLElement | null, t: string, cols: number, ink: DotColour): void {
  if (!el || (el.dataset.shown === `${t}|${ink}` && el.firstElementChild)) return;
  el.dataset.shown = `${t}|${ink}`;
  el.innerHTML = dotNameSvg(t, cols, ink);
}

/** Writes the state of each C303 and C304 under `root`. Why: after a poll, and after a face is drawn. */
export function paint(root: HTMLElement): void {
  root.querySelectorAll<HTMLElement>('[data-c303], [data-c304]').forEach((m) => {
    const id = (m.dataset.c303 ?? m.dataset.c304)!, u = captioner.unit(id), [st, ink, lamp] = stateOf(u);
    const $ = (s: string) => m.querySelector<HTMLElement>(s);
    const fault = (u && (captioner.failed[id] || u.error)) || '';
    const says = fault || (u ? `${st}: ${u.lag_s} s from the last word to the text${u.dropped ? `, ${u.dropped} phrases lost: take a smaller model` : ''}` : st);
    m.querySelectorAll<HTMLElement>('[data-c303-lamp]').forEach((l) => { l.classList.toggle('lit', lamp === 'lit'); l.classList.toggle('bad', lamp === 'bad'); l.title = says; });
    for (const [k, on, title] of [
      ['enable', !!u?.enable, u ? `CAPTION: ${u.enable ? 'writing down what is said: press to stop' : 'write down what is said, on this machine'}` : st],
      ['send', !!u?.send, captioner.s?.refused || (u ? `SEND: ${u.send ? `the captions on the air go to ${u.dest} (ST 2110-40): press to stop` : `send the captions on the air to the network too, ST 2110-40 to ${u.dest}`}` : st)],
    ] as const) {
      const b = $(`button[data-c303-do="${k}"]`);
      if (!b) continue;
      b.classList.toggle('active', on);
      if (b.getAttribute('aria-pressed') !== String(on)) b.setAttribute('aria-pressed', String(on));
      b.title = title;
    }
    if (m.dataset.c304) { words($('.c304-text'), u, R_COLS, R_ROWS); return; }
    words($('.c303-text'), u, COLS, ROWS);
    const s = $('[data-c303-state]');
    screen(s, st, 10, ink);
    if (s) s.title = says;
    screen($('[data-c303-do="size"]'), u?.size.toUpperCase() ?? '', 6, 'red');
    screen($('[data-c303-do="lang"]'), u ? LANG[u.lang] ?? u.lang.toUpperCase() : '', 8, 'red');
  });
}

/** Handles a click or a key press on a C303 or a C304. Gives true when it was one. */
export function press(e: Event): boolean {
  const el = (e.target as HTMLElement).closest<HTMLElement>('[data-c303-do]');
  const mod = el?.closest<HTMLElement>('[data-c303], [data-c304]');
  if (!el || !mod) return false;
  const id = (mod.dataset.c303 ?? mod.dataset.c304)!, u = captioner.unit(id), k = el.dataset.c303Do!;
  // Enter on a real button makes a click of its own.
  if (e.type === 'keydown' && el instanceof HTMLButtonElement) return false;
  e.preventDefault();
  if (!u) return true;
  if (k === 'enable') void captioner.set({ id, enable: !u.enable });
  else if (k === 'send') void captioner.set({ id, send: !u.send });
  else if (k === 'clear') void captioner.set({ id, clear: true });
  else if (dotMenuOpenFrom(el)) closeDotMenu();
  else {
    const choices: DotChoice[] = k === 'size'
      ? captioner.s!.models.map((m) => ({ value: m.size, label: `${m.size.toUpperCase()} ${m.mb} MB${m.here ? '' : ' DOWNLOAD'}`, title: m.here ? 'On this machine' : 'Downloaded from huggingface.co at the next word' }))
      : captioner.s!.langs.map((l) => ({ value: l, label: LANG[l] ?? l.toUpperCase() }));
    openDotMenu(el, choices, k === 'size' ? u.size : u.lang, (v) => void captioner.set({ id, [k]: v }), undefined, `C303 ${plain(id)} ${k === 'size' ? 'model' : 'language'}`);
  }
  return true;
}

/** Gives the API call of a control, for the API hover. */
export function api(h: HTMLElement): ApiTarget | null {
  const k = h.dataset?.c303Do, mod = h.closest<HTMLElement>('[data-c303], [data-c304]');
  const id = mod?.dataset.c303 ?? mod?.dataset.c304, u = id ? captioner.unit(id) : undefined;
  if (!k || !id || !u) return null;
  const value = k === 'clear' ? `${u.rows.length} rows` : String(u[k as 'enable' | 'send' | 'size' | 'lang']);
  const body = { id, [k]: k === 'clear' ? true : k === 'enable' || k === 'send' ? !u[k] : u[k as 'size' | 'lang'] };
  const range = { size: 'tiny | base | small', lang: captioner.s!.langs.join(' | ') }[k] ?? 'true | false';
  return { module: `${mod!.dataset.c304 ? 'C304 remote' : 'C303 captioning'}, ${plain(id)}`, does: 'Speech to text of one talker, its own speech-to-text engine on this machine', control: k.toUpperCase(), value, range, method: 'POST', path: '/api/c303', body, read: `/api/c303 → .units[id=${id}].${k}` } as ApiTarget;
}
