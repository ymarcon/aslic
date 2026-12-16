<!-- Opérations bancaires: the year's bank lines, filters, totals of what is shown, assignment
     suggestions, CSV import, supporting documents. Lines are added and changed in EntryDialog. -->
<template>
  <div v-if="s">
    <q-card v-if="edit" flat bordered class="q-mb-md"><q-card-section class="row items-center q-gutter-sm">
      <span v-if="s.todo" class="col text-orange-10 text-weight-medium">{{ s.todo }} opération(s) à affecter : à régler avant la clôture.</span>
      <span v-else class="col hint">Opérations importées ou saisies à la main.</span>
      <q-btn v-if="suggested.length > 1" outline no-caps color="primary" icon="done_all" :label="`Accepter les ${suggested.length} suggestions`" @click="acceptAll" />
      <q-btn outline no-caps color="primary" icon="upload_file" label="Importer (CSV)…" @click="importCsv">
        <q-tooltip>Importer des opérations bancaires au format Compta (CSV)</q-tooltip>
      </q-btn>
      <q-btn unelevated no-caps color="primary" icon="add" label="Ajouter une opération" @click="open()" />
    </q-card-section></q-card>

    <div class="row q-gutter-sm items-center q-mb-md">
      <q-input v-model="filterText" outlined dense clearable placeholder="Rechercher (libellé, date, montant…)" class="col" style="max-width: 420px">
        <template #prepend><q-icon name="search" /></template>
      </q-input>
      <q-select :model-value="filterWhat" :options="whatOptions" multiple emit-value map-options outlined dense options-dense
        :display-value="whatLabel" style="min-width: 260px" @update:model-value="pickWhat">
        <template #option="o">
          <q-item v-bind="o.itemProps" :class="{ 'text-weight-medium': o.opt.group }" :style="o.opt.parent ? 'padding-left: 3.5rem' : ''">
            <q-item-section v-if="o.opt.group" side style="padding-right: 0">
              <q-btn flat round dense size="sm" :icon="openGroups.includes(o.opt.label) ? 'expand_more' : 'chevron_right'"
                :aria-label="openGroups.includes(o.opt.label) ? 'Replier' : 'Déplier'" @click.stop.prevent="fold(o.opt.label)" />
            </q-item-section>
            <q-item-section side><q-icon :name="o.opt.checked ? 'check_box' : o.opt.checked === null ? 'indeterminate_check_box' : 'check_box_outline_blank'" :color="o.opt.checked === false ? 'grey-6' : 'primary'" /></q-item-section>
            <q-item-section>{{ o.opt.label }}</q-item-section>
            <q-item-section side><q-badge color="grey-4" text-color="dark" :label="o.opt.count" /></q-item-section>
          </q-item>
        </template>
      </q-select>
      <q-btn v-if="filterText || filterWhat.length" flat no-caps label="Effacer les filtres" @click="filterText = ''; filterWhat = []" />
    </div>

    <div class="cards q-mb-md">
      <q-card v-for="c in totals" :key="c.k" flat bordered><q-card-section>
        <div class="k">{{ c.k }}</div><div class="v"><Bal v-if="c.amount" :v="c.v" /><template v-else>{{ c.v }}</template></div>
      </q-card-section></q-card>
    </div>

    <q-table :rows="rows" :columns="columns" row-key="idx" flat bordered dense :pagination="{ rowsPerPage: 0 }" hide-bottom
      :table-row-class-fn="(e) => (e.todo ? 'todo' : '')" no-data-label="Aucune opération.">
      <template #body-cell-what="p">
        <q-td :props="p" style="white-space: normal">
          <template v-if="p.row.todo">
            <strong>À affecter</strong><small v-if="p.row.note" class="hint"> ({{ p.row.note }})</small>
            <div v-if="p.row.suggest && edit" class="row items-center q-gutter-sm">
              <span>Suggestion : <b>{{ p.row.suggest.label }}</b> <small class="hint">{{ p.row.suggest.why }}</small></span>
              <q-btn dense outline no-caps size="sm" color="primary" label="Accepter" @click="accept(p.row)" />
            </div>
          </template>
          <template v-else>{{ p.row.what }}</template>
        </q-td>
      </template>
      <template #body-cell-label="p">
        <q-td :props="p" style="white-space: normal">
          {{ p.row.label }}
          <q-btn v-if="p.row.raw.documents?.length" flat dense size="sm" icon="attach_file" color="primary" :label="String(p.row.raw.documents.length)">
            <q-tooltip>Justificatifs</q-tooltip>
            <q-menu><q-list dense>
              <q-item v-for="d in p.row.raw.documents" :key="d" v-close-popup clickable @click="openDocument(d)">
                <q-item-section>{{ d }}</q-item-section>
              </q-item>
            </q-list></q-menu>
          </q-btn>
        </q-td>
      </template>
      <template #body-cell-amount="p"><q-td :props="p"><Bal :v="p.row.amount" /></q-td></template>
      <template #body-cell-actions="p">
        <q-td :props="p">
          <template v-if="edit">
            <q-btn flat dense no-caps size="sm" :icon="p.row.todo ? 'assignment_ind' : 'edit'" :label="p.row.todo ? 'Affecter' : ''" @click="open(p.row)">
              <q-tooltip v-if="!p.row.todo">Modifier</q-tooltip>
            </q-btn>
            <q-btn flat round dense size="sm" icon="delete" @click="del(p.row)"><q-tooltip>Supprimer</q-tooltip></q-btn>
          </template>
        </q-td>
      </template>
    </q-table>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { Notify, useQuasar } from 'quasar';
