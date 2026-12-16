<!-- Propriétaires: each owner's account for the year, then the transfers between owners. -->
<template>
  <div v-if="s">
    <q-table :rows="s.members" :columns="columns" row-key="id" flat bordered dense :pagination="{ rowsPerPage: 0 }" hide-bottom
      :table-row-class-fn="(m) => (assigned.has(m.id) ? '' : 'todo')">
      <template #body-cell-name="p">
        <q-td :props="p">{{ p.value }}<q-tooltip v-if="!assigned.has(p.row.id)">Aucune opération bancaire affectée à ce propriétaire</q-tooltip></q-td>
      </template>
      <template v-for="k in ['opening', 'transfers', 'closing']" :key="k" #[`body-cell-${k}`]="p">
        <q-td :props="p"><Bal :v="p.value" /></q-td>
      </template>
      <template #body-cell-due="p">
        <q-td :props="p" :class="{ neg: Number(p.value) > 0 }">{{ p.value === undefined ? '' : money(p.value) }}</q-td>
      </template>
      <template #bottom-row>
        <q-tr class="total">
          <q-td>Total</q-td><q-td />
          <q-td v-for="k in totals" :key="k" class="num">{{ money(sum(s.members, k)) }}</q-td>
        </q-tr>
      </template>
    </q-table>

    <template v-if="!s.closed || s.transfers.length">
      <div class="row items-center q-mt-lg">
        <h2 class="section col q-my-none">Transferts entre propriétaires</h2>
        <q-btn v-if="!s.closed" outline no-caps color="primary" icon="add" label="Ajouter un transfert" @click="add" />
      </div>
      <p class="hint">Un montant passe du compte d'un propriétaire à celui d'un autre, sans passer par la banque (ex. reprise du solde du vendeur par l'acheteur).</p>
      <q-table :rows="s.transfers" :columns="trColumns" row-key="idx" flat bordered dense :pagination="{ rowsPerPage: 0 }" hide-bottom
        no-data-label="Aucun transfert.">
        <template #body-cell-actions="p">
          <q-td :props="p">
            <q-btn v-if="!s.closed" flat round dense size="sm" icon="delete" @click="del(p.row)"><q-tooltip>Supprimer</q-tooltip></q-btn>
          </q-td>
        </template>
      </q-table>
    </template>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useQuasar } from 'quasar';
import Bal from 'components/Bal.vue';
import TransferDialog from 'components/TransferDialog.vue';
import { useAccounts } from 'src/stores/accounts';
import { money, sum } from 'src/format';
import { amount, date, text } from 'src/table';
import type { Member, Transfer } from 'src/types';
import { confirm, run } from 'src/write';

const a = useAccounts();
const $q = useQuasar();
const s = computed(() => a.summary!);
const assigned = computed(() => new Set(s.value.entries.map((e) => e.raw.member))); // owners with at least one bank line
const hasTransfers = computed(() => s.value.members.some((m) => Number(m.transfers) !== 0)); // column only when used
const columns = computed(() => [
  text<Member>('name', 'Propriétaire', 'name'),
  amount<Member>('permille', 'Millièmes', 'permille', { format: (v: string) => (Number(v) ? v : '—') }),
  amount<Member>('opening', 'Solde au 1er janv.'),
  amount<Member>('paid', 'Versé'),
  ...(hasTransfers.value ? [amount<Member>('transfers', 'Transferts')] : []),
  amount<Member>('call', `Appel ${s.value.year}`),
  amount<Member>('due', 'Reste à payer'),
  amount<Member>('charge', 'Quote-part réalisée'),
  amount<Member>('closing', "Solde fin d'exercice"),
]);
const totals = computed(() => (['opening', 'paid', ...(hasTransfers.value ? ['transfers'] : []), 'call', 'due', 'charge', 'closing'] as (keyof Member)[]));
const trColumns = [
  date<Transfer>('date', 'Date', 'date'), text<Transfer>('label', 'Libellé', 'label'),
  text<Transfer>('from', 'Du compte de', 'from'), text<Transfer>('to', 'Au compte de', 'to'),
  amount<Transfer>('amount', 'Montant'), text('actions', '', () => '', { sortable: false }),
];

const add = () => $q.dialog({ component: TransferDialog });
async function del(t: Transfer) {
  if (await confirm('Suppression', `Supprimer le transfert « ${t.label} » (${t.date}) ?`, 'Supprimer'))
    await run('put_transfer', { index: t.idx, original: t.raw, transfer: null }, 'Transfert supprimé.');
}
</script>
