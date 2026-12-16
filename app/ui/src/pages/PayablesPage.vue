<!-- Dettes: supplier debts still to pay. This year's are editable; carried ones are read-only. -->
<template>
  <div v-if="s">
    <q-card v-if="!s.closed" flat bordered class="q-mb-md"><q-card-section class="row items-center q-gutter-md">
      <span class="hint col">Dépenses de {{ s.year }} non payées à la clôture (facture pas encore reçue, estimation du déneigement…).
        Elles comptent dans le réalisé de {{ s.year }} ; leur règlement se fera depuis une opération bancaire de l'exercice suivant.</span>
      <q-btn outline no-caps color="primary" icon="add" label="Ajouter une dette" @click="open()" />
    </q-card-section></q-card>

    <q-table :rows="s.payables" :columns="columns" row-key="id" flat bordered dense :pagination="{ rowsPerPage: 0 }" hide-bottom
      no-data-label="Aucune dette en attente de règlement.">
      <template #body-cell-exercice="p">
        <q-td :props="p">{{ p.value }}<span v-if="p.value < s.year" class="hint"> (reportée)</span></q-td>
      </template>
      <template #body-cell-actions="p">
        <q-td :props="p">
          <template v-if="p.row.editable && !s.closed">
            <q-btn flat round dense size="sm" icon="edit" @click="open(p.row)"><q-tooltip>Modifier</q-tooltip></q-btn>
            <q-btn flat round dense size="sm" icon="delete" @click="del(p.row)"><q-tooltip>Supprimer</q-tooltip></q-btn>
          </template>
        </q-td>
      </template>
    </q-table>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useQuasar } from 'quasar';
import PayableDialog from 'components/PayableDialog.vue';
import { useAccounts } from 'src/stores/accounts';
import { amount, text } from 'src/table';
import type { Payable } from 'src/types';
import { confirm, run } from 'src/write';

const a = useAccounts();
const $q = useQuasar();
const s = computed(() => a.summary!);
const columns = [
  text<Payable>('label', 'Libellé', 'label'), text<Payable>('category', 'Poste', 'category_label'),
  text<Payable>('exercice', 'Exercice', 'exercice', { align: 'right' }), amount<Payable>('amount', 'Montant'),
  text('actions', '', () => '', { sortable: false }),
];
const open = (payable?: Payable) => $q.dialog({ component: PayableDialog, componentProps: { payable } });
async function del(p: Payable) {
  if (await confirm('Suppression', `Supprimer la dette « ${p.label} » ?`, 'Supprimer'))
    await run('put_payable', { id: p.id, payable: null }, 'Dette supprimée.');
}
</script>
