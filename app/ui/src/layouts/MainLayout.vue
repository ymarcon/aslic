<!-- Window frame: toolbar (folder, undo, documents, help) and the drawer (year and its pages). -->
<template>
  <q-layout view="hHh Lpr lff">
    <q-header bordered class="bg-white text-dark">
      <q-toolbar>
        <q-btn v-if="a.opened" flat round dense icon="menu" aria-label="Menu" @click="drawer = !drawer" />
        <q-toolbar-title class="text-weight-medium">{{ a.name || 'Compta ASL' }}</q-toolbar-title>
        <q-btn v-if="a.opened" flat no-caps icon="undo" label="Annuler" :disable="!a.undoWhat" @click="undo()">
          <q-tooltip>{{ a.undoWhat ? `Annuler la dernière action : ${a.undoWhat} (Ctrl+Z)` : 'Aucune action à annuler' }}</q-tooltip>
        </q-btn>
        <q-btn-dropdown v-if="a.opened && a.year" flat no-caps icon="description" label="Documents">
          <q-list>
            <q-item v-for="d in DOCS" :key="d.label" v-close-popup clickable @click="doc(d)">
              <q-item-section>
                <q-item-label>{{ d.label }}</q-item-label>
                <q-item-label caption>{{ d.caption }}</q-item-label>
              </q-item-section>
            </q-item>
          </q-list>
        </q-btn-dropdown>
        <q-btn flat no-caps icon="help_outline" label="Aide" to="/aide" />
        <q-btn flat no-caps icon="folder_open" label="Ouvrir…" @click="choose">
          <q-tooltip>Ouvrir le dossier d'une association</q-tooltip>
        </q-btn>
      </q-toolbar>
    </q-header>

    <q-drawer v-if="a.opened" v-model="drawer" show-if-above bordered :width="270" class="bg-grey-1">
      <div class="q-pa-md">
        <q-select :model-value="a.year" :options="a.years" outlined dense label="Exercice" @update:model-value="pickYear" />
        <div v-if="s" class="text-caption q-mt-sm">
          <q-icon :name="s.closed ? 'lock' : 'edit_calendar'" :color="s.closed ? 'grey-7' : 'primary'" />
          {{ s.closed ? (s.provisional ? 'Clôturé, pas encore approuvé en AG' : 'Clôturé, approuvé en AG') : 'En cours' }}
        </div>
      </div>
      <q-list>
        <q-item-label header>Exercice {{ a.year }}</q-item-label>
        <q-item v-for="p in yearPages" :key="p.to" clickable :to="`/${a.year}/${p.to}`">
          <q-item-section avatar><q-icon :name="p.icon" /></q-item-section>
          <q-item-section>{{ p.label }}</q-item-section>
          <q-item-section v-if="p.count !== undefined" side>
            <div class="row q-gutter-xs no-wrap">
              <q-badge color="grey-4" text-color="dark" :label="p.count" />
              <q-badge v-if="p.warn" color="orange-8" :label="`${p.warn} à affecter`" />
            </div>
          </q-item-section>
        </q-item>
        <q-item-label header>Association {{ a.year }}</q-item-label>
        <q-item v-for="p in ASSOC_PAGES" :key="p.to" clickable :to="`/${a.year}/association/${p.to}`">
          <q-item-section avatar><q-icon :name="p.icon" /></q-item-section>
          <q-item-section>{{ p.label }}</q-item-section>
        </q-item>
        <q-item-label header>Tous les exercices</q-item-label>
        <q-item clickable :to="`/${a.year}/evolution`">
          <q-item-section avatar><q-icon name="show_chart" /></q-item-section>
          <q-item-section>Évolution</q-item-section>
        </q-item>
      </q-list>
    </q-drawer>

    <q-page-container>
      <router-view />
    </q-page-container>
  </q-layout>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { useQuasar } from 'quasar';
import { open } from '@tauri-apps/plugin-dialog';
import { useAccounts } from 'src/stores/accounts';
import { read } from 'src/api';
import { message } from 'src/format';
import { confirm } from 'src/write';

const a = useAccounts();
const $q = useQuasar();
const route = useRoute();
const router = useRouter();
const drawer = ref(true);
const s = computed(() => a.summary);

