<!-- Lines: one point per year, one line per series. `domain`: shared [lo, hi] (small multiples).
     Hovering a year shows a guide and every value of that year. `temp`: a dashed line in °C, right axis. -->
<template>
  <div>
    <div v-if="series.length > 1 || temp" class="legend">
      <span v-for="s in series" :key="s.name"><i :style="{ background: s.color }" />{{ s.name }}</span>
      <span v-if="temp"><i :style="{ background: temp.color }" />{{ temp.name }}</span>
    </div>
    <svg :viewBox="`0 0 ${W} ${H}`" :width="W" :height="H" class="chart" role="img">
      <g v-for="v in tk" :key="v">
        <line :x1="L" :x2="W - R" :y1="y(v)" :y2="y(v)" :class="v === 0 ? 'zero' : 'grid'" />
        <text :x="L - 6" :y="y(v) + 4" class="tick" text-anchor="end">{{ compact.format(v) }} €</text>
      </g>
      <text v-for="v in ttk" :key="`t${v}`" :x="W - R + 6" :y="ty(v) + 4" class="tick">{{ deg(v) }}</text>
      <g v-for="(yr, i) in years" :key="yr.year">
        <g class="col">
          <line :x1="x(i)" :x2="x(i)" :y1="T" :y2="H - B" class="cross" />
          <rect :x="L + gw * i" :y="T" :width="gw" :height="H - T - B" class="hit" />
          <title>{{ yr.year }}{{ series.map((s) => `\n${s.name} : ${money(s.values[i] ?? 0)}`).join('') }}{{ temp?.values[i] == null ? '' : `\n${temp.name} : ${deg(temp.values[i]!)}` }}</title>
        </g>
        <text :x="x(i)" :y="H - 6" text-anchor="middle" :class="['tick', { cur: yr.year === current }]">{{ yr.year }}{{ yr.closed ? '' : '*' }}</text>
      </g>
      <g v-for="s in series" :key="s.name">
        <polyline :points="s.values.map((v, i) => `${x(i)},${y(v)}`).join(' ')" :stroke="s.color" class="line" />
        <circle v-for="(v, i) in s.values" :key="i" :cx="x(i)" :cy="y(v)" r="4" :fill="s.color" class="dot" />
      </g>
      <g v-if="temp">
        <polyline :points="tpts.map(([i, v]) => `${x(i)},${ty(v)}`).join(' ')" :stroke="temp.color" class="line" stroke-dasharray="5 4" />
        <circle v-for="[i, v] in tpts" :key="i" :cx="x(i)" :cy="ty(v)" r="3.5" :fill="temp.color" class="dot" />
      </g>
    </svg>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { compact, ticks } from 'src/charts';
import { money } from 'src/format';

export interface Series { name: string; color: string; values: number[] }
const p = withDefaults(defineProps<{
  years: { year: number; closed: boolean }[]; series: Series[]; width?: number; height?: number;
  domain?: [number, number] | null; current?: number | null;
  temp?: { name: string; color: string; values: (number | null)[] } | null;
}>(), { width: 640, height: 240, domain: null, current: null, temp: null });

const L = 52, T = 12, B = 24;
const R = computed(() => (p.temp ? 46 : 16));
const W = computed(() => p.width), H = computed(() => p.height);
const tk = computed(() => {
  const all = p.series.flatMap((s) => s.values);
  const [lo, hi] = p.domain ?? [Math.min(0, ...all), Math.max(0, ...all)];
  return ticks(lo, hi);
});
const y = (v: number) => T + (H.value - T - B) * (1 - (v - tk.value[0]!) / (tk.value.at(-1)! - tk.value[0]!));
const gw = computed(() => (W.value - L - R.value) / p.years.length);
// temperature: points of the years that have one, own scale
const tpts = computed(() => (p.temp?.values ?? []).flatMap((v, i) => (v == null ? [] : [[i, v] as [number, number]])));
const ttk = computed(() => (tpts.value.length ? ticks(Math.min(...tpts.value.map((t) => t[1])), Math.max(...tpts.value.map((t) => t[1]))) : []));
const ty = (v: number) => T + (H.value - T - B) * (1 - (v - ttk.value[0]!) / (ttk.value.at(-1)! - ttk.value[0]!));
const deg = (v: number) => `${v.toLocaleString('fr-FR', { maximumFractionDigits: 1 })} °C`;
const x = (i: number) => L + gw.value * (i + 0.5);
</script>
