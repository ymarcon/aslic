<!-- Synthèse: key figures of the year, differences with last year's closing, year actions. -->
<template>
  <div v-if="s">
    <div class="cards">
      <q-card v-for="c in cards" :key="c.k" flat bordered><q-card-section>
        <div class="k">{{ c.k }}</div><div class="v">{{ c.v }}<small v-if="c.of" class="text-grey-7"> / {{ c.of }}</small></div>
      </q-card-section></q-card>
    </div>

    <q-expansion-item v-if="s.carry.length" class="q-mt-md bg-orange-1 rounded-borders" icon="warning" header-class="text-orange-10"
      :label="`Le 1er janvier ${s.year} ne reprend pas exactement la clôture ${s.year - 1} (${s.carry.length} différence${s.carry.length > 1 ? 's' : ''}, reprises telles quelles des anciens tableaux)`">
      <ul class="q-mt-none q-pb-md"><li v-for="d in s.carry" :key="d">{{ d }}</li></ul>
    </q-expansion-item>

    <h2 class="section">Exercice {{ s.year }}</h2>
    <q-card flat bordered><q-card-section class="row items-center q-gutter-md">
      <div class="col">{{ status }}</div>
      <q-btn v-if="s.closed && !s.next_closed" outline no-caps color="primary" icon="lock_open" :label="`Rouvrir ${s.year}`" @click="reopen" />
      <q-btn v-if="canClose" unelevated no-caps color="primary" icon="lock" :label="`Clôturer ${s.year}…`" @click="close" />
      <q-btn v-if="!s.has_next && s.prev_closed" outline no-caps color="primary" icon="add" :label="`Préparer l'exercice ${s.year + 1}`" @click="next" />
    </q-card-section></q-card>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useRouter } from 'vue-router';
import { useAccounts } from 'src/stores/accounts';
import { frDate, money, sum } from 'src/format';
import { confirm, run } from 'src/write';

const a = useAccounts();
const router = useRouter();
const s = computed(() => a.summary!);

const cards = computed(() => [
  { k: 'Banque au 1er janvier', v: money(s.value.bank_opening) },
  { k: 'Banque (opérations saisies)', v: money(s.value.bank) },
  { k: 'Dépenses réalisées / budget', v: money(s.value.realized_total), of: money(s.value.budget_total) },
  { k: 'Dettes fournisseurs', v: money(sum(s.value.payables, 'amount')) },
]);
const canClose = computed(() => !s.value.closed && s.value.prev_closed && !s.value.todo);
const status = computed(() => {
  const x = s.value, y = x.year;
  if (x.closed) return `Exercice ${y} clôturé${x.provisional ? ', comptes pas encore approuvés en AG (arrêtés « provisoires »)' : ', comptes approuvés en AG'}.`;
  let t = `Exercice ${y} en cours${x.ag_date ? `, budget voté en AG le ${frDate(x.ag_date)}` : ', budget non voté (projet) : les appels sont envoyés par anticipation'}.`;
  if (!x.prev_closed) t += ` Clôturez d'abord ${y - 1}.`;
  else if (x.todo) t += ` Clôture possible quand les ${x.todo} opération(s) « à affecter » seront affectées.`;
  return t;
});

async function close() {
  const y = s.value.year;
  if (await confirm('Clôture', `Clôturer l'exercice ${y} ?\n\nLes opérations de ${y} ne pourront plus être modifiées (sauf en rouvrant l'exercice). Les soldes seront reportés sur ${y + 1}.`, 'Clôturer'))
    await run('close_year', {}, `Exercice ${y} clôturé, soldes reportés sur ${y + 1}.`);
}
async function reopen() {
  const y = s.value.year;
  if (await confirm('Réouverture', `Rouvrir l'exercice ${y} pour le corriger ?`, 'Rouvrir')) await run('reopen_year', {}, `Exercice ${y} rouvert.`);
}
async function next() {
  const y = s.value.year;
  if (await run('create_next', {}, `Exercice ${y + 1} créé : saisissez son budget. Ses soldes d'ouverture suivront ${y} jusqu'à sa clôture.`))
    await router.push(`/${y + 1}/depenses`);
}
</script>
