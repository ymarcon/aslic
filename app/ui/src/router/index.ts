import { defineRouter } from '#q-app/wrappers';
import { createRouter, createWebHashHistory } from 'vue-router';
import routes, { YEAR_PAGES } from './routes';
import { useAccounts } from 'src/stores/accounts';

export default defineRouter(function () {
  const router = createRouter({ history: createWebHashHistory(), routes, scrollBehavior: () => ({ left: 0, top: 0 }) });

  router.beforeEach(async (to) => {
    const a = useAccounts();
    // at start: reopen the last folder (if it is gone, the home page asks for another one)
    if (!a.opened && a.dir) await a.open(a.dir).catch((e) => (a.error = String(e)));
    const page = localStorage.getItem('page');
    const start = a.defaultYear();
    if (to.name === 'home' && a.opened && start) return `/${start}/${YEAR_PAGES.includes(page ?? '') ? page : 'synthese'}`;
    if (!to.params.year) return true;
    if (!a.opened) return '/';
    // a year that is not (or no longer) in the folder: same page, default year
    if (!a.years.includes(Number(to.params.year))) return start ? to.fullPath.replace(/^\/\d+/, `/${start}`) : '/';
    return true;
  });
  // the page shown comes back at the next start
  router.afterEach((to) => {
    const page = to.path.replace(/^\/\d+\//, '');
    if (to.params.year && YEAR_PAGES.includes(page)) localStorage.setItem('page', page);
  });
  return router;
});
