import { computed, ref } from "vue";
import {
  projectArchive,
  projectCreate,
  projectList,
  projectPhaseCreate,
  projectPhaseDelete,
  projectPhaseList,
  projectPhaseReorder,
  projectPhaseUpdate,
  projectUpdate,
  taskList,
} from "@/services/ipc";
import { toAppError } from "@/lib/errors";
import type {
  Project,
  ProjectCreateInput,
  ProjectPhase,
  ProjectPhaseStatus,
  ProjectUpdateInput,
  Task,
} from "@/types/ipc";

/** 全部任务（含已完成与已取消），项目详情据此展示关联任务与历史。 */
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

/**
 * 项目管理页的数据编排：项目、阶段与关联任务。
 * 阶段顺序以 Rust 返回的 sort_order 为准，页面只做展示与重排请求。
 */
export function useProjects() {
  const projects = ref<Project[]>([]);
  const phases = ref<ProjectPhase[]>([]);
  const tasks = ref<Task[]>([]);
  const loading = ref(false);
  const loaded = ref(false);
  const loadError = ref("");
  const actionError = ref("");

  const projectsById = computed(
    () => new Map(projects.value.map((project) => [project.id, project])),
  );

  const phasesByProject = computed(() => {
    const map = new Map<string, ProjectPhase[]>();
    for (const phase of phases.value) {
      const list = map.get(phase.projectId) ?? [];
      list.push(phase);
      map.set(phase.projectId, list);
    }
    for (const list of map.values()) {
      list.sort((left, right) => left.sortOrder - right.sortOrder);
    }
    return map;
  });

  const tasksByProject = computed(() => {
    const map = new Map<string, Task[]>();
    for (const task of tasks.value) {
      if (!task.projectId) continue;
      const list = map.get(task.projectId) ?? [];
      list.push(task);
      map.set(task.projectId, list);
    }
    return map;
  });

  async function refreshPhases() {
    phases.value = (
      await Promise.all(projects.value.map((project) => projectPhaseList(project.id)))
    ).flat();
  }

  async function load() {
    loading.value = true;
    loadError.value = "";
    try {
      projects.value = await projectList(null);
      await refreshPhases();
      tasks.value = await loadAllTasks();
      loaded.value = true;
    } catch (error) {
      loadError.value = toAppError(error).message;
    } finally {
      loading.value = false;
    }
  }

  async function create(input: ProjectCreateInput): Promise<Project> {
    actionError.value = "";
    try {
      const project = await projectCreate(input);
      await load();
      return project;
    } catch (error) {
      actionError.value = toAppError(error).message;
      throw error;
    }
  }

  async function update(id: string, input: ProjectUpdateInput): Promise<Project> {
    actionError.value = "";
    try {
      const project = await projectUpdate(id, input);
      projects.value = projects.value.map((item) => (item.id === id ? project : item));
      return project;
    } catch (error) {
      actionError.value = toAppError(error).message;
      throw error;
    }
  }

  async function archive(id: string): Promise<Project> {
    actionError.value = "";
    try {
      const project = await projectArchive(id);
      projects.value = projects.value.map((item) => (item.id === id ? project : item));
      return project;
    } catch (error) {
      actionError.value = toAppError(error).message;
      throw error;
    }
  }

  async function createPhase(projectId: string, name: string): Promise<void> {
    actionError.value = "";
    try {
      await projectPhaseCreate({
        projectId,
        name,
        description: null,
        sortOrder: null,
      });
      await refreshPhases();
    } catch (error) {
      actionError.value = toAppError(error).message;
      throw error;
    }
  }

  async function updatePhase(
    phase: ProjectPhase,
    changes: {
      name?: string;
      status?: ProjectPhaseStatus;
    },
  ): Promise<void> {
    actionError.value = "";
    const nextStatus = changes.status ?? phase.status;
    const now = new Date().toISOString().replace(/\.\d{3}Z$/, "Z");

    try {
      const updated = await projectPhaseUpdate(phase.id, {
        name: changes.name ?? phase.name,
        description: phase.description,
        status: nextStatus,
        startedAt:
          nextStatus === "in_progress" && !phase.startedAt ? now : phase.startedAt,
        completedAt:
          nextStatus === "completed" ? phase.completedAt ?? now : null,
      });
      phases.value = phases.value.map((item) => (item.id === updated.id ? updated : item));
    } catch (error) {
      actionError.value = toAppError(error).message;
      throw error;
    }
  }

  async function deletePhase(phase: ProjectPhase): Promise<void> {
    actionError.value = "";
    try {
      await projectPhaseDelete(phase.id);
      // 关联任务的阶段字段由数据库置空，重新读取任务以显示真实状态。
      await Promise.all([refreshPhases(), loadAllTasks().then((rows) => (tasks.value = rows))]);
    } catch (error) {
      actionError.value = toAppError(error).message;
      throw error;
    }
  }

  async function movePhase(projectId: string, phaseId: string, direction: -1 | 1): Promise<void> {
    actionError.value = "";
    const ordered = (phasesByProject.value.get(projectId) ?? []).map((item) => item.id);
    const index = ordered.indexOf(phaseId);
    const target = index + direction;
    if (index < 0 || target < 0 || target >= ordered.length) return;

    [ordered[index], ordered[target]] = [ordered[target], ordered[index]];

    try {
      phases.value = [
        ...phases.value.filter((item) => item.projectId !== projectId),
        ...(await projectPhaseReorder(projectId, ordered)),
      ];
    } catch (error) {
      actionError.value = toAppError(error).message;
      throw error;
    }
  }

  return {
    projects,
    phases,
    tasks,
    projectsById,
    phasesByProject,
    tasksByProject,
    loading,
    loaded,
    loadError,
    actionError,
    load,
    create,
    update,
    archive,
    createPhase,
    updatePhase,
    deletePhase,
    movePhase,
  };
}
