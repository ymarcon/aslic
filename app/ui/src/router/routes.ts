import type { RouteRecordRaw } from 'vue-router';

// Pages of a year: /2026/operations… The year in the address is the one shown.
export const YEAR_PAGES = ['synthese', 'proprietaires', 'depenses', 'dettes', 'operations', 'releves', 'justificatifs', 'evolution',
  'association/proprietaires', 'association/repartition', 'association/courriers'];

const routes: RouteRecordRaw[] = [
  {
    path: '/',
    component: () => import('layouts/MainLayout.vue'),
    children: [
      { path: '', name: 'home', component: () => import('pages/HomePage.vue') },
      { path: 'aide', name: 'aide', component: () => import('pages/HelpPage.vue') },
      {
        path: ':year(\\d+)',
        component: () => import('layouts/YearLayout.vue'),
        children: [
          { path: '', redirect: (to) => `/${String(to.params.year)}/synthese` },
          { path: 'synthese', component: () => import('pages/SummaryPage.vue') },
          { path: 'proprietaires', component: () => import('pages/MembersPage.vue') },
          { path: 'depenses', component: () => import('pages/ExpensesPage.vue') },
          { path: 'dettes', component: () => import('pages/PayablesPage.vue') },
          { path: 'operations', component: () => import('pages/EntriesPage.vue') },
          { path: 'releves', component: () => import('pages/StatementsPage.vue') },
          { path: 'justificatifs', component: () => import('pages/DocumentsPage.vue') },
          { path: 'evolution', component: () => import('pages/EvolutionPage.vue') },
          {
            path: 'association',
            component: () => import('layouts/AssocLayout.vue'),
            children: [
              { path: '', redirect: (to) => `/${String(to.params.year)}/association/proprietaires` },
              { path: 'proprietaires', component: () => import('pages/association/OwnersPage.vue') },
              { path: 'repartition', component: () => import('pages/association/SharesPage.vue') },
              { path: 'courriers', component: () => import('pages/association/LettersPage.vue') },
            ],
          },
        ],
      },
    ],
  },
  { path: '/:catchAll(.*)*', redirect: '/' },
];

export default routes;
