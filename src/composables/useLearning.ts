import { computed, ref } from "vue";
import {
  learningGoalArchive,
  learningGoalCreate,
  learningGoalList,
  learningGoalUpdate,
  learningMilestoneCreate,
  learningMilestoneDelete,
  learningMilestoneList,
  learningMilestoneUpdate,
  learningTopicArchive,
  learningTopicCreate,
  learningTopicList,
  learningTopicUpdate,
  taskList,
} from "@/services/ipc";
import { toAppError } from "@/lib/errors";
import type {
  LearningGoal,
  LearningGoalInput,
  LearningGoalStatus,
  LearningMilestone,
  LearningMilestoneStatus,
  LearningTopic,
  Task,
} from "@/types/ipc";

async function loadAllTasks(): Promise<Task[]> {
  return taskList({
    status: null,
    categoryId: null,
    projectId: null,
    includeCompleted: true,
    fromDate: null,
    toDate: null,
  });
}

/** 学习档案页的数据编排：方向、目标、里程碑与关联任务。 */
export function useLearning() {
  const topics = ref<LearningTopic[]>([]);
  const goals = ref<LearningGoal[]>([]);
  const milestones = ref<LearningMilestone[]>([]);
  const tasks = ref<Task[]>([]);
  const loading = ref(false);
  const loaded = ref(false);
  const loadError = ref("");
  const actionError = ref("");

  const topicsById = computed(() => new Map(topics.value.map((topic) => [topic.id, topic])));

  const goalsByTopic = computed(() => {
    const map = new Map<string, LearningGoal[]>();
    for (const goal of goals.value) {
      const list = map.get(goal.learningTopicId) ?? [];
      list.push(goal);
      map.set(goal.learningTopicId, list);
    }
    return map;
  });

  const milestonesByGoal = computed(() => {
    const map = new Map<string, LearningMilestone[]>();
    for (const milestone of milestones.value) {
      const list = map.get(milestone.learningGoalId) ?? [];
      list.push(milestone);
      map.set(milestone.learningGoalId, list);
    }
    for (const list of map.values()) {
      list.sort((left, right) => left.sortOrder - right.sortOrder);
    }
    return map;
  });

  const tasksByTopic = computed(() => {
    const map = new Map<string, Task[]>();
    for (const task of tasks.value) {
      if (!task.learningTopicId) continue;
      const list = map.get(task.learningTopicId) ?? [];
      list.push(task);
      map.set(task.learningTopicId, list);
    }
    return map;
  });

  /** 学习历史：已完成且关联了该方向的任务，按完成时间倒序。只记录完成事实。 */
  const historyByTopic = computed(() => {
    const map = new Map<string, Task[]>();
    for (const [topicId, list] of tasksByTopic.value) {
      map.set(
        topicId,
        list
          .filter((task) => task.status === "completed" && task.completedAt)
          .sort((left, right) => (right.completedAt ?? "").localeCompare(left.completedAt ?? "")),
      );
    }
    return map;
  });

  async function refreshTopicsAndGoals() {
    topics.value = await learningTopicList(true);
    goals.value = (
      await Promise.all(topics.value.map((topic) => learningGoalList(topic.id)))
    ).flat();
  }

  async function refreshGoalsAndMilestones() {
    goals.value = (
      await Promise.all(topics.value.map((topic) => learningGoalList(topic.id)))
    ).flat();
    milestones.value = (
      await Promise.all(goals.value.map((goal) => learningMilestoneList(goal.id)))
    ).flat();
  }

  async function load() {
    loading.value = true;
    loadError.value = "";
    try {
      await refreshTopicsAndGoals();
      milestones.value = (
        await Promise.all(goals.value.map((goal) => learningMilestoneList(goal.id)))
      ).flat();
      tasks.value = await loadAllTasks();
      loaded.value = true;
    } catch (error) {
      loadError.value = toAppError(error).message;
    } finally {
      loading.value = false;
    }
  }

  async function createTopic(name: string): Promise<LearningTopic> {
    actionError.value = "";
    try {
      const topic = await learningTopicCreate({ name, color: null });
      await refreshTopicsAndGoals();
      return topic;
    } catch (error) {
      actionError.value = toAppError(error).message;
      throw error;
    }
  }

  async function updateTopic(id: string, name: string): Promise<LearningTopic> {
    actionError.value = "";
    try {
      const topic = await learningTopicUpdate(id, { name, color: null });
      topics.value = topics.value.map((item) => (item.id === id ? topic : item));
      return topic;
    } catch (error) {
      actionError.value = toAppError(error).message;
      throw error;
    }
  }

  async function archiveTopic(id: string): Promise<LearningTopic> {
    actionError.value = "";
    try {
      const topic = await learningTopicArchive(id);
      topics.value = topics.value.map((item) => (item.id === id ? topic : item));
      return topic;
    } catch (error) {
      actionError.value = toAppError(error).message;
      throw error;
    }
  }

  async function createGoal(input: LearningGoalInput): Promise<LearningGoal> {
    actionError.value = "";
    try {
      const goal = await learningGoalCreate(input);
      await refreshGoalsAndMilestones();
      return goal;
    } catch (error) {
      actionError.value = toAppError(error).message;
      throw error;
    }
  }

  async function updateGoal(
    goal: LearningGoal,
    changes: {
      title?: string;
      description?: string | null;
      startDate?: string | null;
      targetDate?: string | null;
      status?: LearningGoalStatus;
    },
  ): Promise<void> {
    actionError.value = "";
    const nextStatus = changes.status ?? goal.status;
    const now = new Date().toISOString().replace(/\.\d{3}Z$/, "Z");

    try {
      const updated = await learningGoalUpdate(goal.id, {
        title: changes.title ?? goal.title,
        description:
          changes.description !== undefined ? changes.description : goal.description,
        startDate: changes.startDate !== undefined ? changes.startDate : goal.startDate,
        targetDate: changes.targetDate !== undefined ? changes.targetDate : goal.targetDate,
        status: nextStatus,
        completedAt: nextStatus === "completed" ? goal.completedAt ?? now : null,
      });
      goals.value = goals.value.map((item) => (item.id === updated.id ? updated : item));
    } catch (error) {
      actionError.value = toAppError(error).message;
      throw error;
    }
  }

  async function archiveGoal(goal: LearningGoal): Promise<void> {
    actionError.value = "";
    try {
      const archived = await learningGoalArchive(goal.id);
      goals.value = goals.value.map((item) => (item.id === archived.id ? archived : item));
    } catch (error) {
      actionError.value = toAppError(error).message;
      throw error;
    }
  }

  async function createMilestone(goalId: string, title: string): Promise<void> {
    actionError.value = "";
    try {
      await learningMilestoneCreate({
        learningGoalId: goalId,
        title,
        description: null,
        sortOrder: null,
      });
      await refreshGoalsAndMilestones();
    } catch (error) {
      actionError.value = toAppError(error).message;
      throw error;
    }
  }

  async function updateMilestone(
    milestone: LearningMilestone,
    changes: { title?: string; status?: LearningMilestoneStatus },
  ): Promise<void> {
    actionError.value = "";
    const nextStatus = changes.status ?? milestone.status;
    const now = new Date().toISOString().replace(/\.\d{3}Z$/, "Z");

    try {
      const updated = await learningMilestoneUpdate(milestone.id, {
        title: changes.title ?? milestone.title,
        description: milestone.description,
        sortOrder: milestone.sortOrder,
        status: nextStatus,
        completedAt:
          nextStatus === "completed" ? milestone.completedAt ?? now : null,
      });
      milestones.value = milestones.value.map((item) =>
        item.id === updated.id ? updated : item,
      );
    } catch (error) {
      actionError.value = toAppError(error).message;
      throw error;
    }
  }

  async function deleteMilestone(milestone: LearningMilestone): Promise<void> {
    actionError.value = "";
    try {
      await learningMilestoneDelete(milestone.id);
      milestones.value = milestones.value.filter((item) => item.id !== milestone.id);
    } catch (error) {
      actionError.value = toAppError(error).message;
      throw error;
    }
  }

  return {
    topics,
    goals,
    milestones,
    tasks,
    topicsById,
    goalsByTopic,
    milestonesByGoal,
    tasksByTopic,
    historyByTopic,
    loading,
    loaded,
    loadError,
    actionError,
    load,
    createTopic,
    updateTopic,
    archiveTopic,
    createGoal,
    updateGoal,
    archiveGoal,
    createMilestone,
    updateMilestone,
    deleteMilestone,
  };
}
