<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import {
  CalendarClock,
  CheckCircle2,
  FunnelX,
  Inbox,
  ListTodo,
  Plus,
  RefreshCw,
  Search,
  XCircle,
} from "lucide-vue-next";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import ScheduleTimeline from "@/components/agenda/ScheduleTimeline.vue";
import TaskDetailDrawer from "@/components/tasks/TaskDetailDrawer.vue";
import TaskEditPanel from "@/components/tasks/TaskEditPanel.vue";
import TaskRow from "@/components/tasks/TaskRow.vue";
import { useAgenda } from "@/composables/useAgenda";
import { useLocalToday } from "@/composables/useLocalToday";
import { useTaskBoard } from "@/composables/useTaskBoard";
import { todayKey } from "@/lib/clock";
import { toAppError } from "@/lib/errors";
import {
  formatDateLabel,
  formatMinutes,
  isOverdue,
  TASK_STATUS_FILTER_OPTIONS,
} from "@/lib/task";
import { useAppStore } from "@/stores/app";
import { useTimerStore } from "@/stores/timer";
import type { Task, TaskCreateInput, TaskPanelSubmit, TaskStatus } from "@/types/ipc";

type TabKey = "today" | "inbox" | "all";

const {
  tasks,
  categories,
  learningTopics,
  projects,
  projectPhases,
  categoriesById,
  topicsById,
  rulesById,
  projectsById,
  phasesById,
  activeCategories,
  inboxTasks,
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
} = useTaskBoard();

const { today, tick } = useLocalToday();
const agenda = useAgenda(todayKey());
const appStore = useAppStore();
const timerStore = useTimerStore();

const activeTab = ref<TabKey>("today");
const selectedDate = ref(today.value);
let lastToday = today.value;
const agendaReferenceError = ref("");

onMounted(async () => {
  void load();
  try {
    await agenda.loadReferences();
  } catch (error) {
    agendaReferenceError.value = toAppError(error).message;
  }
  await agenda.load(selectedDate.value);
});

// 日期切换：重新读取该日期的汇总（同时触发重复实例补齐）。
watch(selectedDate, (value, previous) => {
  if (value === previous) return;
  notice.value = "";
  void agenda.load(value);
});

// 窗口恢复、从托盘回来或跨过午夜：跟随今天，否则刷新当前查看的日期。
watch(tick, () => {
  const nextToday = today.value;
  if (selectedDate.value === lastToday) {
    if (nextToday !== selectedDate.value) {
      selectedDate.value = nextToday;
      return;
    }
    void agenda.load(selectedDate.value);
  } else {
    void agenda.load(selectedDate.value);
  }
  lastToday = nextToday;
});

// 顶栏快速输入等跨页面写操作完成后，重新读取任务列表与当前查看的日期。
watch(
  () => appStore.taskRevision,
  () => {
    void load();
    void agenda.load(selectedDate.value);
  },
);

const agendaTasks = computed(() => {
  const map = new Map<string, Task>();
  for (const task of [
    ...agenda.timeline.value,
    ...agenda.todayItems.value,
    ...agenda.upcomingDue.value,
  ]) {
    map.set(task.id, task);
  }
  if (agenda.nextStep.value) {
    map.set(agenda.nextStep.value.id, agenda.nextStep.value);
  }
  return [...map.values()];
});

function categoryOf(task: Task) {
  const id = task.categoryId;
  return id ? categoriesById.value.get(id) ?? agenda.categoriesById.value.get(id) ?? null : null;
}

function topicOf(task: Task) {
  const id = task.learningTopicId;
  return id ? topicsById.value.get(id) ?? agenda.topicsById.value.get(id) ?? null : null;
}

// ---------------------------------------------------------------------------
// Inbox 快速记录
// ---------------------------------------------------------------------------

const quickTitle = ref("");
const quickSaving = ref(false);
const quickError = ref("");

function blankTaskInput(title: string): TaskCreateInput {
  return {
    title,
    description: null,
    categoryId: null,
    learningTopicId: null,
    projectId: null,
    projectPhaseId: null,
    dueDate: null,
    scheduledStartAt: null,
    estimatedDurationMinutes: null,
    recurrenceRuleId: null,
    occurrenceDate: null,
    sortOrder: null,
  };
}

