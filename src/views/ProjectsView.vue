<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import {
  Archive,
  CheckCircle2,
  FolderKanban,
  Pencil,
  Plus,
  RefreshCw,
  Timer,
  XCircle,
} from "lucide-vue-next";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import ProjectCard from "@/components/projects/ProjectCard.vue";
import ProjectPhaseRow from "@/components/projects/ProjectPhaseRow.vue";
import { useProjects } from "@/composables/useProjects";
import { toAppError } from "@/lib/errors";
import { phaseProgress, PROJECT_STATUS_OPTIONS, projectStatusMeta } from "@/lib/project";
import { formatDueDate, formatMinutes, taskStatusMeta, toLocalDateKey } from "@/lib/task";
import { useTimerStore } from "@/stores/timer";
import type { Project, ProjectPhase, ProjectPhaseStatus, ProjectStatus } from "@/types/ipc";

const {
  projects,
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
} = useProjects();

const timerStore = useTimerStore();

const today = toLocalDateKey();
const filter = ref<"all" | ProjectStatus>("all");
const selectedId = ref<string | null>(null);
const pending = ref(false);

const creating = ref(false);
const createName = ref("");
const createDescription = ref("");
const createError = ref("");
const createSaving = ref(false);

const editing = ref(false);
const editName = ref("");
const editDescription = ref("");
const editStatus = ref<ProjectStatus>("active");

const phaseName = ref("");
const phaseError = ref("");
const archiveConfirm = ref(false);

const statusTabs = computed(() => [
  { key: "all" as const, label: "全部", count: projects.value.length },
  {
    key: "active" as const,
    label: "进行中",
    count: projects.value.filter((project) => project.status === "active").length,
  },
  {
    key: "completed" as const,
    label: "已完成",
    count: projects.value.filter((project) => project.status === "completed").length,
  },
  {
    key: "archived" as const,
    label: "已归档",
    count: projects.value.filter((project) => project.status === "archived").length,
  },
]);

const filteredProjects = computed(() =>
  filter.value === "all"
    ? projects.value
    : projects.value.filter((project) => project.status === filter.value),
);

const selectedProject = computed(() =>
  selectedId.value ? projectsById.value.get(selectedId.value) ?? null : null,
);

const selectedPhases = computed(() =>
  selectedProject.value ? phasesByProject.value.get(selectedProject.value.id) ?? [] : [],
);

const selectedTasks = computed(() =>
  selectedProject.value ? tasksByProject.value.get(selectedProject.value.id) ?? [] : [],
);

const selectedProgress = computed(() => phaseProgress(selectedPhases.value));
const selectedMeta = computed(() =>
  selectedProject.value ? projectStatusMeta(selectedProject.value.status) : null,
);

const openTaskCount = computed(
  () =>
    selectedTasks.value.filter(
      (task) => task.status !== "completed" && task.status !== "cancelled",
    ).length,
);

function selectProject(project: Project) {
  selectedId.value = project.id;
}

function syncEditForm(project: Project | null) {
  editing.value = false;
  archiveConfirm.value = false;
  phaseName.value = "";
  phaseError.value = "";
  editName.value = project?.name ?? "";
  editDescription.value = project?.description ?? "";
  editStatus.value = project?.status ?? "active";
}

watch(
  () => selectedProject.value?.id,
  () => syncEditForm(selectedProject.value),
);

onMounted(async () => {
  await load();
  void timerStore.loadTotals();
  if (!selectedId.value || !projectsById.value.has(selectedId.value)) {
    const first =
      projects.value.find((project) => project.status === "active") ?? projects.value[0] ?? null;
    selectedId.value = first?.id ?? null;
    syncEditForm(first);
  }
});

// 计时状态变化后刷新项目累计投入；同一 Focus 片段只计一次。
watch(
  () => timerStore.revision,
  () => {
    void timerStore.loadTotals();
  },
);

