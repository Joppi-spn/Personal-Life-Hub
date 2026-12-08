import { computed, ref } from "vue";
import { defineStore } from "pinia";

function toLocalDateKey(date: Date): string {
  const offsetMs = date.getTimezoneOffset() * 60_000;
  return new Date(date.getTime() - offsetMs).toISOString().slice(0, 10);
}

/**
 * 全局界面状态：只保存 UI 偏好与当前浏览位置。
 * 业务数据（任务、计时、统计）后续统一由 Rust 提供，不长期复制到 Pinia。
 */
export const useAppStore = defineStore("app", () => {
  const sidebarCollapsed = ref(false);
  const activeDate = ref(toLocalDateKey(new Date()));
  /** 全局任务数据版本号：快速输入等跨页面写操作后递增，当前页面据此重新读取。 */
  const taskRevision = ref(0);

  const activeDateLabel = computed(() =>
    new Intl.DateTimeFormat("zh-CN", {
      year: "numeric",
      month: "long",
      day: "numeric",
      weekday: "long",
    }).format(new Date(`${activeDate.value}T00:00:00`)),
  );

  function toggleSidebar() {
    sidebarCollapsed.value = !sidebarCollapsed.value;
  }

  /** 其他页面（例如顶栏快速输入）写入任务后通知当前页面刷新。 */
  function notifyTasksChanged() {
    taskRevision.value += 1;
  }

  return {
    sidebarCollapsed,
    activeDate,
    activeDateLabel,
    taskRevision,
    toggleSidebar,
    notifyTasksChanged,
  };
});