async function handleQuickAdd() {
  const title = quickTitle.value.trim();
  if (!title) {
    quickError.value = "任务名称不能为空";
    return;
  }

  quickSaving.value = true;
  quickError.value = "";
  try {
    await createTask(blankTaskInput(title));
    quickTitle.value = "";
  } catch (error) {
    quickError.value = toAppError(error).message;
  } finally {
    quickSaving.value = false;
  }
}

// ---------------------------------------------------------------------------
// 全部任务：搜索与筛选
// ---------------------------------------------------------------------------

const search = ref("");
const statusFilter = ref<"all" | TaskStatus | "overdue">("all");
const categoryFilter = ref("all");
const projectFilter = ref("all");
const dueFrom = ref("");
const dueTo = ref("");

const hasActiveFilter = computed(
  () =>
    search.value.trim() !== "" ||
    statusFilter.value !== "all" ||
    categoryFilter.value !== "all" ||
    projectFilter.value !== "all" ||
    dueFrom.value !== "" ||
    dueTo.value !== "",
);

const filteredTasks = computed(() => {
  const keyword = search.value.trim().toLocaleLowerCase();

  return tasks.value.filter((task) => {
    if (statusFilter.value === "overdue") {
      if (!isOverdue(task, today.value)) return false;
    } else if (statusFilter.value !== "all" && task.status !== statusFilter.value) {
      return false;
    }

    if (categoryFilter.value !== "all" && task.categoryId !== categoryFilter.value) {
      return false;
    }

    if (projectFilter.value !== "all" && task.projectId !== projectFilter.value) {
      return false;
    }

    if (dueFrom.value && (!task.dueDate || task.dueDate < dueFrom.value)) {
      return false;
    }

    if (dueTo.value && (!task.dueDate || task.dueDate > dueTo.value)) {
      return false;
    }

    if (keyword && !task.title.toLocaleLowerCase().includes(keyword)) {
      return false;
    }

    return true;
  });
});

function resetFilters() {
  search.value = "";
  statusFilter.value = "all";
  categoryFilter.value = "all";
  projectFilter.value = "all";
  dueFrom.value = "";
  dueTo.value = "";
}

// ---------------------------------------------------------------------------
// 统一编辑面板与详情抽屉
// ---------------------------------------------------------------------------

const editOpen = ref(false);
const editingTask = ref<Task | null>(null);
const saving = ref(false);
const saveError = ref("");
const notice = ref("");

const detailOpen = ref(false);
const selectedTaskId = ref<string | null>(null);
const actionPending = ref(false);
const actionError = ref("");

const selectedTask = computed(() => {
  const id = selectedTaskId.value;
  if (!id) return null;
  return (
    tasks.value.find((task) => task.id === id) ??
    agendaTasks.value.find((task) => task.id === id) ??
    null
  );
});
const selectedCategory = computed(() => {
  const id = selectedTask.value?.categoryId;
  return id
    ? categoriesById.value.get(id) ?? agenda.categoriesById.value.get(id) ?? null
    : null;
});
const selectedTopic = computed(() => {
  const id = selectedTask.value?.learningTopicId;
  return id ? topicsById.value.get(id) ?? agenda.topicsById.value.get(id) ?? null : null;
});
const selectedProject = computed(() => {
  const id = selectedTask.value?.projectId;
  return id ? projectsById.value.get(id) ?? null : null;
});
const selectedPhase = computed(() => {
  const id = selectedTask.value?.projectPhaseId;
  return id ? phasesById.value.get(id) ?? null : null;
});
const selectedRule = computed(() => {
  const id = selectedTask.value?.recurrenceRuleId;
  return id ? rulesById.value.get(id) ?? agenda.rulesById.value.get(id) ?? null : null;
});
const editingRule = computed(() => {
  const id = editingTask.value?.recurrenceRuleId;
  return id ? rulesById.value.get(id) ?? agenda.rulesById.value.get(id) ?? null : null;
});

function openCreate() {
  editingTask.value = null;
  saveError.value = "";
  notice.value = "";
  editOpen.value = true;
}

function openEdit(task: Task) {
  detailOpen.value = false;
  editingTask.value = task;
  saveError.value = "";
  notice.value = "";
  editOpen.value = true;
}

function openDetail(task: Task) {
  selectedTaskId.value = task.id;
  actionError.value = "";
  detailOpen.value = true;
}

