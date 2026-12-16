// Rules of one year (<year>/association.toml) being edited on the Association pages: a copy,
// written only by « Enregistrer ». A closed year's rules are read-only.
import { defineStore } from 'pinia';
import { read } from 'src/api';
import { useAccounts } from 'src/stores/accounts';

export interface Owner { id: string; name: string; address: string; letter?: string | null }
export interface Segment { id: string; label: string; length_m: string }
export interface Lot { member: string; parcels: string[]; dwellings: number; segments: string[] }
export interface Assoc {
  name: string; address: string; city: string; members: Owner[];
  shares: { segments: Segment[]; lots: Lot[] };
  letters: { call: string; payment: string; signature: string; variants: Record<string, string> };
  [k: string]: unknown; // other rules (categories…) are sent back as they came
}
interface Info { assoc: Assoc; year: number; closed: boolean; variants: string[]; used: string[]; placeholders: string[] }

export const useRules = defineStore('rules', {
  state: () => ({ info: null as Info | null, A: null as Assoc | null, saved: '' }),
  getters: {
    dirty: (s) => !!s.A && JSON.stringify(s.A) !== s.saved,
    closed: (s) => s.info?.closed ?? true,
    /** ids used in the year's accounts: cannot be renamed or removed */
    used: (s) => new Set(s.info?.used ?? []),
  },
  actions: {
    async load(year: number) {
      const info = await read<Info>('get_assoc', { dir: useAccounts().dir, year });
      this.info = info;
      this.A = structuredClone(info.assoc);
      this.saved = JSON.stringify(info.assoc);
    },
    /** Saves the copy; the following years are recalculated. */
    async save() {
      const a = useAccounts();
      await a.write('save_assoc', { year: this.info!.year, assoc: this.A });
      await this.load(this.info!.year);
    },
  },
});
