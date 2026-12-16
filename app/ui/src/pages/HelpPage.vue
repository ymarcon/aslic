<!-- « Aide »: aide.md (public/), and the version of the app. -->
<template>
  <q-page padding class="page">
    <div class="row items-center q-mb-md">
      <q-btn flat no-caps icon="arrow_back" label="Retour" @click="router.back()" />
      <span class="text-grey-7 q-ml-md">Compta ASL, version {{ version }}</span>
    </div>
    <!-- eslint-disable-next-line vue/no-v-html -- aide.md is part of the app -->
    <article class="help" @click="follow" v-html="html" />
  </q-page>
</template>

<script setup lang="ts">
import { onMounted, ref } from 'vue';
import { useRouter } from 'vue-router';
import { getVersion } from '@tauri-apps/api/app';
import { markdown } from 'src/markdown';

const router = useRouter();
const html = ref('');
const version = ref('?');

onMounted(async () => {
  html.value = markdown(await fetch('aide.md').then((r) => r.text()).catch((e) => `Aide introuvable : ${e}`));
  version.value = await getVersion().catch(() => '?');
});

// links inside the help: sections of the page (the address keeps the app's own route)
function follow(e: MouseEvent) {
  const a = (e.target as HTMLElement).closest<HTMLAnchorElement>("a[href^='#']");
  if (!a) return;
  e.preventDefault();
  document.getElementById(a.getAttribute('href')!.slice(1))?.scrollIntoView({ behavior: 'smooth' });
}
</script>
