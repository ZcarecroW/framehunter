import { createRouter, createWebHashHistory } from 'vue-router'

// Hash history: works with Tauri's custom protocol without any server-side fallback.
export const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: '/', name: 'home', component: () => import('@/pages/HomePage.vue') },
    { path: '/settings', name: 'settings', component: () => import('@/pages/SettingsPage.vue') },
  ],
})
