// Display helpers. No accounting here: figures come from the Rust commands.
const eur = new Intl.NumberFormat('fr-FR', { style: 'currency', currency: 'EUR' });
export const money = (s: string | number) => eur.format(Number(s));
/** CSS class of a balance: + = credit, − = owes. */
export const sign = (s: string | number) => (Number(s) < 0 ? 'neg' : Number(s) > 0 ? 'pos' : '');
export const sum = <T>(rows: T[], k: keyof T) => rows.reduce((t, r) => t + Number(r[k]), 0);
/** Amount as typed in French ("1 234,50 €") → number (0 when empty). */
export const num = (v: string | number) => Number(String(v).replace(/[\s €]/g, '').replace(',', '.')) || 0;
/** Two decimals, as the Rust side expects ("1234.50"). */
export const fixed = (n: number) => (Math.round(n * 100) / 100).toFixed(2);
/** 1234.5 → "1234,50" for an input field. */
export const frAmount = (n: string | number) => (Number(n) ? fixed(Number(n)).replace('.', ',') : '');

// Dates: shown and typed as dd/mm/yyyy, stored as yyyy-mm-dd.
export const frDate = (iso: string) => iso.split('-').reverse().join('/');
/** "5/3/2026", "05/03/26" → "2026-03-05"; "" → null; throws on anything else (31/02 included). */
export function isoDate(fr: string, what = 'Date'): string | null {
  const t = String(fr ?? '').trim();
  if (!t) return null;
  const m = t.match(/^(\d{1,2})[/.-](\d{1,2})[/.-](\d{2}|\d{4})$/);
  const [d, mo, y] = m ? [Number(m[1]), Number(m[2]), Number(m[3]!.length === 2 ? '20' + m[3] : m[3])] : [0, 0, 0];
  const ok = m && mo >= 1 && mo <= 12 && d >= 1 && d <= new Date(y, mo, 0).getDate();
  if (!ok) throw new Error(`${what} « ${t} » : à saisir au format jj/mm/aaaa.`);
  return `${y}-${String(mo).padStart(2, '0')}-${String(d).padStart(2, '0')}`;
}
/** Local date, yyyy-mm-dd. */
export const today = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
};
/** Message of a thrown value: the Rust commands reject with a plain string. */
export const message = (e: unknown) => (e instanceof Error ? e.message : String(e));
