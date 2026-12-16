<!-- Pages of one year: loads its summary when the year in the address changes. The accounts pages
     show the control figure above them; the association pages and the charts do without the summary
     (they stay reachable when the accounts have errors, to fix the rules). -->
<template>
  <q-page padding class="page">
    <template v-if="accounts">
      <q-banner v-if="a.error" class="bg-red-1 text-negative q-mb-md" rounded>{{ a.error }}</q-banner>
      <q-banner v-else-if="s?.errors.length" class="bg-red-1 text-negative q-mb-md" rounded>
        Les comptes {{ s.year }} contiennent des erreurs :
        <ul class="q-my-xs"><li v-for="e in s.errors" :key="e">{{ e }}</li></ul>
      </q-banner>
      <template v-else-if="s && s.year === a.year">
        <q-banner dense rounded :class="['q-mb-md', gapMoved ? 'bg-red-1 text-negative' : 'bg-green-1 text-positive']">
          <template #avatar><q-icon :name="gapMoved ? 'error_outline' : 'check_circle'" /></template>
          Contrôle : banque − soldes des propriétaires − dettes = {{ money(s.gap) }}
          <template v-if="gapMoved"> au lieu de {{ money(s.gap_opening) }} au 1er janvier : une opération manque ou est mal saisie.</template>
          <template v-else> (inchangé depuis le 1er janvier).</template>
        </q-banner>
        <router-view />
      </template>
    </template>
    <router-view v-else />
  </q-page>
</template>

<script setup lang="ts">
import { computed, watch } from 'vue';
import { useRoute } from 'vue-router';
import { useAccounts } from 'src/stores/accounts';
import { money } from 'src/format';

const a = useAccounts();
const route = useRoute();
const s = computed(() => a.summary);
const accounts = computed(() => !/\/(association|evolution)/.test(route.path));
const gapMoved = computed(() => !!s.value && Math.abs(Number(s.value.gap) - Number(s.value.gap_opening)) >= 0.005);

watch(() => Number(route.params.year), (y) => y && y !== a.year ? a.load(y) : undefined, { immediate: true });
</script>