function startTimerFromTask() {
  const task = selectedTask.value;
  if (!task) return;
  detailOpen.value = false;
  void timerStore.openStart({
    title: task.title,
    taskId: task.id,
    categoryId: task.categoryId,
    learningTopicId: task.learningTopicId,
    projectId: task.projectId,
    projectPhaseId: task.projectPhaseId,
  });
}

async function handleSubmit(payload: TaskPanelSubmit) {
  saving.value = true;
  saveError.value = "";
  notice.value = "";
  try {
    let savedTask: Task | null = null;

    switch (payload.kind) {
      case "create-task":
        savedTask = await createTask(payload.taskInput);
        break;
      case "update-task":
        savedTask = await updateTask(payload.taskId, payload.taskInput);
        break;
      case "create-recurrence": {
        const input = payload.recurrenceInput;
        const rule = await createRecurrence(input);
        savedTask =
          tasks.value.find(
            (task) =>
              task.recurrenceRuleId === rule.id && task.occurrenceDate === input.startDate,
          ) ?? null;
        notice.value = savedTask
          ? "重复规则已创建，已生成开始日期的实例。"
          : "重复规则已创建；对应日期的实例会在查询该日期时生成。";
        break;
      }
      case "update-recurrence":
        await updateRecurrence(payload.recurrenceId, payload.recurrenceInput);
        notice.value =
          "重复规则已更新：已生成的实例保留原内容，未来生成的实例使用新设置。";
        break;
    }

    // 首页与日程页共用同一份当天汇总，写操作后同步刷新。
    await agenda.load(selectedDate.value);

    editOpen.value = false;
    if (savedTask) {
      selectedTaskId.value = savedTask.id;
      actionError.value = "";
      detailOpen.value = true;
    } else if (editingTask.value) {
      selectedTaskId.value = editingTask.value.id;
      actionError.value = "";
      detailOpen.value = true;
    }
  } catch (error) {
    // 失败时保持面板打开，表单输入不丢失（分类失效时由用户重新选择）。
    saveError.value = toAppError(error).message;
  } finally {
    saving.value = false;
  }
}

async function handleToggleRecurrence(isActive: boolean) {
  const rule = selectedRule.value;
  if (!rule) return;

  actionPending.value = true;
  actionError.value = "";
  notice.value = "";
  try {
    await setRecurrenceActive(rule.id, isActive);
    await agenda.load(selectedDate.value);
    notice.value = isActive
      ? "重复规则已启用：查询未来日期时将按规则生成缺失实例。"
      : "重复规则已停用：已生成的实例保持不变，不再生成新实例。";
  } catch (error) {
    actionError.value = toAppError(error).message;
  } finally {
    actionPending.value = false;
  }
}

async function handleComplete(task: Task) {
  actionError.value = "";
  try {
    await setStatus(task.id, "completed");
    await agenda.load(selectedDate.value);
  } catch (error) {
    actionError.value = toAppError(error).message;
  }
}

async function handleSetStatus(status: TaskStatus) {
  if (!selectedTask.value) return;
  actionPending.value = true;
  actionError.value = "";
  try {
    await setStatus(selectedTask.value.id, status);
    await agenda.load(selectedDate.value);
  } catch (error) {
    actionError.value = toAppError(error).message;
  } finally {
    actionPending.value = false;
  }
}

async function handleDelete() {
  if (!selectedTask.value) return;
  actionPending.value = true;
  actionError.value = "";
  try {
    await deleteTask(selectedTask.value.id);
    await agenda.load(selectedDate.value);
    detailOpen.value = false;
    selectedTaskId.value = null;
  } catch (error) {
    actionError.value = toAppError(error).message;
  } finally {
    actionPending.value = false;
  }
}

const tabs = computed(() => [
  { key: "today" as TabKey, label: "今日安排", count: null as number | null },
  { key: "inbox" as TabKey, label: "Inbox", count: inboxTasks.value.length },
  { key: "all" as TabKey, label: "全部任务", count: tasks.value.length },
]);
</script>

