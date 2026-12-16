<!-- A date typed as dd/mm/yyyy (or picked in a calendar). The value stays the text typed:
     isoDate() checks it when the form is saved. -->
<template>
  <q-input v-model="model" :label="label" outlined dense mask="##/##/####" placeholder="jj/mm/aaaa" style="max-width: 11rem">
    <template #append>
      <q-icon name="event" class="cursor-pointer">
        <q-popup-proxy cover transition-show="scale" transition-hide="scale">
          <q-date v-model="model" mask="DD/MM/YYYY" first-day-of-week="1">
            <div class="row justify-end"><q-btn v-close-popup label="Fermer" flat /></div>
          </q-date>
        </q-popup-proxy>
      </q-icon>
    </template>
  </q-input>
</template>

<script setup lang="ts">
defineProps<{ label?: string }>();
const model = defineModel<string>({ required: true });
</script>
