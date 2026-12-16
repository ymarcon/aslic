<!-- Add or change a debt of this year (a carried debt is read-only). -->
<template>
  <q-dialog ref="dialogRef" persistent @hide="onDialogHide">
    <q-card style="min-width: 520px">
      <q-card-section class="text-h6">{{ payable ? 'Modifier la dette' : 'Nouvelle dette' }}</q-card-section>
      <q-card-section class="q-gutter-md">
        <q-input v-model="f.label" outlined dense label="Libellé" :placeholder="`ex. Déneigement ${s.year}-${s.year + 1}`" autofocus />
        <q-select v-model="f.category" :options="categories" emit-value map-options outlined dense label="Poste" />
        <q-input v-model="f.amount" outlined dense label="Montant" placeholder="0,00" input-class="num" suffix="€" style="max-width: 12rem" />
        <q-banner v-if="error" class="bg-red-1 text-negative" rounded>{{ error }}</q-banner>
      </q-card-section>
      <q-card-actions align="right">
        <q-btn flat no-caps label="Annuler" @click="onDialogCancel" />
        <q-btn unelevated no-caps color="primary" :label="payable ? 'Enregistrer' : 'Ajouter'" :loading="busy" @click="save" />
      </q-card-actions>
    </q-card>
  </q-dialog>
</template>

<script setup lang="ts">
import { reactive, ref } from 'vue';
import { useDialogPluginComponent } from 'quasar';
import { useAccounts } from 'src/stores/accounts';
import { fixed, frAmount, message, num } from 'src/format';
import type { Payable } from 'src/types';
import { run } from 'src/write';

const props = defineProps<{ payable?: Payable }>();
defineEmits([...useDialogPluginComponent.emits]);
const { dialogRef, onDialogHide, onDialogOK, onDialogCancel } = useDialogPluginComponent();
const s = useAccounts().summary!;
const categories = s.options.categories.map((c) => ({ value: c.id, label: c.label }));
const p = props.payable;
const f = reactive({ label: p?.label ?? '', category: p?.category ?? categories[0]?.value ?? '', amount: p ? frAmount(p.amount) : '' });
const error = ref(''), busy = ref(false);

async function save() {
  try {
    if (!f.label.trim()) throw new Error('Libellé à indiquer.');
    if (!(num(f.amount) > 0)) throw new Error('Montant à indiquer.');
    const payable = { id: '', label: f.label.trim(), category: f.category, exercice: s.year, amount: fixed(num(f.amount)) };
    busy.value = true;
    if (await run('put_payable', { id: p?.id ?? null, payable }, p ? 'Dette enregistrée.' : 'Dette ajoutée.')) onDialogOK();
  } catch (e) {
    error.value = message(e);
  } finally {
    busy.value = false;
  }
}
</script>
