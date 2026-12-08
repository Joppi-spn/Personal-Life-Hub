import { createApp } from "vue";
import { createPinia } from "pinia";
import App from "./App.vue";
import router from "./router";
import { setClockOverride } from "./lib/clock";
import "./assets/styles/main.css";

createApp(App).use(createPinia()).use(router).mount("#app");

// 仅开发环境：通过 DevTools 控制“当前时刻”，用于验证跨天与托盘恢复，不修改系统时钟。
if (import.meta.env.DEV) {
  (window as unknown as { __PLH_CLOCK__: unknown }).__PLH_CLOCK__ = {
    set: setClockOverride,
    reset: () => setClockOverride(null),
  };
}