import { open as openFile } from '@tauri-apps/plugin-dialog';
import Bal from 'components/Bal.vue';
import EntryDialog from 'components/EntryDialog.vue';
import { useAccounts } from 'src/stores/accounts';
import { read } from 'src/api';
import { fixed, message, money } from 'src/format';
import { filterText, filterWhat, openGroups } from 'src/filters';
import { amount, date, text } from 'src/table';
import type { Entry } from 'src/types';
import { confirm, run } from 'src/write';
import { openDocument } from 'src/documents';

const a = useAccounts();
const $q = useQuasar();
const s = computed(() => a.summary!);
const edit = computed(() => !s.value.closed);
const suggested = computed(() => s.value.entries.filter((e) => e.todo && e.suggest));

// --- filters
const TODO = 'À affecter';
const GROUPS = [['m', 'Propriétaires'], ['c', 'Dépenses'], ['p', 'Règlements de dettes']] as const;
const whatOf = (e: Entry) => (e.todo ? TODO : e.what);
const kindOf = (e: Entry) => (e.todo ? 'todo' : e.raw.member ? 'm' : e.raw.category ? 'c' : 'p');
const plain = (t: string) => t.normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase();
function shown(e: Entry) {
  if (filterWhat.value.length && !filterWhat.value.includes(whatOf(e))) return false;
  // every word typed must appear somewhere: date, description, assignment, note, amount (1489,40 or 1 489,40)
  const hay = plain([e.date, e.label, whatOf(e), e.note ?? '', ...(e.raw.documents ?? []), e.amount, money(e.amount), money(e.amount).replace(/\s/g, '')].join(' '));
  return plain(filterText.value ?? '').split(/\s+/).filter(Boolean).every((w) => hay.includes(w));
}
const rows = computed(() => s.value.entries.filter(shown));

// the assignment list: « À affecter », then one group per kind (ticking a group ticks all its lines)
const groupItems = computed(() => {
  const count = new Map<string, number>(), kind = new Map<string, string>();
  for (const e of s.value.entries) {
    count.set(whatOf(e), (count.get(whatOf(e)) ?? 0) + 1);
    kind.set(whatOf(e), kindOf(e));
  }
  for (const w of filterWhat.value) if (!count.has(w)) count.set(w, 0); // chosen in another year: can still be unticked
  const names = [...count.keys()].sort((x, y) => x.localeCompare(y, 'fr'));
  const groups = GROUPS.map(([k, title]) => ({ title, names: names.filter((w) => kind.get(w) === k) })).filter((g) => g.names.length);
  const other = names.filter((w) => w !== TODO && !GROUPS.some(([k]) => kind.get(w) === k)); // chosen elsewhere, absent here
  return { count, groups, other };
});
const whatOptions = computed(() => {
  const { count, groups, other } = groupItems.value;
  const sel = new Set(filterWhat.value);
  const item = (w: string) => ({ value: w, label: w, count: count.get(w), checked: sel.has(w) });
  return [
    ...(count.has(TODO) ? [item(TODO)] : []),
    ...groups.flatMap((g) => {
      const on = g.names.filter((w) => sel.has(w)).length;
      const checked = on === g.names.length ? true : on ? null : false; // null: half-ticked
      const head = { value: `group:${g.title}`, label: g.title, group: true, checked, count: g.names.reduce((t, w) => t + count.get(w)!, 0) };
      return [head, ...(openGroups.value.includes(g.title) ? g.names.map((w) => ({ ...item(w), parent: g.title })) : [])];
    }),
    ...other.map(item),
  ];
});
const fold = (title: string) =>
  (openGroups.value = openGroups.value.includes(title) ? openGroups.value.filter((g) => g !== title) : [...openGroups.value, title]);
