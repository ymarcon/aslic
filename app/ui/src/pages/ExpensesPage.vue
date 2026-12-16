<!-- Dépenses: budget (editable while the year is open) and realized, last year as reference;
     then budget and realized split by area as two donuts. -->
<template>
  <div v-if="s">
    <q-card v-if="edit" flat bordered class="q-mb-md"><q-card-section class="row items-center q-gutter-md">
      <DateInput v-model="ag" label="Budget voté en AG le" />
      <span class="hint col">Laisser vide tant que le budget est un projet.</span>
      <q-btn unelevated no-caps color="primary" icon="save" label="Enregistrer le budget" :loading="busy" @click="save" />
    </q-card-section></q-card>

    <q-markup-table flat bordered dense separator="horizontal">
      <thead><tr>
        <th class="text-left">Poste</th>
        <template v-if="s.has_prev"><th class="num ref">Budget {{ s.year - 1 }}</th><th class="num ref">Réalisé {{ s.year - 1 }}</th></template>
        <th class="num">Budget {{ s.year }}</th><th class="num">Réalisé {{ s.year }}</th><th class="num">Écart</th>
      </tr></thead>
      <tbody>
        <tr v-for="l in lines" :key="l.key" :class="l.cls">
          <td class="text-left" :style="l.cat && l.indent ? 'padding-left: 2rem' : ''">{{ l.label }}</td>
          <template v-if="s.has_prev">
            <td class="num ref">{{ money(sum(l.cs, 'prev_budget')) }}</td><td class="num ref">{{ money(sum(l.cs, 'prev_realized')) }}</td>
          </template>
          <td class="num">
            <q-input v-if="edit && l.cat" v-model="budget[l.cat.id]" dense borderless input-class="num" placeholder="0" :aria-label="`Budget ${l.label}`" style="width: 8rem; margin-left: auto" />
            <template v-else>{{ money(budgetOf(l.cs)) }}</template>
          </td>
          <td class="num">{{ money(sum(l.cs, 'realized')) }}</td>
          <td class="num"><Bal :v="budgetOf(l.cs) - sum(l.cs, 'realized')" /></td>
        </tr>
      </tbody>
    </q-markup-table>

    <template v-if="tb || tr">
      <h2 class="section">Répartition par rubrique</h2>
      <div class="row items-start" style="gap: 24px">
        <DonutChart v-if="tb" :parts="pos('budget')" :total="tb" :title="`Budget ${s.year}`" />
        <DonutChart v-if="tr" :parts="pos('realized')" :total="tr" :title="`Réalisé ${s.year}${s.closed ? '' : ' (en cours)'}`" :sub="neg.length ? 'hors négatifs' : 'total'" />
        <q-markup-table flat dense class="col">
          <thead><tr><th class="text-left">Rubrique</th><th class="num">Budget</th><th /><th class="num">Réalisé</th><th /></tr></thead>
          <tbody><tr v-for="g in groups" :key="g.name">
            <td class="text-left"><i class="swatch" :style="{ background: g.color }" />{{ g.name }}</td>
            <td class="num">{{ money(g.budget) }}</td><td class="num muted">{{ pct(g.budget, tb) }}</td>
            <td class="num">{{ money(g.realized) }}</td><td class="num muted">{{ pct(g.realized, tr) }}</td>
          </tr></tbody>
        </q-markup-table>
      </div>
      <p v-if="neg.length" class="hint q-mt-sm">
        Non dessiné (montant négatif : dépense estimée les années précédentes, finalement moins chère) :
        {{ neg.map((g) => `${g.name} ${money(g.realized)}`).join(', ') }}.
      </p>
    </template>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import Bal from 'components/Bal.vue';
import DateInput from 'components/DateInput.vue';
import DonutChart from 'components/DonutChart.vue';
import { useAccounts } from 'src/stores/accounts';
import { frAmount, frDate, isoDate, message, money, num, sum } from 'src/format';
import { SLICES } from 'src/charts';
import type { Category } from 'src/types';
import { run } from 'src/write';
import { Notify } from 'quasar';

const a = useAccounts();
const s = computed(() => a.summary!);
const edit = computed(() => !s.value.closed);

// what is typed, reset when the year (or the saved budget) changes
const budget = ref<Record<string, string>>({});
const ag = ref('');
watch(s, (x) => {
  budget.value = Object.fromEntries(x.categories.map((c) => [c.id, frAmount(c.budget)]));
  ag.value = x.ag_date ? frDate(x.ag_date) : '';
}, { immediate: true });
// live subtotals while typing
const budgetOf = (cs: Category[]) => (edit.value ? cs.reduce((t, c) => t + num(budget.value[c.id] ?? ''), 0) : sum(cs, 'budget'));

interface Line { key: string; label: string; cs: Category[]; cls?: string; cat?: Category; indent?: boolean }
const lines = computed(() => {
  const out: Line[] = [];
  const cats = s.value.categories;
  for (const g of [...new Set(cats.map((c) => c.group))]) {
    const cs = cats.filter((c) => c.group === g);
    if (cs.length === 1 && cs[0]!.label === g) out.push({ key: cs[0]!.id, label: g, cs, cat: cs[0]! });
    else {
      out.push({ key: `g:${g}`, label: g, cs, cls: 'group' });
      for (const c of cs) out.push({ key: c.id, label: c.label, cs: [c], cat: c, indent: true });
    }
  }
  out.push({ key: 'total', label: 'Total', cs: cats, cls: 'total' });
  return out;
});

const busy = ref(false);
async function save() {
  let agDate;
  try {
    agDate = isoDate(ag.value, "Date d'AG");
  } catch (e) {
    Notify.create({ type: 'negative', message: message(e) });
    return;
  }
  busy.value = true;
  await run('set_budget', { budget: budget.value, agDate }, 'Budget enregistré.');
  busy.value = false;
}

// --- donuts: a slice is a positive amount; a negative area (estimate higher than the real cost) is listed, not drawn
const groups = computed(() => {
  const out: { name: string; color: string; budget: number; realized: number }[] = [];
  for (const c of s.value.categories) {
    let g = out.find((x) => x.name === c.group);
    if (!g) out.push((g = { name: c.group, color: SLICES[out.length % SLICES.length]!, budget: 0, realized: 0 }));
    g.budget += Number(c.budget);
    g.realized += Number(c.realized);
  }
  return out;
});
const pos = (k: 'budget' | 'realized') => groups.value.filter((g) => g[k] > 0).map((g) => ({ name: g.name, color: g.color, value: g[k] }));
const tb = computed(() => pos('budget').reduce((t, p) => t + p.value, 0));
const tr = computed(() => pos('realized').reduce((t, p) => t + p.value, 0));
const neg = computed(() => groups.value.filter((g) => g.realized < 0));
const pct = (v: number, t: number) => (v > 0 && t ? `${Math.round((100 * v) / t)} %` : '');
</script>
