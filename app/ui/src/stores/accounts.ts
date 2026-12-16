// The association folder open, the year shown and its summary. Every change to the folder goes
// through `write`: it reloads the summary and the undo state afterwards.
import { defineStore } from 'pinia';
import { read } from 'src/api';
import type { Summary } from 'src/types';
import { message } from 'src/format';

interface Opened { name: string; years: number[]; current: number | null }

export const useAccounts = defineStore('accounts', {
  state: () => ({
    dir: localStorage.getItem('dir') as string | null,
    name: '',
    years: [] as number[],
    current: null as number | null, // oldest open year
    year: null as number | null,
    summary: null as Summary | null,
    error: '', // folder or summary could not be read
    undoWhat: null as string | null,
  }),
  getters: {
    opened: (s) => s.years.length > 0,
  },
  actions: {
    /** Opens a folder: its name and years. Throws when it is not an association folder. */
    async open(dir: string) {
      const a = await read<Opened>('open', { dir });
      this.dir = dir;
      localStorage.setItem('dir', dir);
      Object.assign(this, { name: a.name, years: a.years, current: a.current, error: '' });
      await this.refreshUndo();
    },
    /** Year to show by default: the last one viewed in this folder, else the oldest open one. */
    defaultYear(): number | null {
      const saved = Number(localStorage.getItem(`year:${this.dir}`));
      return this.years.includes(saved) ? saved : this.current;
    },
    async load(year: number) {
      this.year = year;
      localStorage.setItem(`year:${this.dir}`, String(year));
      try {
        this.summary = await read<Summary>('summary', { dir: this.dir, year });
        this.error = '';
      } catch (e) {
        this.summary = null;
        this.error = message(e);
      }
    },
    async refreshUndo() {
      this.undoWhat = this.dir ? await read<string | null>('last_action', { dir: this.dir }).catch(() => null) : null;
    },
    /** Runs a command that changes the folder, then reloads what is shown. */
    async write(cmd: string, args: Record<string, unknown> = {}) {
      try {
        return await read<unknown>(cmd, { dir: this.dir, year: this.year, ...args });
      } finally {
        await this.reload();
      }
    },
    /** After a change: years may have appeared or gone (next year, undo). */
    async reload() {
      if (!this.dir) return;
      await this.open(this.dir);
      if (this.year !== null && this.years.includes(this.year)) await this.load(this.year);
    },
    async undo() {
      const done = await read<string>('undo', { dir: this.dir });
      await this.reload();
      return done;
    },
  },
});
