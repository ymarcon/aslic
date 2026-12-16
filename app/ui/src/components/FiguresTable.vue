<!-- The figures of a chart as a table, years in columns (folded). -->
<template>
  <q-expansion-item dense label="Voir les chiffres" header-class="text-primary" class="q-mb-md">
    <q-markup-table flat bordered dense>
      <thead><tr><th /><th v-for="y in years" :key="y.year" class="num">{{ y.year }}{{ y.closed ? '' : '*' }}</th></tr></thead>
      <tbody><tr v-for="r in rows" :key="r.name">
        <td class="text-left">{{ r.name }}</td><td v-for="(v, i) in r.values" :key="i" class="num">{{ money(v) }}</td>
      </tr></tbody>
    </q-markup-table>
  </q-expansion-item>
</template>

<script setup lang="ts">
import { money } from 'src/format';
defineProps<{ years: { year: number; closed: boolean }[]; rows: { name: string; values: number[] }[] }>();
</script>
