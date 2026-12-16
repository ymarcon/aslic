// Quasar CLI config: a plain SPA, loaded by the Tauri window (app/tauri.conf.json).
import { defineConfig } from '#q-app/wrappers';

export default defineConfig(() => ({
  boot: [],
  css: ['app.scss'],
  extras: ['material-icons'],
  build: {
    target: { browser: ['es2022', 'safari15'] },
    vueRouterMode: 'hash',
    typescript: { strict: true, vueShim: true },
  },
  devServer: { port: 9000, open: false },
  framework: {
    lang: 'fr',
    config: { notify: { position: 'top', timeout: 4000 } },
    plugins: ['Notify', 'Dialog'],
  },
}));