function startCreate() {
  creating.value = true;
  createName.value = "";
  createDescription.value = "";
  createError.value = "";
}

async function submitCreate() {
  const name = createName.value.trim();
  if (!name) {
    createError.value = "项目名称不能为空";
    return;
  }

  createSaving.value = true;
  createError.value = "";
  try {
    const project = await create({
      name,
      description: createDescription.value.trim() ? createDescription.value.trim() : null,
    });
    creating.value = false;
    filter.value = "all";
    selectedId.value = project.id;
    syncEditForm(project);
  } catch (error) {
    createError.value = toAppError(error).message;
  } finally {
    createSaving.value = false;
  }
}

async function submitEdit() {
  const project = selectedProject.value;
  if (!project) return;
  const name = editName.value.trim();
  if (!name) return;

  pending.value = true;
  try {
    await update(project.id, {
      name,
      description: editDescription.value.trim() ? editDescription.value.trim() : null,
      status: editStatus.value,
    });
    editing.value = false;
  } catch {
    // 错误信息由 composable 统一保存，面板保持打开。
  } finally {
    pending.value = false;
  }
}

async function submitArchive() {
  const project = selectedProject.value;
  if (!project) return;

  pending.value = true;
  try {
    await archive(project.id);
    archiveConfirm.value = false;
    filter.value = "all";
  } catch {
    // 错误信息由 composable 统一保存。
  } finally {
    pending.value = false;
  }
}

async function addPhase() {
  const project = selectedProject.value;
  const name = phaseName.value.trim();
  if (!project) return;
  if (!name) {
    phaseError.value = "阶段名称不能为空";
    return;
  }

  pending.value = true;
  phaseError.value = "";
  try {
    await createPhase(project.id, name);
    phaseName.value = "";
  } catch (error) {
    phaseError.value = toAppError(error).message;
  } finally {
    pending.value = false;
  }
}

async function handlePhaseUpdate(
  phase: ProjectPhase,
  changes: { name?: string; status?: ProjectPhaseStatus },
) {
  pending.value = true;
  try {
    await updatePhase(phase, changes);
  } catch {
    // 错误信息由 composable 统一保存。
  } finally {
    pending.value = false;
  }
}

async function handlePhaseMove(phase: ProjectPhase, direction: -1 | 1) {
  const project = selectedProject.value;
  if (!project) return;
  pending.value = true;
  try {
    await movePhase(project.id, phase.id, direction);
  } catch {
    // 错误信息由 composable 统一保存。
  } finally {
    pending.value = false;
  }
}

async function handlePhaseDelete(phase: ProjectPhase) {
  pending.value = true;
  try {
    await deletePhase(phase);
  } catch {
    // 错误信息由 composable 统一保存。
  } finally {
    pending.value = false;
  }
}

function phaseNameOf(phaseId: string | null): string | null {
  if (!phaseId) return null;
  return selectedPhases.value.find((phase) => phase.id === phaseId)?.name ?? "阶段已失效";
}
</script>

