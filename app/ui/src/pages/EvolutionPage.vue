<!-- Évolution: key figures of every year, as line charts. -->
<template>
  <div>
    <q-resize-observer @resize="(e) => (width = e.width)" />
    <q-banner v-if="error" class="bg-red-1 text-negative" rounded>{{ error }}</q-banner>
    <p v-else-if="ys && ys.length < 2" class="hint">Les graphiques apparaissent dès que le dossier contient au moins deux exercices.</p>
    <template v-else-if="ys && width">
      <h2 class="section q-mt-none">Budget et dépenses réalisées</h2>
      <LineChart :years="ys" :series="spend" :width="width" :current="a.year" />
      <FiguresTable :years="ys" :rows="spend" />

      <h2 class="section">Trésorerie au 31 décembre</h2>
      <p class="hint">Banque = soldes des propriétaires (avances − retards) + dettes fournisseurs + écart de contrôle.</p>
      <LineChart :years="ys" :series="cash" :width="width" :current="a.year" />
      <FiguresTable :years="ys" :rows="cash" />

      <h2 class="section">Dépenses réalisées par rubrique</h2>
      <p class="hint">Même échelle pour toutes les rubriques. Un montant négatif : dépense estimée les années précédentes, finalement moins chère.</p>
      <div class="multiples">
        <div v-for="g in groups" :key="g.name">
          <h3 class="section">{{ g.name }}</h3>
          <LineChart :years="ys" :series="[g]" :width="small" :height="160" :domain="domain" :current="a.year" :temp="temp(g.name)" />
        </div>
      </div>
      <FiguresTable :years="ys" :rows="groups" />
      <p v-if="ys.some((y) => !y.closed)" class="hint">* exercice en cours : chiffres provisoires.</p>
    </template>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import LineChart from 'components/LineChart.vue';
import FiguresTable from 'components/FiguresTable.vue';
import { useAccounts } from 'src/stores/accounts';
import { read } from 'src/api';
import { SERIES } from 'src/charts';
import { message } from 'src/format';
import type { YearFigures } from 'src/types';

const a = useAccounts();
const ys = ref<YearFigures[] | null>(null);
const error = ref('');
const width = ref(0);
onMounted(async () => {
  try {
    ys.value = await read<YearFigures[]>('evolution', { dir: a.dir });
  } catch (e) {
    error.value = message(e);
  }
});

const num = (k: 'budget' | 'realized' | 'bank' | 'balances' | 'debts') => ys.value!.map((y) => Number(y[k]));
const spend = computed(() => [
  { name: 'Budget voté', color: SERIES[0]!, values: num('budget') },
  { name: 'Dépenses réalisées', color: SERIES[1]!, values: num('realized') },
]);
const cash = computed(() => [
  { name: 'Banque au 31/12', color: SERIES[0]!, values: num('bank') },
  { name: 'Soldes des propriétaires', color: SERIES[1]!, values: num('balances') },
  { name: 'Dettes fournisseurs', color: SERIES[2]!, values: num('debts') },
]);
// areas of expense: every group seen in any year, in the order of the latest year
const groups = computed(() => {
  const labels = [...new Set(ys.value!.toReversed().flatMap((y) => y.groups.map((g) => g.label)))];
  return labels.map((l) => ({ name: l, color: SERIES[0]!, values: ys.value!.map((y) => Number(y.groups.find((g) => g.label === l)?.amount ?? 0)) }));
});
// mean winter temperature (hivers.toml), on the chart of its group
function temp(group: string) {
  const values = ys.value!.map((y) => (y.winter?.group === group ? y.winter.temperature : null));
  return values.some((v) => v !== null) ? { name: 'Température moyenne de l\'hiver', color: SERIES[1]!, values } : null;
}
const domain = computed<[number, number]>(() => {
  const flat = groups.value.flatMap((g) => g.values);
  return [Math.min(0, ...flat), Math.max(0, ...flat)];
});
// small multiples drawn at their real size, so that the text keeps its size
const small = computed(() => {
  const cols = Math.max(1, Math.floor((width.value + 12) / (300 + 12)));
  return Math.floor((width.value - 12 * (cols - 1)) / cols);
});
</script>
