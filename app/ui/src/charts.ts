// SVG charts drawn by hand (no library). Colors: slots of a palette checked for colour-blind readers.
export const SERIES = ['#257de0', '#f47230', '#00b894'];
export const SLICES = ['#257de0', '#f47230', '#00b894', '#f2a600', '#ee7fac', '#008a17', '#6a4ce2', '#ec4647'];
export const compact = new Intl.NumberFormat('fr-FR', { notation: 'compact', maximumFractionDigits: 1 });

/** ~4 round ticks covering [lo, hi]. */
export function ticks(lo: number, hi: number) {
  const raw = (hi - lo) / 5 || 1;
  const p = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * p).find((s) => s >= raw)!;
  const out: number[] = [];
  for (let v = Math.floor(lo / step) * step; v <= hi + step / 2; v += step) out.push(v);
  if (out.at(-1)! < hi) out.push(out.at(-1)! + step);
  return out;
}
