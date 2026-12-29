import { createRouter, createWebHashHistory } from 'vue-router'

// Hash history: works with Tauri's custom protocol without any server-side fallback.
export const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: '/', name: 'home', component: () => import('@/pages/HomePage.vue') },
    { path: '/switches', name: 'switches', component: () => import('@/pages/SwitchesPage.vue') },
    { path: '/stutters', name: 'stutters', component: () => import('@/pages/StuttersPage.vue') },
    { path: '/stutters/:id(\\d+)', name: 'recording', component: () => import('@/pages/RecordingPage.vue') },
    { path: '/mods', name: 'mods', component: () => import('@/pages/ModsPage.vue') },
    { path: '/care', name: 'care', component: () => import('@/pages/CarePage.vue') },
    { path: '/myths', name: 'myths', component: () => import('@/pages/MythsPage.vue') },
    { path: '/history', name: 'history', component: () => import('@/pages/HistoryPage.vue') },
    { path: '/settings', name: 'settings', component: () => import('@/pages/SettingsPage.vue') },
  ],
})
