<!-- Relevés bancaires: the year's bank statements (PDF, in <year>/releves/), upload and delete. -->
<template>
  <div v-if="s">
    <q-card v-if="edit" flat bordered class="q-mb-md"><q-card-section class="row items-center q-gutter-sm">
      <span class="col hint">Relevés de compte (PDF) de l'exercice, tels que la banque les envoie.</span>
      <q-btn unelevated no-caps color="primary" icon="upload_file" label="Ajouter des relevés…" @click="addDocuments('releves')" />
    </q-card-section></q-card>

    <q-table :rows="rows" :columns="columns" row-key="name" flat bordered dense :pagination="{ rowsPerPage: 0 }" hide-bottom
      no-data-label="Aucun relevé.">
      <template #body-cell-name="p">
        <q-td :props="p"><a href="#" @click.prevent="openDocument(p.row.name, 'releves')">{{ p.row.name }}</a></q-td>
      </template>
      <template #body-cell-actions="p">
        <q-td :props="p">
          <q-btn v-if="edit" flat round dense size="sm" icon="delete" @click="del(p.row.name)"><q-tooltip>Supprimer</q-tooltip></q-btn>
        </q-td>
      </template>
    </q-table>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { Notify } from 'quasar';
import { useAccounts } from 'src/stores/accounts';
import { message } from 'src/format';
import { text } from 'src/table';
import { confirm } from 'src/write';
import { addDocuments, openDocument } from 'src/documents';

const a = useAccounts();
const s = computed(() => a.summary!);
const edit = computed(() => !s.value.closed);
const rows = computed(() => s.value.statements.map((name) => ({ name })));

const columns = [
  text<{ name: string }>('name', 'Relevé', 'name'),
  text('actions', '', () => '', { sortable: false }),
];

async function del(name: string) {
  if (!(await confirm('Suppression', `Supprimer le relevé « ${name} » ?\nLe fichier est effacé du dossier (« Annuler » ne le rétablit pas).`, 'Supprimer'))) return;
  try {
    await a.write('delete_document', { kind: 'releves', name });
    Notify.create({ type: 'positive', message: 'Relevé supprimé.' });
  } catch (e) {
    Notify.create({ type: 'negative', message: message(e), timeout: 0, closeBtn: 'Fermer' });
  }
}
</script>
