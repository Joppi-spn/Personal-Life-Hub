import { computed, ref } from "vue";
import {
  categoryList,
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
import { isActiveStatus, isInboxTask, recurrenceWindow } from "@/lib/task";
import type {
  ActivityCategory,
  LearningTopic,
  Project,
  ProjectPhase,
  RecurrenceRule,
  RecurrenceRuleInput,
  Task,
  TaskCreateInput,
  TaskListFilter,
  TaskStatus,
  TaskUpdateInput,
} from "@/types/ipc";

/** 一次性读取全部任务（含已完成/已取消），视图层再按标签与筛选条件派生。 */
function fullTaskFilter(): TaskListFilter {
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
 * 「日程与任务」页的数据编排：统一维护任务集合与分类/学习方向引用数据。
 * 每次写操作后重新读取同一来源，保证 Inbox、列表、详情看到的是同一条记录。
 */
export function useTaskBoard() {
  const tasks = ref<Task[]>([]);
  const categories = ref<ActivityCategory[]>([]);
  const learningTopics = ref<LearningTopic[]>([]);
  const recurrenceRules = ref<RecurrenceRule[]>([]);
  const projects = ref<Project[]>([]);
  const projectPhases = ref<ProjectPhase[]>([]);
  const loading = ref(false);
  const loaded = ref(false);
  const loadError = ref("");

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
  const phasesByProject = computed(() => {
    const map = new Map<string, ProjectPhase[]>();
    for (const phase of projectPhases.value) {
      const list = map.get(phase.projectId) ?? [];
      list.push(phase);
      map.set(phase.projectId, list);
    }
    for (const list of map.values()) {
      list.sort((left, right) => left.sortOrder - right.sortOrder);
    }
    return map;
  });
  const activeCategories = computed(() => categories.value.filter((item) => !item.isArchived));
  const activeTopics = computed(() => learningTopics.value.filter((item) => !item.isArchived));

  const inboxTasks = computed(() =>
    tasks.value
      .filter(isInboxTask)
      .filter((task) => isActiveStatus(task.status))
      .sort((left, right) => right.createdAt.localeCompare(left.createdAt)),
  );

  const pendingTaskCount = computed(
    () => tasks.value.filter((task) => isActiveStatus(task.status)).length,
  );

  /**
   * 先按日期窗口查询以触发 Rust 补齐重复实例，再读取完整任务集合。
   * 窗口查询会过滤日期，因此不能直接作为页面数据源。
   */
  async function refreshTasks() {
    const window = recurrenceWindow();
    await taskList({
      ...fullTaskFilter(),
      fromDate: window.fromDate,
      toDate: window.toDate,
    });
    tasks.value = await taskList(fullTaskFilter());
  }

  async function refreshRecurrenceRules() {
    recurrenceRules.value = await recurrenceList(false);
  }

  async function load() {
    loading.value = true;
    loadError.value = "";
    try {
      await refreshTasks();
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
      loaded.value = true;
    } catch (error) {
      loadError.value = toAppError(error).message;
    } finally {
      loading.value = false;
    }
  }

  async function createTask(input: TaskCreateInput): Promise<Task> {
    const created = await taskCreate(input);
    await refreshTasks();
    return created;
  }

  async function updateTask(id: string, input: TaskUpdateInput): Promise<Task> {
    const updated = await taskUpdate(id, input);
    await refreshTasks();
    return updated;
  }

  async function setStatus(id: string, status: TaskStatus): Promise<Task> {
    const updated = await taskSetStatus(id, status);
    await refreshTasks();
    return updated;
  }

  async function deleteTask(id: string): Promise<void> {
    await taskDelete(id);
    await refreshTasks();
  }

  async function createRecurrence(input: RecurrenceRuleInput): Promise<RecurrenceRule> {
    const rule = await recurrenceCreate(input);
    // 立即补齐规则开始日期的实例，让新建的重复任务可见（即使超出默认窗口）。
    await taskList({
      ...fullTaskFilter(),
      fromDate: input.startDate,
      toDate: input.startDate,
    });
    await refreshTasks();
    await refreshRecurrenceRules();
    return rule;
  }

  async function updateRecurrence(
    id: string,
    input: RecurrenceRuleInput,
  ): Promise<RecurrenceRule> {
    const rule = await recurrenceUpdate(id, input);
    await refreshTasks();
    await refreshRecurrenceRules();
    return rule;
  }

  async function setRecurrenceActive(
    id: string,
    isActive: boolean,
  ): Promise<RecurrenceRule> {
    const rule = await recurrenceSetActive(id, isActive);
    await refreshTasks();
    await refreshRecurrenceRules();
    return rule;
  }

  return {
    tasks,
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
    phasesByProject,
    activeCategories,
    activeTopics,
    inboxTasks,
    pendingTaskCount,
    loading,
    loaded,
    loadError,
    load,
    createTask,
    updateTask,
    setStatus,
    deleteTask,
    createRecurrence,
    updateRecurrence,
    setRecurrenceActive,
  };
}
