<!-- Association details and letter texts of the year, with a preview of each letter. -->
<template>
  <div v-if="A">
    <q-card flat bordered class="q-mb-md"><q-card-section class="row items-center q-gutter-sm">
      <span class="col hint">{{ r.closed ? 'Exercice clôturé : textes figés.' : `Textes des courriers ${r.info!.year}. Variables possibles : ${r.info!.placeholders.join(', ')}.` }}</span>
      <q-btn outline no-caps color="primary" icon="visibility" label="Aperçu appel" @click="preview('call')" />
      <q-btn outline no-caps color="primary" icon="visibility" label="Aperçu arrêté" @click="preview('statement')" />
    </q-card-section></q-card>

    <div class="row q-col-gutter-md items-start">
      <div class="col-12 col-md-4">
        <q-card flat bordered><q-card-section class="q-gutter-md">
          <div class="text-weight-medium">Association</div>
          <q-input v-model="A.name" label="Nom" outlined dense :readonly="r.closed" />
          <q-input v-model="A.address" label="Adresse" type="textarea" autogrow outlined dense :readonly="r.closed" />
          <q-input v-model="A.city" label="Ville" outlined dense :readonly="r.closed" hint="en tête de lettre : « Ville, le 01/05/2026 »" />
        </q-card-section></q-card>
      </div>
      <div class="col-12 col-md-8">
        <q-card flat bordered><q-card-section class="q-gutter-md">
          <div class="text-weight-medium">Appel de charges</div>
          <q-input v-model="A.letters.call" label="Texte de l'appel" type="textarea" outlined :readonly="r.closed" input-style="min-height: 12rem" />
          <q-input v-for="k in Object.keys(A.letters.variants)" :key="k" v-model="A.letters.variants[k]" :label="VARIANTS[k] ?? `Variante « ${k} »`"
            type="textarea" outlined :readonly="r.closed" input-style="min-height: 12rem" />
          <q-input v-model="A.letters.payment" label="Modalités de paiement" type="textarea" outlined :readonly="r.closed" hint="imprimées sous le montant à payer" input-style="min-height: 8rem" />
          <q-input v-model="A.letters.signature" label="Signature" type="textarea" autogrow outlined :readonly="r.closed" />
        </q-card-section></q-card>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { Notify } from 'quasar';
import { useAccounts } from 'src/stores/accounts';
import { useRules } from 'src/stores/rules';
import { read } from 'src/api';
import { message } from 'src/format';

const a = useAccounts();
const r = useRules();
const A = computed(() => r.A);
const VARIANTS: Record<string, string> = {
  copro: 'Appel, variante « copro » (propriétaires ayant ce modèle de courrier)',
  anticipation: "Appel par anticipation (tant que le budget n'est pas voté)",
};

// the preview uses the saved texts: save first what was typed
async function preview(kind: 'call' | 'statement') {
  try {
    if (r.dirty && !r.closed) {
      await r.save();
      Notify.create({ type: 'positive', message: `Règles ${r.info!.year} enregistrées.` });
    }
    await read('preview_letter', { dir: a.dir, year: r.info!.year, kind });
  } catch (e) {
    Notify.create({ type: 'negative', message: `Non enregistré : ${message(e)}`, multiLine: true, timeout: 0, closeBtn: 'Fermer' });
  }
}
</script>