const yearPages = computed(() => [
  { to: 'synthese', label: 'Synthèse', icon: 'dashboard' },
  { to: 'proprietaires', label: 'Propriétaires', icon: 'people', count: s.value?.members?.length },
  { to: 'depenses', label: 'Budget', icon: 'receipt_long' },
  { to: 'dettes', label: 'Dettes', icon: 'pending_actions', count: s.value?.payables?.length },
  { to: 'operations', label: 'Opérations bancaires', icon: 'account_balance', count: s.value?.entries?.length, warn: s.value?.todo },
  { to: 'releves', label: 'Relevés bancaires', icon: 'description', count: s.value?.statements?.length },
  { to: 'justificatifs', label: 'Justificatifs', icon: 'attach_file', count: s.value?.documents?.length },
]);
const ASSOC_PAGES = [
  { to: 'proprietaires', label: 'Propriétaires et adresses', icon: 'contacts' },
  { to: 'repartition', label: 'Répartition', icon: 'pie_chart' },
  { to: 'courriers', label: 'Courriers', icon: 'mail' },
];

interface Doc { label: string; caption: string; run: () => Promise<string> }
const call = <T>(cmd: string, args: Record<string, unknown> = {}) => read<T>(cmd, { dir: a.dir, year: a.year, ...args });
const DOCS: Doc[] = [
  { label: 'Appels de charges (PDF)', caption: 'Un PDF par propriétaire',
    run: async () => { const r = await call<{ count: number; folder: string }>('letters', { kind: 'call' }); return `${r.count} appel(s) de charges enregistré(s) dans ${r.folder}`; } },
  { label: 'Arrêtés des comptes (PDF)', caption: 'Un PDF par propriétaire',
    run: async () => { const r = await call<{ count: number; folder: string }>('letters', { kind: 'statement' }); return `${r.count} arrêté(s) des comptes enregistré(s) dans ${r.folder}`; } },
  { label: 'Situation des propriétaires (PDF)', caption: "Au 31/12, un seul PDF pour tous, à envoyer avant l'AG",
    run: async () => `Situation des propriétaires enregistrée : ${(await call<{ file: string }>('situation')).file}` },
  { label: "Exporter l'exercice (XLSX)", caption: 'Un classeur pour le tableur',
    run: async () => `Classeur enregistré : ${(await call<{ file: string }>('export_xlsx')).file}` },
];
async function doc(d: Doc) {
  const wait = $q.notify({ type: 'ongoing', message: `${d.label}…` });
  try {
    $q.notify({ type: 'positive', message: await d.run() });
  } catch (e) {
    $q.notify({ type: 'negative', message: message(e), timeout: 0, closeBtn: 'Fermer' });
  } finally {
    wait();
  }
}

function pickYear(y: number) {
  void router.push(route.path.replace(/^\/\d+/, `/${y}`));
}

async function choose() {
  const d = await open({ directory: true, title: "Dossier de l'association" });
  if (!d) return;
  try {
    await a.open(d);
    await router.push(`/${a.defaultYear()}/synthese`);
  } catch (e) {
    $q.notify({ type: 'negative', message: message(e), timeout: 0, closeBtn: 'Fermer' });
  }
}

async function undo() {
  const what = a.undoWhat;
  if (!what || !(await confirm('Annuler la dernière action', `Annuler : ${what} ?`, "Annuler l'action"))) return;
  try {
    $q.notify({ type: 'positive', message: `Action annulée : ${await a.undo()}.` });
    if (a.year && !a.years.includes(a.year)) await router.push(`/${a.defaultYear()}/synthese`);
  } catch (e) {
    $q.notify({ type: 'negative', message: message(e) });
  }
}

// Ctrl+Z (⌘Z): undo the last action, except while typing (the field undoes its own text)
function onKey(ev: KeyboardEvent) {
  const typing = (ev.target as HTMLElement).closest?.('input, textarea, select');
  if ((ev.ctrlKey || ev.metaKey) && !ev.shiftKey && ev.key.toLowerCase() === 'z' && !typing && a.undoWhat) {
    ev.preventDefault();
    void undo();
  }
}
onMounted(() => document.addEventListener('keydown', onKey));
onUnmounted(() => document.removeEventListener('keydown', onKey));
</script>
