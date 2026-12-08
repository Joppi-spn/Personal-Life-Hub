import { onMounted, onUnmounted, ref } from "vue";
import { CLOCK_CHANGED_EVENT, todayKey } from "@/lib/clock";

/**
 * 跟踪电脑本地日期，并在窗口重新获得焦点、从托盘恢复或跨过午夜时通知页面。
 *
 * - `today`：当前本地日期；
 * - `tick`：需要重新读取汇总数据的信号（窗口恢复、时钟覆盖变化、跨天）。
 *
 * 页面只需要监听 `tick` 重新查询即可，日期判断始终使用本地日期。
 */
export function useLocalToday() {
  const today = ref(todayKey());
  const tick = ref(0);

  function setToday(next: string) {
    today.value = next;
    tick.value += 1;
  }

  /** 窗口恢复或时钟覆盖变化：无论日期是否变化都重新读取。 */
  function syncNow() {
    setToday(todayKey());
  }

  /** 定时检查：只在日期真正变化时触发，避免频繁请求。 */
  function syncIfDateChanged() {
    const next = todayKey();
    if (next !== today.value) {
      setToday(next);
    }
  }

  function handleVisibilityChange() {
    if (document.visibilityState === "visible") {
      syncNow();
    }
  }

  let timer: number | undefined;

  onMounted(() => {
    window.addEventListener("focus", syncNow);
    window.addEventListener(CLOCK_CHANGED_EVENT, syncNow);
    document.addEventListener("visibilitychange", handleVisibilityChange);
    timer = window.setInterval(syncIfDateChanged, 30_000);
  });

  onUnmounted(() => {
    window.removeEventListener("focus", syncNow);
    window.removeEventListener(CLOCK_CHANGED_EVENT, syncNow);
    document.removeEventListener("visibilitychange", handleVisibilityChange);
    if (timer !== undefined) {
      window.clearInterval(timer);
    }
  });

  return { today, tick, syncNow };
}
