import { computed, ref } from "vue";
import { defineStore } from "pinia";
import {
  categoryList,
  learningTopicList,
  projectList,
  projectPhaseList,
  timerFocusTotals,
  timerGetState,
  timerHistory,
  timerPause,
  timerResolveRecovery,
  timerResume,
  timerStart,
  timerStop,
} from "@/services/ipc";
import { toAppError } from "@/lib/errors";
import type {
  ActivityCategory,
  FocusTotals,
  LearningTopic,
  Project,
  ProjectPhase,
  RecoveryResolutionInput,
  TimerSessionDetail,
  TimerStartInput,
  TimerStartPreset,
  TimerState,
} from "@/types/ipc";

/**
 * 全局计时器状态。
 *
 * 唯一数据来源是 Rust：每次状态变化都返回完整 TimerState；
 * 这里的 `nowMs` 只用于把持久化的开始时间换算成实时展示，
 * 不做独立的时长累计。任何窗口、任何页面看到的都是同一份后端状态。
 */
export const useTimerStore = defineStore("timer", () => {
  const state = ref<TimerState | null>(null);
  const history = ref<TimerSessionDetail[]>([]);
  const totals = ref<FocusTotals>({ projects: [], learningTopics: [] });
  const loading = ref(false);
  const actionError = ref("");
  const referenceError = ref("");
  /** 计时状态版本号：页面据此重新读取首页、项目和学习数据。 */
  const revision = ref(0);

  const panelOpen = ref(false);
  const startOpen = ref(false);
  const startPreset = ref<TimerStartPreset | null>(null);

  const categories = ref<ActivityCategory[]>([]);
  const learningTopics = ref<LearningTopic[]>([]);
  const projects = ref<Project[]>([]);
  const projectPhases = ref<ProjectPhase[]>([]);
  let referencesLoaded = false;

  const nowMs = ref(Date.now());
  let ticker: number | undefined;

  const activeSession = computed(() => state.value?.activeSession ?? null);
  const pausedSessions = computed(() => state.value?.pausedSessions ?? []);
  const needsReviewSessions = computed(() => state.value?.needsReviewSessions ?? []);
  const pausedCount = computed(() => pausedSessions.value.length);
  const reviewCount = computed(() => needsReviewSessions.value.length);

  const activeElapsedSeconds = computed(() => {
    const detail = activeSession.value;
    if (!detail) return 0;

    let seconds = detail.focusSeconds;
    if (detail.session.status === "running" && detail.openSegment) {
      const started = Date.parse(detail.openSegment.startedAt);
      if (!Number.isNaN(started)) {
        seconds += Math.max(0, Math.floor((nowMs.value - started) / 1000));
      }
    }
    return seconds;
  });

  const projectTotals = computed(
    () => new Map(totals.value.projects.map((total) => [total.id, total.focusMinutes])),
  );
  const topicTotals = computed(
    () => new Map(totals.value.learningTopics.map((total) => [total.id, total.focusMinutes])),
  );

  const categoriesById = computed(
    () => new Map(categories.value.map((category) => [category.id, category])),
  );
  const topicsById = computed(
    () => new Map(learningTopics.value.map((topic) => [topic.id, topic])),
  );
  const projectsById = computed(
    () => new Map(projects.value.map((project) => [project.id, project])),
  );

  function ensureTicker() {
    if (ticker !== undefined) return;
    ticker = window.setInterval(() => {
      nowMs.value = Date.now();
    }, 1000);
  }

  function stopTicker() {
    if (ticker === undefined) return;
    window.clearInterval(ticker);
    ticker = undefined;
  }

  function syncClock() {
    nowMs.value = Date.now();
  }

  async function refresh(): Promise<void> {
    loading.value = true;
    try {
      state.value = await timerGetState();
      syncClock();
    } catch (error) {
      actionError.value = toAppError(error).message;
    } finally {
      loading.value = false;
    }
  }

  async function loadHistory(): Promise<void> {
    try {
      history.value = await timerHistory(30);
    } catch (error) {
      actionError.value = toAppError(error).message;
    }
  }

  async function loadTotals(): Promise<void> {
    try {
      totals.value = await timerFocusTotals();
    } catch (error) {
      actionError.value = toAppError(error).message;
    }
  }

  async function ensureReferences(force = false): Promise<void> {
    if (referencesLoaded && !force) return;
    try {
      const [categoryRows, topicRows, projectRows] = await Promise.all([
        categoryList(true),
        learningTopicList(true),
        projectList(null),
      ]);
      categories.value = categoryRows;
      learningTopics.value = topicRows;
      projects.value = projectRows;
      projectPhases.value = (
        await Promise.all(projectRows.map((project) => projectPhaseList(project.id)))
      ).flat();
      referencesLoaded = true;
      referenceError.value = "";
    } catch (error) {
      referenceError.value = toAppError(error).message;
    }
  }

  function apply(next: TimerState) {
    state.value = next;
    revision.value += 1;
    syncClock();
  }

  /** 处理命令失败：若冲突来自已有运行中的活动，立即同步最新状态。 */
  async function handleActionError(error: unknown): Promise<string> {
    const payload = toAppError(error);
    actionError.value = payload.message;
    if (payload.code === "TIMER_ALREADY_RUNNING") {
      await refresh();
    }
    return payload.message;
  }

  async function openPanel() {
    panelOpen.value = true;
    await Promise.all([refresh(), loadHistory(), loadTotals()]);
    // 学习方向、项目与阶段可能在应用运行期间新建，每次打开都重新读取，避免旧列表残留。
    void ensureReferences(true);
  }

  function togglePanel() {
    if (panelOpen.value) {
      panelOpen.value = false;
      return;
    }
    void openPanel();
  }

  function closePanel() {
    panelOpen.value = false;
  }

  async function openStart(preset: TimerStartPreset | null = null) {
    startPreset.value = preset;
    startOpen.value = true;
    actionError.value = "";
    panelOpen.value = false;
    // 强制刷新：应用运行期间新建的学习方向、项目或阶段必须能立刻出现在下拉里。
    await Promise.all([refresh(), ensureReferences(true)]);
  }

  function closeStart() {
    startOpen.value = false;
    startPreset.value = null;
  }

  async function start(input: TimerStartInput): Promise<void> {
    actionError.value = "";
    try {
      apply(await timerStart(input));
      startOpen.value = false;
      startPreset.value = null;
      await Promise.all([loadHistory(), loadTotals()]);
    } catch (error) {
      throw new Error(await handleActionError(error));
    }
  }

  async function pause(pauseReason: string | null): Promise<void> {
    actionError.value = "";
    try {
      apply(await timerPause(pauseReason));
      await Promise.all([loadHistory(), loadTotals()]);
    } catch (error) {
      throw new Error(await handleActionError(error));
    }
  }

  async function resume(sessionId: string): Promise<void> {
    actionError.value = "";
    try {
      apply(await timerResume(sessionId));
      await Promise.all([loadHistory(), loadTotals()]);
    } catch (error) {
      throw new Error(await handleActionError(error));
    }
  }

  async function stop(sessionId: string): Promise<void> {
    actionError.value = "";
    try {
      apply(await timerStop(sessionId));
      await Promise.all([loadHistory(), loadTotals()]);
    } catch (error) {
      throw new Error(await handleActionError(error));
    }
  }

  async function resolveRecovery(input: RecoveryResolutionInput): Promise<void> {
    actionError.value = "";
    try {
      apply(await timerResolveRecovery(input));
      await Promise.all([loadHistory(), loadTotals()]);
    } catch (error) {
      throw new Error(await handleActionError(error));
    }
  }

  /** 收到 Rust 的 timer-state-changed 事件后同步；事件不是唯一数据来源。 */
  async function syncFromEvent(): Promise<void> {
    try {
      state.value = await timerGetState();
      revision.value += 1;
      syncClock();
      await Promise.all([loadHistory(), loadTotals()]);
    } catch {
      // 事件同步失败不打断当前界面，下一次操作或打开面板会重新读取。
    }
  }

  function clearActionError() {
    actionError.value = "";
  }

  return {
    state,
    history,
    totals,
    loading,
    actionError,
    referenceError,
    revision,
    panelOpen,
    startOpen,
    startPreset,
    categories,
    learningTopics,
    projects,
    projectPhases,
    categoriesById,
    topicsById,
    projectsById,
    activeSession,
    pausedSessions,
    needsReviewSessions,
    pausedCount,
    reviewCount,
    activeElapsedSeconds,
    projectTotals,
    topicTotals,
    ensureTicker,
    stopTicker,
    refresh,
    loadHistory,
    loadTotals,
    ensureReferences,
    openPanel,
    togglePanel,
    closePanel,
    openStart,
    closeStart,
    start,
    pause,
    resume,
    stop,
    resolveRecovery,
    syncFromEvent,
    clearActionError,
  };
});
