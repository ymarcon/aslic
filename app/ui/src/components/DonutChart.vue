<!-- Parts of a positive total as a ring, the total in the middle. -->
<template>
  <figure class="q-ma-none text-center">
    <figcaption class="text-weight-medium q-mb-xs">{{ title }}</figcaption>
    <svg viewBox="0 0 180 180" width="180" height="180" class="chart" role="img">
      <path v-for="s in slices" :key="s.name" :d="s.d" :fill="s.color" class="slice" fill-rule="evenodd">
        <title>{{ s.name }} : {{ money(s.value) }} ({{ Math.round((100 * s.value) / total) }} %)</title>
      </path>
      <text x="90" y="88" text-anchor="middle" class="d-total">{{ compact.format(total) }} €</text>
      <text x="90" y="106" text-anchor="middle" class="tick">{{ sub }}</text>
    </svg>
  </figure>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { compact } from 'src/charts';
import { money } from 'src/format';

const p = withDefaults(defineProps<{ parts: { name: string; color: string; value: number }[]; total: number; title: string; sub?: string }>(), { sub: 'total' });
const R = 80, r = 50, C = 90;
const pt = (a: number, rad: number) => `${C + rad * Math.sin(a)},${C - rad * Math.cos(a)}`;
const slices = computed(() => {
  let a = 0;
  return p.parts.map((part) => {
    const da = (2 * Math.PI * part.value) / p.total;
    const big = da > Math.PI ? 1 : 0;
    // a full circle cannot be one arc: draw it in two halves
    const d = da >= 2 * Math.PI - 1e-6
      ? `M${pt(0, R)}A${R},${R} 0 1 1 ${pt(Math.PI, R)}A${R},${R} 0 1 1 ${pt(0, R)}ZM${pt(0, r)}A${r},${r} 0 1 0 ${pt(Math.PI, r)}A${r},${r} 0 1 0 ${pt(0, r)}Z`
      : `M${pt(a, R)}A${R},${R} 0 ${big} 1 ${pt(a + da, R)}L${pt(a + da, r)}A${r},${r} 0 ${big} 0 ${pt(a, r)}Z`;
    a += da;
    return { ...part, d };
  });
});
</script>
