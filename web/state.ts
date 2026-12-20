/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The state of the C303 Captioning Modules: the poll of GET /api/c303 and the POSTs. The Ward-Beck Audio Tap runs them
 * (rust/ in this repository), each one its own process with its own Whisper.
 *
 * Why a separate file: the C303 faces and the C304 remotes share one poll, only while one of them shows.
 */
import { ShownTimer, isShown } from '../../src/modules/visible-loop';
import { tapBase } from '../../src/core/tap-base';
import type { C303, C303Post, C303Reply } from './api-types';

/** The client. */
class Captioner {
  reply: C303Reply | null = null;
  /** What the window says with no C303: the Tap is away, or too old. */
  gone = 'NO TAP';
  /** The last refusal of a change, by C303. */
  failed: Record<string, string> = {};
  private busy = false;
  private roots = new Map<HTMLElement, () => void>();
  private timer = new ShownTimer(500, () => void this.poll());

  /** Polls twice a second while `seen` shows, and calls `paint` for what is under `root`. */
  watch(seen: Element, root: HTMLElement, paint: () => void): void { this.roots.set(root, paint); this.timer.watch(seen); }

  /** Gives one C303 (undefined: no Tap). */
  unit(id: string): C303 | undefined { return this.reply?.units.find((candidate) => candidate.id === id); }

  private emit(): void { this.roots.forEach((paint, root) => { if (isShown(root)) paint(); }); }

  private async poll(): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    try {
      const response = await fetch(`${tapBase()}/api/c303`, { cache: 'no-store' });
      const reply = response.ok ? await response.json() as C303Reply : null;
      this.reply = Array.isArray(reply?.units) ? reply : null;
      this.gone = 'UPDATE THE TAP';
    } catch { this.reply = null; this.gone = 'NO TAP'; } finally { this.busy = false; }
    this.emit();
  }

  /** Sends a change of one C303; the faces show it when the Tap answers. */
  async set(change: C303Post): Promise<void> {
    let fault = '';
    try {
      const response = await fetch(`${tapBase()}/api/c303`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(change) });
      const reply = await response.json() as C303Reply & { error?: string };
      if (response.ok && Array.isArray(reply.units)) this.reply = reply; else fault = String(reply.error ?? response.status);
    } catch { fault = 'NO TAP'; }
    this.failed[change.id] = fault;
    this.emit();
  }
}
/** The one client of the C303s. */
export const captioner = new Captioner();
