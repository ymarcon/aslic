<!-- Owners of the year: identifier, name, address, letter model. -->
<template>
  <div v-if="A">
    <q-markup-table flat bordered dense>
      <thead><tr><th class="text-left">Identifiant</th><th class="text-left">Nom</th><th class="text-left">Adresse</th><th class="text-left">Courrier</th><th /></tr></thead>
      <tbody>
        <tr v-for="(m, i) in A.members" :key="i" style="vertical-align: top">
          <td style="width: 10rem">
            <q-input v-model="m.id" dense outlined :readonly="r.used.has(m.id)" :disable="r.closed">
              <q-tooltip v-if="r.used.has(m.id)">Utilisé dans les comptes : non modifiable</q-tooltip>
            </q-input>
          </td>
          <td><q-input v-model="m.name" dense outlined :disable="r.closed" /></td>
          <td><q-input v-model="m.address" type="textarea" autogrow dense outlined :disable="r.closed" /></td>
          <td style="width: 11rem">
            <q-select :model-value="m.letter ?? ''" :options="letterOptions" emit-value map-options dense outlined :disable="r.closed"
              @update:model-value="(v: string) => (m.letter = v || null)" />
          </td>
          <td style="width: 3rem">
            <q-btn v-if="!r.closed && !r.used.has(m.id)" flat round dense size="sm" icon="delete" @click="A.members.splice(i, 1)"><q-tooltip>Supprimer</q-tooltip></q-btn>
          </td>
        </tr>
      </tbody>
    </q-markup-table>
    <div v-if="!r.closed" class="row items-center q-gutter-md q-mt-md">
      <q-btn outline no-caps color="primary" icon="add" label="Ajouter un propriétaire" @click="A.members.push({ id: '', name: '', address: '' })" />
      <span class="hint">Un propriétaire qui figure dans les comptes de l'exercice ne peut pas être supprimé.</span>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useRules } from 'src/stores/rules';

const r = useRules();
const A = computed(() => r.A);
const letterOptions = computed(() => [{ value: '', label: 'Standard' }, ...r.info!.variants.map((k) => ({ value: k, label: k }))]);
</script>
