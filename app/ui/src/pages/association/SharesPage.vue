<!-- Share table of the year (clé de répartition): segments of road, lots; millièmes computed live. -->
<template>
  <div v-if="t">
    <p class="hint">Répartition de l'exercice {{ r.info!.year }}. Le propriétaire au 1er janvier paie l'année entière :
      une vente se reporte dans la répartition de l'exercice suivant.</p>

    <h2 class="section">Tronçons</h2>
    <q-markup-table flat bordered dense>
      <thead><tr><th class="text-left">Code</th><th class="text-left">Nom</th><th class="num">Longueur (m)</th><th /></tr></thead>
      <tbody><tr v-for="(s, i) in t.segments" :key="i">
        <td style="width: 7rem"><q-input v-model="s.id" dense outlined :disable="r.closed" /></td>
        <td><q-input v-model="s.label" dense outlined :disable="r.closed" /></td>
        <td style="width: 10rem">
          <q-input :model-value="s.length_m.replace('.', ',')" dense outlined input-class="num" :disable="r.closed"
            @update:model-value="(v) => (s.length_m = String(v ?? '').replace(/\s/g, '').replace(',', '.'))" />
        </td>
        <td style="width: 3rem"><q-btn v-if="!r.closed" flat round dense size="sm" icon="delete" @click="delSegment(i)"><q-tooltip>Supprimer</q-tooltip></q-btn></td>
      </tr></tbody>
    </q-markup-table>
    <q-btn v-if="!r.closed" class="q-mt-sm" outline no-caps color="primary" icon="add" label="Ajouter un tronçon" @click="t.segments.push({ id: '', label: '', length_m: '0' })" />

    <h2 class="section">Lots</h2>
    <q-markup-table flat bordered dense>
      <thead><tr><th class="text-left">Propriétaire</th><th class="text-left">Parcelles</th><th class="num">Logements</th>
        <th class="text-left">Tronçons desservis</th><th class="num">Millièmes</th><th /></tr></thead>
      <tbody><tr v-for="(l, i) in t.lots" :key="i">
        <td style="min-width: 14rem"><q-select v-model="l.member" :options="members" emit-value map-options dense outlined :disable="r.closed" /></td>
        <td style="width: 10rem">
          <q-input :model-value="l.parcels.join(' ')" dense outlined :disable="r.closed"
            @update:model-value="(v) => (l.parcels = String(v ?? '').split(/[\s,;]+/).filter(Boolean))" />
        </td>
        <td style="width: 7rem"><q-input v-model.number="l.dwellings" type="number" min="1" dense outlined input-class="num" :disable="r.closed" /></td>
        <td>
          <q-checkbox v-for="s in t.segments" :key="s.id" v-model="l.segments" :val="s.id" :label="s.id" dense class="q-mr-sm" :disable="r.closed" />
        </td>
        <td class="num">{{ pm ? fr(pm[l.member]) : '' }}</td>
        <td style="width: 3rem"><q-btn v-if="!r.closed" flat round dense size="sm" icon="delete" @click="t.lots.splice(i, 1)"><q-tooltip>Supprimer</q-tooltip></q-btn></td>
      </tr></tbody>
      <tfoot><tr class="total"><td colspan="4" class="text-left text-weight-medium">Total</td><td class="num text-weight-medium">{{ total }}</td><td /></tr></tfoot>
    </q-markup-table>
    <div v-if="!r.closed" class="row items-center q-gutter-md q-mt-sm">
      <q-btn outline no-caps color="primary" icon="add" label="Ajouter un lot" @click="addLot" />
      <span class="hint">Un même propriétaire peut avoir plusieurs lots : ses millièmes s'additionnent.</span>
    </div>
    <q-banner v-if="error" class="bg-red-1 text-negative q-mt-md" rounded>{{ error }}</q-banner>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useRules } from 'src/stores/rules';
import { read } from 'src/api';
import { message } from 'src/format';

const r = useRules();
const t = computed(() => r.A?.shares);
const members = computed(() => r.A!.members.map((m) => ({ value: m.id, label: m.name })));

function delSegment(i: number) {
  const id = t.value!.segments[i]!.id;
  t.value!.segments.splice(i, 1);
  t.value!.lots.forEach((l) => (l.segments = l.segments.filter((s) => s !== id)));
}
const addLot = () => t.value!.lots.push({ member: r.A!.members[0]?.id ?? '', parcels: [], dwellings: 1, segments: t.value!.segments.map((s) => s.id) });

// millièmes of the table as typed (computed by the Rust side, nothing saved)
const pm = ref<Record<string, string> | null>(null);
const error = ref('');
let timer: ReturnType<typeof setTimeout>;
watch(t, (table) => {
  clearTimeout(timer);
  timer = setTimeout(async () => {
    try {
      pm.value = await read<Record<string, string>>('preview_shares', { table });
      error.value = '';
    } catch (e) {
      pm.value = null;
      error.value = message(e);
    }
  }, 200);
}, { deep: true, immediate: true });
const fr = (v: string | number | undefined) => (v === undefined ? '—' : String(v).replace('.', ','));
const total = computed(() => (pm.value ? fr(Object.values(pm.value).reduce((s, v) => s + Number(v), 0).toFixed(3)) : ''));
</script>
