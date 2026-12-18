<!-- Justificatifs: the year's invoices and receipts (PDF or images, in <year>/justificatifs/), upload,
     and the bank line each is linked to (one at most; a line can have several). -->
<template>
  <div v-if="s">
    <q-card v-if="edit" flat bordered class="q-mb-md"><q-card-section class="row items-center q-gutter-sm">
      <span v-if="free" class="col text-orange-10 text-weight-medium">{{ free }} justificatif(s) non rattaché(s) à une opération.</span>
      <span v-else class="col hint">Factures et reçus (PDF ou images) de l'exercice, rattachés aux opérations bancaires.</span>
      <q-btn unelevated no-caps color="primary" icon="upload_file" label="Ajouter des justificatifs…" @click="addDocuments()" />
    </q-card-section></q-card>

    <q-table :rows="s.documents" :columns="columns" row-key="name" flat bordered dense :pagination="{ rowsPerPage: 0 }" hide-bottom
      no-data-label="Aucun justificatif.">
      <template #body-cell-name="p">
        <q-td :props="p"><a href="#" @click.prevent="openDocument(p.row.name)">{{ p.row.name }}</a></q-td>
      </template>
      <template #body-cell-entry="p">
        <q-td :props="p" style="min-width: 380px">
          <q-select v-if="edit" :model-value="p.row.entry" :options="shown" emit-value map-options outlined dense options-dense clearable
            use-input input-debounce="0" :placeholder="p.row.entry === null ? '— non rattaché —' : undefined" @filter="filter" @update:model-value="(i) => link(p.row, i)" />
          <template v-else>{{ p.row.entry === null ? '' : lineLabel(byIdx.get(p.row.entry)!) }}</template>
        </q-td>
      </template>
      <template #body-cell-actions="p">
        <q-td :props="p">
          <q-btn v-if="edit" flat round dense size="sm" icon="delete" :disable="p.row.entry !== null" @click="del(p.row)">
            <q-tooltip>{{ p.row.entry === null ? 'Supprimer' : "Détacher d'abord de l'opération pour supprimer" }}</q-tooltip>
          </q-btn>
        </q-td>
      </template>
    </q-table>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue';
import { Notify } from 'quasar';
import { useAccounts } from 'src/stores/accounts';
import { message, money } from 'src/format';
import { text } from 'src/table';
import type { Doc, Entry } from 'src/types';
import { confirm, run } from 'src/write';
import { addDocuments, openDocument } from 'src/documents';

const a = useAccounts();
const s = computed(() => a.summary!);
const edit = computed(() => !s.value.closed);
const free = computed(() => s.value.documents.filter((d) => d.entry === null).length);
const byIdx = computed(() => new Map(s.value.entries.map((e) => [e.idx, e])));
const lineLabel = (e: Entry) => `${e.date} · ${e.label} · ${money(e.amount)}`;

// bank lines to link to; typing filters them
const options = computed(() => s.value.entries.map((e) => ({ value: e.idx, label: lineLabel(e) })));
const words = ref('');
const shown = computed(() => options.value.filter((o) => o.label.toLowerCase().includes(words.value)));
const filter = (t: string, update: (fn: () => void) => void) => update(() => (words.value = t.trim().toLowerCase()));

const columns = [
  text<Doc>('name', 'Justificatif', 'name'),
  text<Doc>('entry', 'Opération', (d) => (d.entry === null ? '' : lineLabel(byIdx.value.get(d.entry)!))),
  text('actions', '', () => '', { sortable: false }),
];

async function link(d: Doc, idx: number | null) {
  const e = idx === null ? null : byIdx.value.get(idx)!;
  await run('link_document', { name: d.name, index: idx, original: e?.raw ?? null },
    e ? `« ${d.name} » rattaché à « ${e.label} ».` : `« ${d.name} » détaché.`);
}
async function del(d: Doc) {
  if (!(await confirm('Suppression', `Supprimer le justificatif « ${d.name} » ?\nLe fichier est effacé du dossier (« Annuler » ne le rétablit pas).`, 'Supprimer'))) return;
  try {
    await a.write('delete_document', { kind: 'justificatifs', name: d.name });
    Notify.create({ type: 'positive', message: 'Justificatif supprimé.' });
  } catch (e) {
    Notify.create({ type: 'negative', message: message(e), timeout: 0, closeBtn: 'Fermer' });
  }
}
</script>
