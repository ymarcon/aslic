<!-- New transfer between two owners (no bank line: one owner's balance goes to another). -->
<template>
  <q-dialog ref="dialogRef" persistent @hide="onDialogHide">
    <q-card style="min-width: 520px">
      <q-card-section class="text-h6">Nouveau transfert</q-card-section>
      <q-card-section class="q-gutter-md">
        <DateInput v-model="f.date" label="Date" />
        <q-input v-model="f.label" outlined dense label="Libellé" placeholder="Transfert" />
        <q-select v-model="f.from" :options="members" emit-value map-options outlined dense label="Du compte de" />
        <q-select v-model="f.to" :options="members" emit-value map-options outlined dense label="Au compte de" />
        <q-input v-model="f.amount" outlined dense label="Montant" placeholder="0,00" input-class="num" suffix="€" style="max-width: 12rem" />
        <q-banner v-if="error" class="bg-red-1 text-negative" rounded>{{ error }}</q-banner>
      </q-card-section>
      <q-card-actions align="right">
        <q-btn flat no-caps label="Annuler" @click="onDialogCancel" />
        <q-btn unelevated no-caps color="primary" label="Ajouter" :loading="busy" @click="save" />
      </q-card-actions>
    </q-card>
  </q-dialog>
</template>

<script setup lang="ts">
import { computed, reactive, ref } from 'vue';
import { useDialogPluginComponent } from 'quasar';
import DateInput from 'components/DateInput.vue';
import { useAccounts } from 'src/stores/accounts';
import { fixed, frDate, isoDate, message, num, today } from 'src/format';
import { run } from 'src/write';

defineEmits([...useDialogPluginComponent.emits]);
const { dialogRef, onDialogHide, onDialogOK, onDialogCancel } = useDialogPluginComponent();
const s = useAccounts().summary!;
const members = computed(() => s.options.members.map((m) => ({ value: m.id, label: m.name })));
const f = reactive({
  date: frDate(today().startsWith(String(s.year)) ? today() : `${s.year}-12-31`),
  label: '', from: s.options.members[0]?.id ?? '', to: s.options.members[1]?.id ?? '', amount: '',
});
const error = ref(''), busy = ref(false);

async function save() {
  try {
    if (!(num(f.amount) > 0)) throw new Error('Montant à indiquer.');
    const date = isoDate(f.date);
    if (!date) throw new Error('Date à indiquer.');
    const transfer = { date, label: f.label.trim() || 'Transfert', from: f.from, to: f.to, amount: fixed(num(f.amount)) };
    busy.value = true;
    if (await run('put_transfer', { index: null, original: null, transfer }, 'Transfert ajouté.')) onDialogOK();
  } catch (e) {
    error.value = message(e);
  } finally {
    busy.value = false;
  }
}
</script>