<template>
  <div class="mx-auto max-w-5xl space-y-4">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div class="inline-flex rounded-xl border border-border bg-card p-1">
        <button
          v-for="tab in tabs"
          :key="tab.key"
          type="button"
          class="inline-flex items-center gap-1.5 rounded-lg px-3.5 py-1.5 text-sm transition-colors"
          :class="
            activeTab === tab.key
              ? 'bg-primary font-medium text-primary-foreground'
              : 'text-muted-foreground hover:bg-muted hover:text-foreground'
          "
          @click="activeTab = tab.key"
        >
          {{ tab.label }}
          <span
            v-if="tab.count !== null"
            class="rounded-full px-1.5 text-xs"
            :class="activeTab === tab.key ? 'bg-primary-foreground/20' : 'bg-muted'"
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
        <Button @click="openCreate">
          <Plus />
          新建任务
        </Button>
      </div>
    </div>

    <p
      v-if="loadError"
      class="flex items-center gap-1.5 rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      <XCircle class="size-3.5" />
      读取任务失败：{{ loadError }}
      <button type="button" class="ml-auto underline" @click="load">重试</button>
    </p>

    <p
      v-if="notice"
      class="flex items-center gap-1.5 rounded-lg border border-success/30 bg-success/10 px-3 py-2 text-xs text-success"
    >
      <CheckCircle2 class="size-3.5" />
      {{ notice }}
      <button type="button" class="ml-auto underline" @click="notice = ''">关闭</button>
    </p>

    <p
      v-if="actionError && !detailOpen"
      class="flex items-center gap-1.5 rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      <XCircle class="size-3.5" />
      {{ actionError }}
    </p>

    <!-- 今日安排：日期切换、时间轴与当天待办 -->
    <section v-if="activeTab === 'today'" class="space-y-4">
      <div class="rounded-xl border border-border bg-card p-4">
        <div class="flex flex-wrap items-center justify-between gap-3">
          <div class="flex min-w-0 items-center gap-2.5">
            <CalendarClock class="size-5 shrink-0 text-primary" />
            <div class="min-w-0">
              <p class="text-sm font-semibold">{{ formatDateLabel(selectedDate) }}</p>
              <p class="mt-0.5 text-xs text-muted-foreground">
                时间轴仅展示执行日期、开始时间与预计时长完整的任务；空闲时段保持为空。
              </p>
            </div>
          </div>

          <div class="flex flex-wrap items-center gap-2">
            <input
              v-model="selectedDate"
              type="date"
              class="h-9 rounded-lg border border-input bg-card px-2 text-sm outline-none transition-colors focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/25"
            />
            <Button
              variant="outline"
              size="sm"
              :disabled="selectedDate === today"
              @click="selectedDate = today"
            >
              回到今天
            </Button>
            <Button
              variant="outline"
              size="sm"
              :disabled="agenda.loading.value"
              @click="agenda.load(selectedDate)"
            >
              <RefreshCw :class="agenda.loading.value ? 'animate-spin' : ''" />
              刷新
            </Button>
          </div>
        </div>
      </div>

      <p
        v-if="agenda.loadError.value"
        class="flex items-center gap-1.5 rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
      >
        <XCircle class="size-3.5" />
        读取当天安排失败：{{ agenda.loadError.value }}
        <button type="button" class="ml-auto underline" @click="agenda.load(selectedDate)">重试</button>
      </p>

      <p
        v-if="agendaReferenceError"
        class="flex items-center gap-1.5 rounded-lg border border-warning/40 bg-warning/10 px-3 py-2 text-xs"
      >
        <XCircle class="size-3.5" />
        分类与重复规则读取失败：{{ agendaReferenceError }}（时间轴与待办仍可查看）
      </p>

      <section class="rounded-xl border border-border bg-card">
        <header class="flex flex-wrap items-center justify-between gap-2 border-b border-border px-4 py-3">
          <div class="flex items-center gap-2">
            <CalendarClock class="size-4 text-primary" />
            <h2 class="text-sm font-semibold">时间轴</h2>
          </div>
          <div class="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
            <span class="rounded-full bg-muted px-2.5 py-0.5">完成 {{ agenda.completedToday.value }} 项</span>
            <span class="rounded-full bg-secondary px-2.5 py-0.5 text-accent-foreground">
              计划 {{ formatMinutes(agenda.plannedMinutes.value) }}
            </span>
          </div>
        </header>

        <div class="p-4">
          <div
            v-if="agenda.loading.value && !agenda.loaded.value"
            class="rounded-lg border border-dashed border-border p-8 text-center text-xs text-muted-foreground"
          >
            正在读取当天安排…
          </div>

          <div
            v-else-if="agenda.timeline.value.length === 0"
            class="rounded-lg border border-dashed border-border p-8 text-center"
          >
            <CalendarClock class="mx-auto size-7 text-muted-foreground/60" />
            <p class="mt-2 text-sm font-medium">这一天没有安排时间块</p>
            <p class="mt-1 text-xs text-muted-foreground">
              只有同时填写执行日期、开始时间和预计时长的任务才会进入时间轴；有空档时不会自动填充。
            </p>
          </div>

          <ScheduleTimeline
            v-else
            :tasks="agenda.timeline.value"
            :categories-by-id="agenda.categoriesById.value"
            :topics-by-id="agenda.topicsById.value"
            :today="today"
            @open="openDetail"
            @complete="handleComplete"
          />
        </div>
      </section>

      <section class="rounded-xl border border-border bg-card">
        <header class="flex items-center justify-between gap-2 border-b border-border px-4 py-3">
          <div class="flex items-center gap-2">
            <ListTodo class="size-4 text-primary" />
            <h2 class="text-sm font-semibold">当天待办</h2>
          </div>
          <span class="text-xs text-muted-foreground">截止日期任务与当天重复实例</span>
        </header>

        <div class="space-y-2 p-4">
          <div
            v-if="agenda.todayItems.value.length === 0"
            class="rounded-lg border border-dashed border-border p-6 text-center"
          >
            <Inbox class="mx-auto size-6 text-muted-foreground/60" />
            <p class="mt-2 text-xs text-muted-foreground">
              当天没有其他待办。截止日期任务不会进入时间轴，除非同时设置了执行时间。
            </p>
          </div>

          <TaskRow
            v-for="task in agenda.todayItems.value"
            :key="task.id"
            :task="task"
            :category="categoryOf(task)"
            :topic="topicOf(task)"
            :today="today"
            @open="openDetail(task)"
            @complete="handleComplete(task)"
          />
        </div>
      </section>
    </section>

    <!-- Inbox -->
    <section v-else-if="activeTab === 'inbox'" class="space-y-3">
      <div class="rounded-xl border border-border bg-card p-4">
        <div class="flex flex-wrap items-center gap-2">
          <div class="relative min-w-0 flex-1">
            <Inbox class="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-muted-foreground" />
            <Input
              v-model="quickTitle"
              class="h-10 pl-9"
              placeholder="记录一件新任务，只填名称即可保存到 Inbox"
              :disabled="quickSaving"
              @keydown.enter.prevent="handleQuickAdd"
            />
          </div>
          <Button :disabled="quickSaving" @click="handleQuickAdd">
            <Plus />
            {{ quickSaving ? "保存中…" : "添加到 Inbox" }}
          </Button>
        </div>
        <p v-if="quickError" class="mt-2 flex items-center gap-1.5 text-xs text-destructive">
          <XCircle class="size-3.5" />
          {{ quickError }}
        </p>
        <p class="mt-2 text-xs text-muted-foreground">
          只填名称即可保存。需要截止日期或具体执行时间时，点击任务后在详情中编辑。
        </p>
      </div>

      <div v-if="loading && !loaded" class="rounded-xl border border-border bg-card p-8 text-center text-xs text-muted-foreground">
        正在读取任务…
      </div>

      <div v-else-if="inboxTasks.length === 0" class="rounded-xl border border-dashed border-border bg-card p-8 text-center">
        <Inbox class="mx-auto size-7 text-muted-foreground/60" />
        <p class="mt-2 text-sm font-medium">Inbox 为空</p>
        <p class="mt-1 text-xs text-muted-foreground">
          在上方输入任务名称并回车，即可收集还不需要安排时间的任务。
        </p>
      </div>

      <div v-else class="space-y-2">
        <TaskRow
          v-for="task in inboxTasks"
          :key="task.id"
          :task="task"
          :category="task.categoryId ? categoriesById.get(task.categoryId) ?? null : null"
          :topic="task.learningTopicId ? topicsById.get(task.learningTopicId) ?? null : null"
          :today="today"
          @open="openDetail(task)"
          @complete="handleComplete(task)"
        />
      </div>
    </section>

    <!-- 全部任务 -->
    <section v-else class="space-y-3">
      <div class="space-y-3 rounded-xl border border-border bg-card p-4">
        <div class="grid gap-2 md:grid-cols-[minmax(0,1.6fr)_repeat(3,minmax(0,1fr))]">
          <div class="relative">
            <Search class="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-muted-foreground" />
            <Input v-model="search" class="h-9 pl-9" placeholder="按任务名称搜索" />
          </div>
          <select
            v-model="statusFilter"
            class="h-9 w-full rounded-lg border border-input bg-card px-3 text-sm outline-none transition-colors focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/25"
          >
            <option v-for="option in TASK_STATUS_FILTER_OPTIONS" :key="option.value" :value="option.value">
              {{ option.label }}
            </option>
          </select>
          <select
            v-model="categoryFilter"
            class="h-9 w-full rounded-lg border border-input bg-card px-3 text-sm outline-none transition-colors focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/25"
          >
            <option value="all">全部分类</option>
            <option v-for="category in activeCategories" :key="category.id" :value="category.id">
              {{ category.name }}
            </option>
          </select>
          <select
            v-model="projectFilter"
            class="h-9 w-full rounded-lg border border-input bg-card px-3 text-sm outline-none transition-colors focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/25"
          >
            <option value="all">全部项目</option>
            <option v-for="project in projects" :key="project.id" :value="project.id">
              {{ project.status === "archived" ? `${project.name}（已归档）` : project.name }}
            </option>
          </select>
        </div>

        <div class="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
          <span>截止日期范围</span>
          <input
            v-model="dueFrom"
            type="date"
            class="h-8 rounded-lg border border-input bg-card px-2 text-xs outline-none focus-visible:border-ring"
          />
          <span>至</span>
          <input
            v-model="dueTo"
            type="date"
            class="h-8 rounded-lg border border-input bg-card px-2 text-xs outline-none focus-visible:border-ring"
          />
          <Button v-if="hasActiveFilter" variant="ghost" size="sm" class="ml-auto" @click="resetFilters">
            <FunnelX />
            清除筛选
          </Button>
        </div>

        <p class="text-xs text-muted-foreground">
          共 {{ filteredTasks.length }} 条任务<span v-if="hasActiveFilter">（已筛选）</span>。
          已完成与已取消的任务保留在历史中，可通过状态筛选查看。
        </p>
      </div>

      <div v-if="loading && !loaded" class="rounded-xl border border-border bg-card p-8 text-center text-xs text-muted-foreground">
        正在读取任务…
      </div>

      <div v-else-if="filteredTasks.length === 0" class="rounded-xl border border-dashed border-border bg-card p-8 text-center">
        <ListTodo class="mx-auto size-7 text-muted-foreground/60" />
        <p class="mt-2 text-sm font-medium">
          {{ tasks.length === 0 ? "还没有任务" : "没有符合筛选条件的任务" }}
        </p>
        <p class="mt-1 text-xs text-muted-foreground">
          {{ tasks.length === 0 ? "点击右上角“新建任务”开始记录。" : "调整关键词或筛选条件后再试。" }}
        </p>
        <Button v-if="tasks.length === 0" size="sm" class="mt-3" @click="openCreate">
          <Plus />
          新建任务
        </Button>
        <Button v-else variant="outline" size="sm" class="mt-3" @click="resetFilters">
          清除筛选
        </Button>
      </div>

      <div v-else class="space-y-2">
        <TaskRow
          v-for="task in filteredTasks"
          :key="task.id"
          :task="task"
          :category="task.categoryId ? categoriesById.get(task.categoryId) ?? null : null"
          :topic="task.learningTopicId ? topicsById.get(task.learningTopicId) ?? null : null"
          :today="today"
          @open="openDetail(task)"
          @complete="handleComplete(task)"
        />
      </div>
    </section>

    <TaskEditPanel
      v-model:open="editOpen"
      :task="editingTask"
      :recurrence-rule="editingRule"
      :categories="categories"
      :learning-topics="learningTopics"
      :projects="projects"
      :project-phases="projectPhases"
      :saving="saving"
      :error-message="saveError"
      @submit="handleSubmit"
    />

    <TaskDetailDrawer
      v-model:open="detailOpen"
      :task="selectedTask"
      :category="selectedCategory"
      :topic="selectedTopic"
      :project="selectedProject"
      :phase="selectedPhase"
      :recurrence-rule="selectedRule"
      :pending="actionPending"
      :error-message="actionError"
      @edit="selectedTask && openEdit(selectedTask)"
      @set-status="handleSetStatus"
      @delete="handleDelete"
      @toggle-recurrence="handleToggleRecurrence"
      @start-timer="startTimerFromTask"
    />
  </div>
</template>
