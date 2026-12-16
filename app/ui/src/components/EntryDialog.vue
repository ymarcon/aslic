<!-- Add or change a bank line: date, description, assignment (owner payment, expense, settlement
     of one or several carried debts, or still to assign), direction, amount and supporting documents. -->
<template>
  <q-dialog ref="dialogRef" persistent @hide="onDialogHide">
    <q-card style="min-width: 640px">
      <q-card-section class="text-h6">{{ line ? (line.todo ? 'Affecter l\'opération' : 'Modifier l\'opération') : 'Nouvelle opération' }}</q-card-section>
      <q-card-section class="q-gutter-md">
        <div class="row no-wrap items-start" style="gap: 16px">
          <DateInput v-model="f.date" label="Date" />
          <q-btn-toggle v-model="f.sign" no-caps unelevated toggle-color="primary" :options="[{ label: 'Sortie', value: -1 }, { label: 'Entrée', value: 1 }]" />
          <q-input v-model="f.amount" outlined dense label="Montant" placeholder="0,00" input-class="num" suffix="€" class="col" />
        </div>
        <q-input v-model="f.label" outlined dense label="Libellé" />
        <q-select v-model="f.assign" :options="shown" emit-value map-options outlined dense label="Affectation"
          use-input input-debounce="0" options-dense @filter="filter" autofocus>
          <template #option="o">
            <q-item-label v-if="o.opt.header" header class="q-py-sm">{{ o.opt.header }}</q-item-label>
            <q-item v-else v-bind="o.itemProps"><q-item-section>{{ o.opt.label }}</q-item-section></q-item>
          </template>
        </q-select>
        <div v-if="f.assign === 'p*'" class="column">
          <q-checkbox v-for="d in s.options.debts" :key="d.id" v-model="f.debts" :val="d.id" :label="`${d.label} (${d.exercice}, ${money(d.amount)})`" dense class="q-my-xs" />
        </div>
        <div class="row no-wrap items-start" style="gap: 8px">
          <q-select v-model="f.documents" :options="docOptions" multiple outlined dense options-dense label="Justificatifs"
            class="col" hint="Un justificatif ne se rattache qu'à une seule opération.">
            <template #selected-item="c">
              <q-chip dense removable clickable icon="attach_file" :label="c.opt" @remove="c.removeAtIndex(c.index)" @click.stop="openDocument(c.opt)">
                <q-tooltip>Ouvrir</q-tooltip>
              </q-chip>
            </template>
          </q-select>
          <q-btn outline no-caps color="primary" icon="upload_file" label="Ajouter…" style="height: 40px" @click="upload">
            <q-tooltip>Ajouter des justificatifs (PDF ou images) et les rattacher à cette opération</q-tooltip>
          </q-btn>
        </div>
        <q-banner v-if="error" class="bg-red-1 text-negative" rounded>{{ error }}</q-banner>
      </q-card-section>
      <q-card-actions align="right">
        <q-btn flat no-caps label="Annuler" @click="onDialogCancel" />
        <q-btn unelevated no-caps color="primary" label="Enregistrer" :loading="busy" @click="save" />
      </q-card-actions>
    </q-card>
  </q-dialog>
</template>

<script setup lang="ts">
import { computed, reactive, ref } from 'vue';
import { useDialogPluginComponent } from 'quasar';
import DateInput from 'components/DateInput.vue';
import { useAccounts } from 'src/stores/accounts';
import { fixed, frAmount, frDate, isoDate, message, money, num, today } from 'src/format';
import type { Entry, RawEntry } from 'src/types';
import { run } from 'src/write';
import { addDocuments, openDocument } from 'src/documents';

const props = defineProps<{ line?: Entry }>();
defineEmits([...useDialogPluginComponent.emits]);
const { dialogRef, onDialogHide, onDialogOK, onDialogCancel } = useDialogPluginComponent();
const a = useAccounts();
const s = a.summary!;
const line = props.line;

// --- assignment choices, by kind
interface Opt { value?: string; label?: string; header?: string; disable?: boolean }
const o = s.options;
const options: Opt[] = [
  { value: '', label: '— à affecter —' },
  { header: "Versement d'un propriétaire", disable: true }, ...o.members.map((m) => ({ value: `m:${m.id}`, label: m.name })),
  { header: "Dépense de l'exercice", disable: true }, ...o.categories.map((c) => ({ value: `c:${c.id}`, label: c.label })),
  ...(o.debts.length ? [{ header: "Règlement d'une dette reportée", disable: true },
    ...o.debts.map((p) => ({ value: `p:${p.id}`, label: `${p.label} (${p.exercice}, ${money(p.amount)})` })),
    ...(o.debts.length > 1 ? [{ value: 'p*', label: 'Plusieurs dettes…' }] : [])] : []),
];
const shown = ref(options);
// typing filters the choices (titles only kept without text)
function filter(t: string, update: (fn: () => void) => void) {
  update(() => {
    const w = t.trim().toLowerCase();
    shown.value = w ? options.filter((x) => !x.header && x.label!.toLowerCase().includes(w)) : options;
  });
}

// --- the form; an unassigned line starts on its suggestion
const e: RawEntry = line?.raw ?? { date: today(), label: '', amount: '-0' };
const pick = line?.todo && line.suggest ? line.suggest.entry : e;
const settles = [pick.settles ?? []].flat();
const f = reactive({
  date: frDate(e.date), label: e.label, sign: Number(e.amount) > 0 ? 1 : -1, amount: frAmount(Math.abs(Number(e.amount))),
  assign: pick.member ? `m:${pick.member}` : pick.category ? `c:${pick.category}` : settles.length > 1 ? 'p*' : settles.length ? `p:${settles[0]}` : '',
  debts: settles.length > 1 ? settles : ([] as string[]),
  documents: [...(e.documents ?? [])],
});
// documents free, or already on this line (the summary is reloaded after an upload)
const docOptions = computed(() => (a.summary?.documents ?? []).filter((d) => d.entry === null || d.entry === line?.idx).map((d) => d.name));
async function upload() {
  for (const n of await addDocuments()) if (!f.documents.includes(n)) f.documents.push(n);
}
const error = ref(''), busy = ref(false);

function entry(): RawEntry {
  const date = isoDate(f.date);
  if (!date) throw new Error('Date à indiquer.');
  const amount = num(f.amount);
  if (!amount) throw new Error('Montant à indiquer.');
  const out: RawEntry = { date, label: f.label.trim(), amount: fixed(f.sign * Math.abs(amount)) };
  if (f.documents.length) out.documents = f.documents;
  const [k, id] = f.assign.split(/:(.*)/);
  if (k === 'm') out.member = id!;
  else if (k === 'c') out.category = id!;
  else if (k === 'p') out.settles = id!;
  else if (k === 'p*') {
    if (f.debts.length < 2) throw new Error('Cocher au moins deux dettes (ou choisir la dette dans la liste).');
    out.settles = f.debts;
  } else if (line?.raw.note) out.note = line.raw.note; // still unassigned: keep the import note
  return out;
}

async function save() {
  try {
    const args = { index: line?.idx ?? null, original: line?.raw ?? null, entry: entry() };
    busy.value = true;
    if (await run('put_entry', args, 'Opération enregistrée.')) onDialogOK();
  } catch (err) {
    error.value = message(err);
  } finally {
    busy.value = false;
  }
}
</script>