<template>
  <div class="mx-auto max-w-6xl space-y-4">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div class="inline-flex flex-wrap gap-1 rounded-xl border border-border bg-card p-1">
        <button
          v-for="tab in statusTabs"
          :key="tab.key"
          type="button"
          class="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-sm transition-colors"
          :class="
            filter === tab.key
              ? 'bg-primary font-medium text-primary-foreground'
              : 'text-muted-foreground hover:bg-muted hover:text-foreground'
          "
          @click="filter = tab.key"
        >
          {{ tab.label }}
          <span
            class="rounded-full px-1.5 text-xs"
            :class="filter === tab.key ? 'bg-primary-foreground/20' : 'bg-muted'"
          >
            {{ tab.count }}
          </span>
        </button>
      </div>

      <div class="flex items-center gap-2">
        <Button variant="outline" size="sm" :disabled="loading" @click="load">
          <RefreshCw :class="loading ? 'animate-spin' : ''" />
          刷新
        </Button>
        <Button @click="startCreate">
          <Plus />
          新建项目
        </Button>
      </div>
    </div>

    <p
      v-if="loadError"
      class="flex items-center gap-1.5 rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      <XCircle class="size-3.5" />
      读取项目失败：{{ loadError }}
      <button type="button" class="ml-auto underline" @click="load">重试</button>
    </p>

    <p
      v-if="actionError"
      class="flex items-center gap-1.5 rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      <XCircle class="size-3.5" />
      {{ actionError }}
    </p>

    <section v-if="creating" class="rounded-xl border border-border bg-card p-4">
      <h2 class="text-sm font-semibold">新建项目</h2>
      <p class="mt-1 text-xs text-muted-foreground">
        新项目会以通用阶段模板作为起点，创建后可自由增删、改名、排序和修改阶段状态。
      </p>
      <div class="mt-3 grid gap-3">
        <div class="grid gap-1.5">
          <label for="project-name" class="text-xs font-medium text-muted-foreground">项目名称</label>
          <Input id="project-name" v-model="createName" placeholder="例如：Note Archiver" />
        </div>
        <div class="grid gap-1.5">
          <label for="project-desc" class="text-xs font-medium text-muted-foreground">
            项目描述（可选）
          </label>
          <textarea
            id="project-desc"
            v-model="createDescription"
            rows="2"
            class="w-full resize-none rounded-lg border border-input bg-card px-3 py-2 text-sm outline-none transition-colors placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/25"
            placeholder="一句话说明这个项目要做什么"
          />
        </div>
      </div>
      <p v-if="createError" class="mt-2 text-xs text-destructive">{{ createError }}</p>
      <div class="mt-3 flex justify-end gap-2">
        <Button variant="ghost" :disabled="createSaving" @click="creating = false">取消</Button>
        <Button :disabled="createSaving" @click="submitCreate">
          {{ createSaving ? "创建中…" : "创建项目" }}
        </Button>
      </div>
    </section>

    <div v-if="loading && !loaded" class="rounded-xl border border-border bg-card p-8 text-center text-xs text-muted-foreground">
      正在读取项目…
    </div>

    <div v-else-if="projects.length === 0" class="rounded-xl border border-dashed border-border bg-card p-10 text-center">
      <FolderKanban class="mx-auto size-8 text-muted-foreground/60" />
      <p class="mt-3 text-sm font-medium">还没有项目</p>
      <p class="mt-1 text-xs text-muted-foreground">
        创建第一个项目后，会自动得到通用阶段模板，可随时调整。
      </p>
      <Button size="sm" class="mt-3" @click="startCreate">
        <Plus />
        新建项目
      </Button>
    </div>

    <div v-else class="grid gap-4 lg:grid-cols-[320px_minmax(0,1fr)]">
      <div class="space-y-2">
        <p v-if="filteredProjects.length === 0" class="rounded-xl border border-dashed border-border bg-card p-6 text-center text-xs text-muted-foreground">
          当前筛选下没有项目。
        </p>
        <ProjectCard
          v-for="project in filteredProjects"
          :key="project.id"
          :project="project"
          :phases="phasesByProject.get(project.id) ?? []"
          :task-count="(tasksByProject.get(project.id) ?? []).length"
          :focus-minutes="timerStore.projectTotals.get(project.id) ?? 0"
          :active="project.id === selectedId"
          @select="selectProject(project)"
        />
      </div>

      <section v-if="selectedProject" class="space-y-4">
        <div class="rounded-xl border border-border bg-card">
          <header class="flex flex-wrap items-start justify-between gap-3 border-b border-border px-4 py-3">
            <div class="min-w-0">
              <div class="flex flex-wrap items-center gap-2">
                <h2 class="text-base font-semibold">{{ selectedProject.name }}</h2>
                <span
                  v-if="selectedMeta"
                  class="inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium"
                  :class="selectedMeta.className"
                >
                  {{ selectedMeta.label }}
                </span>
              </div>
              <p class="mt-1 text-xs text-muted-foreground">
                {{ selectedProject.description || "暂无项目描述" }}
              </p>
            </div>
            <div class="flex flex-wrap gap-2">
              <Button v-if="!editing" variant="outline" size="sm" :disabled="pending" @click="editing = true">
                <Pencil />
                编辑项目
              </Button>
              <Button
                v-if="selectedProject.status !== 'archived' && !archiveConfirm"
                variant="ghost"
                size="sm"
                :disabled="pending"
                @click="archiveConfirm = true"
              >
                <Archive />
                归档项目
              </Button>
            </div>
          </header>

          <div v-if="editing" class="space-y-3 px-4 py-4">
            <div class="grid gap-1.5">
              <label for="project-edit-name" class="text-xs font-medium text-muted-foreground">项目名称</label>
              <Input id="project-edit-name" v-model="editName" />
            </div>
            <div class="grid gap-1.5">
              <label for="project-edit-desc" class="text-xs font-medium text-muted-foreground">项目描述</label>
              <textarea
                id="project-edit-desc"
                v-model="editDescription"
                rows="2"
                class="w-full resize-none rounded-lg border border-input bg-card px-3 py-2 text-sm outline-none transition-colors focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/25"
              />
            </div>
            <div class="grid gap-1.5">
              <label for="project-edit-status" class="text-xs font-medium text-muted-foreground">项目状态</label>
              <select
                id="project-edit-status"
                v-model="editStatus"
                class="h-9 rounded-lg border border-input bg-card px-3 text-sm outline-none focus-visible:border-ring"
              >
                <option v-for="option in PROJECT_STATUS_OPTIONS" :key="option.value" :value="option.value">
                  {{ option.label }}
                </option>
              </select>
            </div>
            <div class="flex justify-end gap-2">
              <Button variant="ghost" size="sm" :disabled="pending" @click="syncEditForm(selectedProject)">
                取消
              </Button>
              <Button size="sm" :disabled="pending" @click="submitEdit">
                {{ pending ? "保存中…" : "保存项目" }}
              </Button>
            </div>
          </div>

          <div
            v-if="archiveConfirm"
            class="m-4 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-warning/40 bg-warning/10 px-3 py-2 text-xs"
          >
            <span>归档只改变项目状态，不会删除阶段和关联任务，历史记录会保留。</span>
            <span class="flex gap-2">
              <Button variant="ghost" size="sm" :disabled="pending" @click="archiveConfirm = false">取消</Button>
              <Button size="sm" :disabled="pending" @click="submitArchive">确认归档</Button>
            </span>
          </div>
        </div>

        <div class="rounded-xl border border-border bg-card">
          <header class="flex flex-wrap items-center justify-between gap-2 border-b border-border px-4 py-3">
            <h3 class="text-sm font-semibold">项目阶段</h3>
            <span class="text-xs text-muted-foreground">
              已完成 {{ selectedProgress.completed }}/{{ selectedProgress.total }} 个阶段
            </span>
          </header>
          <div class="space-y-2 p-4">
            <ProjectPhaseRow
              v-for="(phase, index) in selectedPhases"
              :key="phase.id"
              :phase="phase"
              :can-move-up="index > 0"
              :can-move-down="index < selectedPhases.length - 1"
              :pending="pending"
              @move="handlePhaseMove(phase, $event)"
              @update="handlePhaseUpdate(phase, $event)"
              @delete="handlePhaseDelete(phase)"
            />

            <p v-if="selectedPhases.length === 0" class="text-xs text-muted-foreground">
              这个项目还没有阶段，可以在下方添加；没有任务的阶段也可以独立维护。
            </p>

            <div class="flex flex-wrap items-center gap-2 border-t border-border pt-3">
              <Input
                v-model="phaseName"
                class="h-9 min-w-[10rem] flex-1"
                placeholder="新增阶段名称，例如：内容迁移"
                :disabled="pending"
                @keydown.enter.prevent="addPhase"
              />
              <Button variant="outline" size="sm" :disabled="pending" @click="addPhase">
                <Plus />
                添加阶段
              </Button>
            </div>
            <p v-if="phaseError" class="text-xs text-destructive">{{ phaseError }}</p>
          </div>
        </div>

        <div class="rounded-xl border border-border bg-card">
          <header class="flex flex-wrap items-center justify-between gap-2 border-b border-border px-4 py-3">
            <h3 class="text-sm font-semibold">关联任务</h3>
            <span class="text-xs text-muted-foreground">
              共 {{ selectedTasks.length }} 条 · 未完成 {{ openTaskCount }} 条
            </span>
          </header>
          <div class="space-y-2 p-4">
            <div
              v-if="selectedTasks.length === 0"
              class="rounded-lg border border-dashed border-border p-6 text-center text-xs text-muted-foreground"
            >
              还没有任务关联到这个项目。可在任务编辑面板的「项目」区域关联，任务也可只关联项目不选阶段。
            </div>

            <div
              v-for="task in selectedTasks"
              :key="task.id"
              class="flex flex-wrap items-center gap-2 rounded-lg border border-border px-3 py-2"
            >
              <div class="min-w-0 flex-1">
                <p class="truncate text-sm font-medium">{{ task.title }}</p>
                <p class="mt-0.5 text-xs text-muted-foreground">
                  <span v-if="task.projectPhaseId">
                    阶段：{{ phaseNameOf(task.projectPhaseId) }}
                  </span>
                  <span v-else>未指定阶段</span>
                  <span v-if="task.dueDate"> · 截止 {{ formatDueDate(task.dueDate) }}</span>
                  <span v-if="task.estimatedDurationMinutes">
                    · 预计 {{ formatMinutes(task.estimatedDurationMinutes) }}
                  </span>
                </p>
              </div>
              <span
                class="inline-flex shrink-0 items-center rounded-full px-2.5 py-0.5 text-xs font-medium"
                :class="taskStatusMeta(task, today).className"
              >
                {{ taskStatusMeta(task, today).label }}
              </span>
            </div>

            <p class="text-xs text-muted-foreground">
              项目筛选可在「日程与任务 → 全部任务」中按项目查看；预计时长不是实际投入。
            </p>
          </div>
        </div>

        <div class="rounded-xl border border-border bg-card p-4">
          <h3 class="flex items-center gap-1.5 text-sm font-semibold">
            <Timer class="size-4 text-primary" />
            累计投入
          </h3>
          <div class="mt-3 rounded-lg bg-secondary/60 p-4">
            <p class="text-2xl font-semibold text-accent-foreground">
              {{ formatMinutes(timerStore.projectTotals.get(selectedProject.id) ?? 0) }}
            </p>
            <p class="mt-1 text-xs text-muted-foreground">
              只统计该项目的已确认 Focus 片段，不含暂停、待核对与预计时长。
            </p>
          </div>
          <p class="mt-2 text-xs text-muted-foreground">
            一个计时片段同时关联项目与学习方向时，只会分别在各自维度计入一次，不会相加成重复总时长。
          </p>
        </div>
      </section>

      <section v-else class="flex items-center justify-center rounded-xl border border-dashed border-border bg-card p-10 text-center">
        <div>
          <FolderKanban class="mx-auto size-8 text-muted-foreground/60" />
          <p class="mt-2 text-sm font-medium">选择一个项目</p>
          <p class="mt-1 text-xs text-muted-foreground">左侧项目卡片可以查看阶段、关联任务与投入位置。</p>
        </div>
      </section>
    </div>

    <p class="flex items-center gap-1.5 text-xs text-muted-foreground">
      <CheckCircle2 class="size-3.5" />
      阶段完成数只表示阶段状态，不代表精确工作量百分比；软件不会自动拆分阶段任务。
    </p>
  </div>
</template>
