import { computed, ref } from "vue";
import {
  categoryList,
  dashboardGetSummary,
  learningTopicList,
  projectList,
  projectPhaseList,
  recurrenceCreate,
  recurrenceList,
  recurrenceSetActive,
  recurrenceUpdate,
  taskCreate,
  taskDelete,
  taskList,
  taskSetStatus,
  taskUpdate,
} from "@/services/ipc";
import { toAppError } from "@/lib/errors";
import { todayKey } from "@/lib/clock";
import type {
  ActivityCategory,
  DashboardReminder,
  DashboardSummary,
  LearningTopic,
  Project,
  ProjectPhase,
  RecurrenceRule,
  RecurrenceRuleInput,
  Task,
  TaskCreateInput,
  TaskStatus,
  TaskUpdateInput,
  TimeSession,
} from "@/types/ipc";

function plainTaskFilter() {
  return {
    status: null,
    categoryId: null,
    projectId: null,
    includeCompleted: true,
    fromDate: null,
    toDate: null,
  };
}

/**
 * 首页与日程页共用的当天数据编排。
 *
 * 唯一数据来源是 `dashboard_get_summary(date)`；所有写操作完成后重新读取同一日期，
 * 保证首页、日程页和详情抽屉看到的是同一份数据。重复实例的补齐由后端在查询时完成。
 */
export function useAgenda(initialDate: string = todayKey()) {
  const date = ref(initialDate);
  const summary = ref<DashboardSummary | null>(null);
  const categories = ref<ActivityCategory[]>([]);
  const learningTopics = ref<LearningTopic[]>([]);
  const recurrenceRules = ref<RecurrenceRule[]>([]);
  const projects = ref<Project[]>([]);
  const projectPhases = ref<ProjectPhase[]>([]);
  const loading = ref(false);
  const loaded = ref(false);
  const loadError = ref("");

  let requestId = 0;
  let referencesLoaded = false;

  const categoriesById = computed(
    () => new Map(categories.value.map((category) => [category.id, category])),
  );
  const topicsById = computed(
    () => new Map(learningTopics.value.map((topic) => [topic.id, topic])),
  );
  const rulesById = computed(
    () => new Map(recurrenceRules.value.map((rule) => [rule.id, rule])),
  );
  const projectsById = computed(
    () => new Map(projects.value.map((project) => [project.id, project])),
  );
  const phasesById = computed(
    () => new Map(projectPhases.value.map((phase) => [phase.id, phase])),
  );

  const timeline = computed<Task[]>(() => summary.value?.timeline ?? []);
  const todayItems = computed<Task[]>(() => summary.value?.todayItems ?? []);
  const upcomingDue = computed<Task[]>(() => summary.value?.upcomingDue ?? []);
  const nextStep = computed<Task | null>(() => summary.value?.nextStep ?? null);
  const reminders = computed<DashboardReminder[]>(() => summary.value?.reminders ?? []);
  const currentSession = computed<TimeSession | null>(
    () => summary.value?.currentSession ?? null,
  );
  const completedToday = computed(() => summary.value?.completedToday ?? 0);
  const plannedMinutes = computed(() => summary.value?.plannedMinutes ?? 0);
  const actualFocusMinutes = computed(() => summary.value?.actualFocusMinutes ?? 0);

  async function load(targetDate: string = date.value): Promise<void> {
    const currentRequest = ++requestId;
    loading.value = true;
    loadError.value = "";
    try {
      const result = await dashboardGetSummary(targetDate);
      if (currentRequest !== requestId) return;
      summary.value = result;
      date.value = result.date;
      loaded.value = true;
    } catch (error) {
      if (currentRequest !== requestId) return;
      loadError.value = toAppError(error).message;
    } finally {
      if (currentRequest === requestId) {
        loading.value = false;
      }
    }
  }

  async function loadReferences(): Promise<void> {
    if (referencesLoaded) return;
    const [categoryRows, topicRows, ruleRows, projectRows] = await Promise.all([
      categoryList(true),
      learningTopicList(true),
      recurrenceList(false),
      projectList(null),
    ]);
    categories.value = categoryRows;
    learningTopics.value = topicRows;
    recurrenceRules.value = ruleRows;
    projects.value = projectRows;
    projectPhases.value = (
      await Promise.all(projectRows.map((project) => projectPhaseList(project.id)))
    ).flat();
    referencesLoaded = true;
  }

  async function refreshRules(): Promise<void> {
    recurrenceRules.value = await recurrenceList(false);
  }

  async function createTask(input: TaskCreateInput): Promise<Task> {
    const created = await taskCreate(input);
    await load();
    return created;
  }

  async function updateTask(id: string, input: TaskUpdateInput): Promise<Task> {
    const updated = await taskUpdate(id, input);
    await load();
    return updated;
  }

  async function setStatus(id: string, status: TaskStatus): Promise<Task> {
    const updated = await taskSetStatus(id, status);
    await load();
    return updated;
  }

  async function deleteTask(id: string): Promise<void> {
    await taskDelete(id);
    await load();
  }

  async function createRecurrence(input: RecurrenceRuleInput): Promise<RecurrenceRule> {
    const rule = await recurrenceCreate(input);
    // 让规则开始日期的实例立即可见，即使当天不是当前查看的日期。
    await taskList({
      ...plainTaskFilter(),
      fromDate: input.startDate,
      toDate: input.startDate,
    });
    await Promise.all([load(), refreshRules()]);
    return rule;
  }

  async function updateRecurrence(
    id: string,
    input: RecurrenceRuleInput,
  ): Promise<RecurrenceRule> {
    const rule = await recurrenceUpdate(id, input);
    await Promise.all([load(), refreshRules()]);
    return rule;
  }

  async function setRecurrenceActive(
    id: string,
    isActive: boolean,
  ): Promise<RecurrenceRule> {
    const rule = await recurrenceSetActive(id, isActive);
    await Promise.all([load(), refreshRules()]);
    return rule;
  }

  return {
    date,
    summary,
    categories,
    learningTopics,
    recurrenceRules,
    projects,
    projectPhases,
    categoriesById,
    topicsById,
    rulesById,
    projectsById,
    phasesById,
    timeline,
    todayItems,
    upcomingDue,
    nextStep,
    reminders,
    currentSession,
    completedToday,
    plannedMinutes,
    actualFocusMinutes,
    loading,
    loaded,
    loadError,
    load,
    loadReferences,
    createTask,
    updateTask,
    setStatus,
    deleteTask,
    createRecurrence,
    updateRecurrence,
    setRecurrenceActive,
  };
}
