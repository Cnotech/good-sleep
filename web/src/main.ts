import { createApp } from "vue";
import { createPinia } from "pinia";
import { createRouter, createWebHashHistory } from "vue-router";
import "./style.css";
import App from "./App.vue";
import Overview from "./Overview.vue";
const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: "/", component: Overview },
    { path: "/rules", component: () => import("./Rules.vue") },
    { path: "/devices", component: () => import("./Devices.vue") },
    { path: "/routers", component: () => import("./Routers.vue") },
    { path: "/calendar", component: () => import("./Calendar.vue") },
    { path: "/settings", component: () => import("./Settings.vue") },
    { path: "/events", component: () => import("./Events.vue") },
    { path: "/:pathMatch(.*)*", redirect: "/" },
  ],
  scrollBehavior: () => ({ top: 0 }),
});
createApp(App).use(createPinia()).use(router).mount("#app");
