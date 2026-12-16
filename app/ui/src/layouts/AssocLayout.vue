<!-- Association pages of a year: owners, share table, letters. They edit one copy of the year's
     rules, saved by « Enregistrer »; leaving with unsaved changes asks first. -->
<template>
  <div>
    <q-card flat bordered class="q-mb-md"><q-card-section class="row items-center q-gutter-md">
      <span class="col hint">{{ r.closed ? `Règles de l'exercice clôturé ${a.year} : lecture seule.` : `Règles propres à l'exercice ${a.year}.` }}</span>
      <q-chip v-if="r.dirty" color="orange-2" text-color="orange-10" icon="edit">Modifications non enregistrées</q-chip>
      <q-btn v-if="!r.closed" unelevated no-caps color="primary" icon="save" label="Enregistrer" :disable="!r.dirty" :loading="busy" @click="save" />
    </q-card-section></q-card>
    <q-banner v-if="error" class="bg-red-1 text-negative q-mb-md" rounded>
      <ul class="q-my-none"><li v-for="l in error.split('\n')" :key="l">{{ l }}</li></ul>
    </q-banner>
    <router-view v-if="r.A && r.info?.year === Number(route.params.year)" />
  </div>
</template>

<script setup lang="ts">
import { ref, watch } from 'vue';
import { onBeforeRouteLeave, onBeforeRouteUpdate, useRoute } from 'vue-router';
import { Notify } from 'quasar';
import { useAccounts } from 'src/stores/accounts';
import { useRules } from 'src/stores/rules';
import { message } from 'src/format';
import { confirm } from 'src/write';

const a = useAccounts();
const r = useRules();
const route = useRoute();
const error = ref(''), busy = ref(false);

watch(() => Number(route.params.year), async (y) => {
  error.value = '';
  try {
    await r.load(y);
  } catch (e) {
    error.value = message(e);
  }
}, { immediate: true });

const leave = async () => !r.dirty || (await confirm('Association', 'Abandonner les modifications non enregistrées ?', 'Abandonner'));
onBeforeRouteLeave(leave);
onBeforeRouteUpdate((to, from) => (to.params.year !== from.params.year ? leave() : true));

async function save() {
  busy.value = true;
  try {
    await r.save();
    error.value = '';
    Notify.create({ type: 'positive', message: `Règles ${a.year} enregistrées. Les exercices suivants sont recalculés.` });
  } catch (e) {
    error.value = `Non enregistré :\n${message(e)}`;
  } finally {
    busy.value = false;
  }
}
</script>
