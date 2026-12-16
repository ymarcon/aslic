<template>
  <q-page class="flex flex-center column q-gutter-md text-grey-8">
    <q-banner v-if="a.error" class="bg-red-1 text-negative" rounded>{{ a.error }}</q-banner>
    <div>Ouvrez le dossier de l'association : celui qui contient un dossier par exercice (<code>2025</code>, <code>2026</code>…).</div>
    <div class="text-caption">Bouton « Ouvrir… » en haut à droite.</div>
  </q-page>
</template>

<script setup lang="ts">
import { useAccounts } from 'src/stores/accounts';
const a = useAccounts();
</script>