function pickWhat(v: string[]) {
  const g = v.find((x) => x.startsWith('group:')) ;
  if (!g) return (filterWhat.value = v);
  const names = groupItems.value.groups.find((x) => `group:${x.title}` === g)!.names;
  const all = names.every((w) => filterWhat.value.includes(w));
  const rest = v.filter((x) => !x.startsWith('group:') && !names.includes(x));
  filterWhat.value = all ? rest : [...rest, ...names];
}
const whatLabel = computed(() => {
  const sel = filterWhat.value;
  if (!sel.length) return 'Affectation : toutes';
  const full = groupItems.value.groups.filter((g) => g.names.every((w) => sel.includes(w)));
  const parts = [...full.map((g) => g.title), ...sel.filter((w) => !full.some((g) => g.names.includes(w)))];
  return `Affectation : ${parts.length <= 2 ? parts.join(' + ') : `${sel.length} choisies`}`;
});

const totals = computed(() => {
  const r = rows.value;
  const credit = r.reduce((t, e) => t + Math.max(Number(e.amount), 0), 0);
  const debit = r.reduce((t, e) => t + Math.min(Number(e.amount), 0), 0);
  return [
    { k: r.length === s.value.entries.length ? 'Opérations' : `Opérations affichées (sur ${s.value.entries.length})`, v: r.length },
    { k: 'Crédits', v: fixed(credit), amount: true }, { k: 'Débits', v: fixed(debit), amount: true },
    { k: 'Solde', v: fixed(credit + debit), amount: true },
  ];
});

const columns = [
  date<Entry>('date', 'Date', 'date'), text<Entry>('label', 'Libellé', 'label', { style: 'white-space: normal' }),
  text<Entry>('what', 'Affectation', whatOf), amount<Entry>('amount', 'Montant'), text('actions', '', () => '', { sortable: false }),
];

// --- actions
const open = (line?: Entry) => $q.dialog({ component: EntryDialog, componentProps: { line } });
const accept = (l: Entry) =>
  run('put_entry', { index: l.idx, original: l.raw, entry: l.suggest!.entry }, `« ${l.label} » affectée : ${l.suggest!.label}.`);
async function acceptAll() {
  const todo = suggested.value;
  if (!(await confirm(`Accepter ${todo.length} suggestions ?`, todo.map((l) => `${l.date}  ${l.label}  →  ${l.suggest!.label}`).join('\n'), 'Accepter'))) return;
  let done = 0, error = '';
  for (const l of todo) {
    try {
      await read('put_entry', { dir: a.dir, year: s.value.year, index: l.idx, original: l.raw, entry: l.suggest!.entry });
      done++;
    } catch (e) {
      error = ` « ${l.label} » : ${message(e)}`;
      break;
    }
  }
  await a.reload();
  Notify.create({ type: error ? 'warning' : 'positive', message: `${done} opération(s) affectée(s) sur ${todo.length}.${error}`, multiLine: !!error });
}
async function del(l: Entry) {
  if (await confirm('Suppression', `Supprimer l'opération « ${l.label} » (${l.date}) ?`, 'Supprimer'))
    await run('put_entry', { index: l.idx, original: l.raw, entry: null }, 'Opération supprimée.');
}
async function importCsv() {
  const file = await openFile({ title: 'Opérations au format Compta (CSV)', filters: [{ name: 'CSV', extensions: ['csv'] }] });
  if (!file) return;
  try {
    const r = (await a.write('import_csv', { file })) as { added: number; payables: number; errors: string[] };
    const msg = `${r.added} opération(s) et ${r.payables} dette(s) ajoutée(s).`;
    if (!r.errors.length) Notify.create({ type: 'positive', message: msg });
    else $q.dialog({ title: 'Import', class: 'pre-line', message: `${msg}\n\n${r.errors.length} ligne(s) ignorée(s), à corriger puis réimporter :\n${r.errors.join('\n')}` });
  } catch (e) {
    Notify.create({ type: 'negative', message: message(e), timeout: 0, closeBtn: 'Fermer' });
  }
}
</script>
