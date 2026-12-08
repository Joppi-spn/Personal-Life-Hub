<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import {
  BellRing,
  CalendarClock,
  CalendarDays,
  CheckCircle2,
  ChevronRight,
  Clock3,
  Inbox,
  ListTodo,
  PlayCircle,
  RefreshCw,
  Timer,
  TrendingUp,
  XCircle,
} from "lucide-vue-next";
import { Button } from "@/components/ui/button";
import ScheduleTimeline from "@/components/agenda/ScheduleTimeline.vue";
import TaskDetailDrawer from "@/components/tasks/TaskDetailDrawer.vue";
import TaskEditPanel from "@/components/tasks/TaskEditPanel.vue";
import TaskRow from "@/components/tasks/TaskRow.vue";
import { useAgenda } from "@/composables/useAgenda";
import { useLocalToday } from "@/composables/useLocalToday";
import { todayKey } from "@/lib/clock";
import { toAppError } from "@/lib/errors";
import { formatElapsed, timerStatusLabel } from "@/lib/timer";
import {
  formatDateLabel,
  formatDateTime,
  formatDueDate,
  formatMinutes,
  formatTimeRange,
  isOverdue,
  taskStatusMeta,
} from "@/lib/task";
import { taskGet } from "@/services/ipc";
import { useAppStore } from "@/stores/app";
import { useTimerStore } from "@/stores/timer";
import type {
  DashboardReminder,
  Task,
  TaskPanelSubmit,
  TaskStatus,
} from "@/types/ipc";

const { today, tick } = useLocalToday();
const agenda = useAgenda(todayKey());
const appStore = useAppStore();
const timerStore = useTimerStore();

const referenceError = ref("");
const notice = ref("");

onMounted(async () => {
  try {
    await agenda.loadReferences();
  } catch (error) {
    referenceError.value = toAppError(error).message;
  }
  await agenda.load(today.value);
});

// 窗口恢复、从托盘回来或跨过午夜：重新读取当天汇总。
watch(tick, () => {
  void agenda.load(today.value);
});

// 顶栏快速输入等跨页面写操作完成后，按新的数据重新读取当天汇总。
watch(
  () => appStore.taskRevision,
  () => {
    void agenda.load(today.value);
  },
);

// 计时状态变化后重新读取实际投入与当前活动。
watch(
  () => timerStore.revision,
  () => {
    void agenda.load(today.value);
  },
);

const allAgendaTasks = computed(() => {
  const map = new Map<string, Task>();
  for (const task of [...agenda.timeline.value, ...agenda.todayItems.value, ...agenda.upcomingDue.value]) {
    map.set(task.id, task);
  }
  if (agenda.nextStep.value) {
    map.set(agenda.nextStep.value.id, agenda.nextStep.value);
  }
  return [...map.values()];
});

const statusChip = computed(() =>
  agenda.nextStep.value
    ? taskStatusMeta(agenda.nextStep.value, today.value)
    : { label: "", className: "" },
);

// ---------------------------------------------------------------------------
// 任务详情与编辑（复用 T03 的抽屉与面板）
// ---------------------------------------------------------------------------

const detailOpen = ref(false);
const detailTask = ref<Task | null>(null);
const actionPending = ref(false);
const actionError = ref("");

const editOpen = ref(false);
const editingTask = ref<Task | null>(null);
const saving = ref(false);
const saveError = ref("");

const detailCategory = computed(() => {
  const id = detailTask.value?.categoryId;
  return id ? agenda.categoriesById.value.get(id) ?? null : null;
});
const detailTopic = computed(() => {
  const id = detailTask.value?.learningTopicId;
  return id ? agenda.topicsById.value.get(id) ?? null : null;
});
const detailProject = computed(() => {
  const id = detailTask.value?.projectId;
  return id ? agenda.projectsById.value.get(id) ?? null : null;
});
const detailPhase = computed(() => {
  const id = detailTask.value?.projectPhaseId;
  return id ? agenda.phasesById.value.get(id) ?? null : null;
});
const detailRule = computed(() => {
  const id = detailTask.value?.recurrenceRuleId;
  return id ? agenda.rulesById.value.get(id) ?? null : null;
});
const editingRule = computed(() => {
  const id = editingTask.value?.recurrenceRuleId;
  return id ? agenda.rulesById.value.get(id) ?? null : null;
});

function openTask(task: Task) {
  detailTask.value = task;
  actionError.value = "";
  detailOpen.value = true;
}

async function openReminder(reminder: DashboardReminder) {
  actionError.value = "";
  try {
    const task = await taskGet(reminder.taskId);
    openTask(task);
  } catch (error) {
    actionError.value = toAppError(error).message;
  }
}

function openEdit() {
  editingTask.value = detailTask.value;
  saveError.value = "";
  notice.value = "";
  detailOpen.value = false;
  editOpen.value = true;
}

function startTimerFromTask() {
  const task = detailTask.value;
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

function handleActionError(error: unknown) {
  actionError.value = toAppError(error).message;
}

async function handleComplete(task: Task) {
  actionError.value = "";
  notice.value = "";
  try {
    await agenda.setStatus(task.id, "completed");
    notice.value = `已完成「${task.title}」。`;
  } catch (error) {
    handleActionError(error);
  }
}

async function handleSetStatus(status: TaskStatus) {
  const task = detailTask.value;
  if (!task) return;

  actionPending.value = true;
  actionError.value = "";
  notice.value = "";
  try {
    detailTask.value = await agenda.setStatus(task.id, status);
    notice.value = "任务状态已更新，首页相关区域已同步。";
  } catch (error) {
    handleActionError(error);
  } finally {
    actionPending.value = false;
  }
}

async function handleDelete() {
  const task = detailTask.value;
  if (!task) return;

  actionPending.value = true;
  actionError.value = "";
  try {
    await agenda.deleteTask(task.id);
    detailOpen.value = false;
    detailTask.value = null;
    notice.value = `已删除「${task.title}」。`;
  } catch (error) {
    handleActionError(error);
  } finally {
    actionPending.value = false;
  }
}

async function handleToggleRecurrence(isActive: boolean) {
  const rule = detailRule.value;
  if (!rule) return;

  actionPending.value = true;
  actionError.value = "";
  try {
    await agenda.setRecurrenceActive(rule.id, isActive);
    notice.value = isActive
      ? "重复规则已启用：查询未来日期时将按规则生成缺失实例。"
      : "重复规则已停用：已生成的实例保持不变，不再生成新实例。";
  } catch (error) {
    handleActionError(error);
  } finally {
    actionPending.value = false;
  }
}

async function handleSubmit(payload: TaskPanelSubmit) {
  saving.value = true;
  saveError.value = "";
  notice.value = "";

  try {
    let savedTask: Task | null = null;

    switch (payload.kind) {
      case "create-task":
        savedTask = await agenda.createTask(payload.taskInput);
        break;
      case "update-task":
        savedTask = await agenda.updateTask(payload.taskId, payload.taskInput);
        break;
      case "create-recurrence": {
        const input = payload.recurrenceInput;
        const rule = await agenda.createRecurrence(input);
        savedTask =
          allAgendaTasks.value.find(
            (task) =>
              task.recurrenceRuleId === rule.id && task.occurrenceDate === input.startDate,
          ) ?? null;
        notice.value = savedTask
          ? "重复规则已创建，已生成开始日期的实例。"
          : "重复规则已创建；对应日期的实例会在查询该日期时生成。";
        break;
      }
      case "update-recurrence":
        await agenda.updateRecurrence(payload.recurrenceId, payload.recurrenceInput);
        notice.value =
          "重复规则已更新：已生成的实例保留原内容，未来生成的实例使用新设置。";
        break;
    }

    editOpen.value = false;
    if (savedTask) {
      openTask(savedTask);
    } else if (editingTask.value) {
      const current = allAgendaTasks.value.find((task) => task.id === editingTask.value?.id);
      openTask(current ?? editingTask.value);
    }
  } catch (error) {
    saveError.value = toAppError(error).message;
  } finally {
    saving.value = false;
  }
}

// ---------------------------------------------------------------------------
// 展示辅助
// ---------------------------------------------------------------------------

function upcomingStatus(task: Task) {
  return taskStatusMeta(task, today.value);
}

const refreshLabel = computed(() => (agenda.loading.value ? "刷新中…" : "刷新"));
</script>

<template>
  <div class="mx-auto max-w-6xl space-y-4">
    <!-- 顶部日期与今日概要 -->
    <section class="rounded-xl border border-border bg-card p-5">
      <div class="flex flex-wrap items-start justify-between gap-3">
        <div class="min-w-0">
          <p class="text-xs font-medium text-muted-foreground">今日概览</p>
          <h2 class="mt-1 text-xl font-semibold">{{ formatDateLabel(today) }}</h2>
          <p class="mt-1 text-xs text-muted-foreground">
            打开应用先看清今天几点有安排、有哪些待办，以及下一项计划。
          </p>
        </div>
        <div class="flex flex-wrap items-center gap-2">
          <span class="rounded-full bg-muted px-3 py-1 text-xs text-muted-foreground">
            完成 {{ agenda.completedToday.value }} 项
          </span>
          <span class="rounded-full bg-secondary px-3 py-1 text-xs text-accent-foreground">
            计划 {{ formatMinutes(agenda.plannedMinutes.value) }}
          </span>
          <Button variant="outline" size="sm" :disabled="agenda.loading.value" @click="agenda.load(today)">
            <RefreshCw :class="agenda.loading.value ? 'animate-spin' : ''" />
            {{ refreshLabel }}
          </Button>
        </div>
      </div>
    </section>

    <p
      v-if="agenda.loadError.value"
      class="flex items-center gap-1.5 rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      <XCircle class="size-3.5" />
      读取今日汇总失败：{{ agenda.loadError.value }}
      <button type="button" class="ml-auto underline" @click="agenda.load(today)">重试</button>
    </p>

    <p
      v-if="referenceError"
      class="flex items-center gap-1.5 rounded-lg border border-warning/40 bg-warning/10 px-3 py-2 text-xs"
    >
      <XCircle class="size-3.5" />
      分类与重复规则读取失败：{{ referenceError }}（时间轴与待办仍可查看）
    </p>

    <p
      v-if="actionError && !detailOpen"
      class="flex items-center gap-1.5 rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      <XCircle class="size-3.5" />
      {{ actionError }}
    </p>

    <p
      v-if="notice"
      class="flex items-center gap-1.5 rounded-lg border border-success/30 bg-success/10 px-3 py-2 text-xs text-success"
    >
      <CheckCircle2 class="size-3.5" />
      {{ notice }}
      <button type="button" class="ml-auto underline" @click="notice = ''">关闭</button>
    </p>

    <div class="grid gap-4 xl:grid-cols-[minmax(0,1.7fr)_minmax(0,1fr)]">
      <!-- 左：今日安排优先 -->
      <div class="space-y-4">
        <section class="rounded-xl border border-border bg-card">
          <header class="flex flex-wrap items-center justify-between gap-2 border-b border-border px-4 py-3">
            <div class="flex items-center gap-2">
              <CalendarClock class="size-4 text-primary" />
              <h3 class="text-sm font-semibold">今日时间轴</h3>
            </div>
            <span class="text-xs text-muted-foreground">按计划开始时间排列 · 预计时长</span>
          </header>

          <div class="p-4">
            <div
              v-if="agenda.loading.value && !agenda.loaded.value"
              class="rounded-lg border border-dashed border-border p-8 text-center text-xs text-muted-foreground"
            >
              正在读取今日安排…
            </div>

            <div
              v-else-if="agenda.timeline.value.length === 0"
              class="rounded-lg border border-dashed border-border p-8 text-center"
            >
              <CalendarClock class="mx-auto size-7 text-muted-foreground/60" />
              <p class="mt-2 text-sm font-medium">今天还没有安排时间块</p>
              <p class="mt-1 text-xs text-muted-foreground">
                只有同时填写执行日期、开始时间和预计时长的任务才会进入时间轴；空闲时段保持为空。
              </p>
            </div>

            <ScheduleTimeline
              v-else
              :tasks="agenda.timeline.value"
              :categories-by-id="agenda.categoriesById.value"
              :topics-by-id="agenda.topicsById.value"
              :today="today"
              @open="openTask"
              @complete="handleComplete"
            />

            <p class="mt-3 text-xs text-muted-foreground">
              以上为预计安排，不代表实际投入；实际投入只统计已确认的计时片段。
            </p>
          </div>
        </section>

        <section class="rounded-xl border border-border bg-card">
          <header class="flex items-center justify-between gap-2 border-b border-border px-4 py-3">
            <div class="flex items-center gap-2">
              <ListTodo class="size-4 text-primary" />
              <h3 class="text-sm font-semibold">今日待办</h3>
            </div>
            <span class="text-xs text-muted-foreground">当天截止与当天重复实例</span>
          </header>

          <div class="space-y-2 p-4">
            <div
              v-if="agenda.todayItems.value.length === 0"
              class="rounded-lg border border-dashed border-border p-6 text-center"
            >
              <Inbox class="mx-auto size-6 text-muted-foreground/60" />
              <p class="mt-2 text-xs text-muted-foreground">
                今天没有额外待办。截止日期任务不会伪装成时间块。
              </p>
            </div>

            <TaskRow
              v-for="task in agenda.todayItems.value"
              :key="task.id"
              :task="task"
              :category="task.categoryId ? agenda.categoriesById.value.get(task.categoryId) ?? null : null"
              :topic="task.learningTopicId ? agenda.topicsById.value.get(task.learningTopicId) ?? null : null"
              :today="today"
              @open="openTask(task)"
              @complete="handleComplete(task)"
            />
          </div>
        </section>
      </div>

      <!-- 右：当前活动 / 下一步 / 近期提醒 -->
      <div class="space-y-4">
        <section class="rounded-xl border border-border bg-card p-4">
          <header class="flex items-center justify-between gap-2">
            <div class="flex items-center gap-2">
              <Timer class="size-4 text-primary" />
              <h3 class="text-sm font-semibold">当前活动</h3>
            </div>
            <span
              v-if="timerStore.activeSession"
              class="font-mono text-xs tabular-nums text-primary"
            >
              {{ formatElapsed(timerStore.activeElapsedSeconds) }}
            </span>
          </header>

          <div v-if="timerStore.activeSession" class="mt-3 space-y-2">
            <p class="flex items-center gap-1.5 text-sm font-medium">
              <PlayCircle class="size-4 text-primary" />
              <span class="min-w-0 truncate">{{ timerStore.activeSession.session.title }}</span>
            </p>
            <p class="text-xs text-muted-foreground">
              {{ timerStatusLabel(timerStore.activeSession.session.status) }} · 开始于
              {{ formatDateTime(timerStore.activeSession.session.startedAt) }}
            </p>
            <p
              v-if="timerStore.activeSession.session.categoryId"
              class="text-xs text-muted-foreground"
            >
              分类：{{ timerStore.categoriesById.get(timerStore.activeSession.session.categoryId)?.name ?? "分类已失效" }}
            </p>
            <Button size="sm" variant="outline" @click="timerStore.togglePanel()">
              打开计时器面板
            </Button>
          </div>

          <div
            v-else-if="timerStore.reviewCount > 0"
            class="mt-3 rounded-lg border border-warning/40 bg-warning/10 p-3"
          >
            <p class="text-xs font-medium">有 {{ timerStore.reviewCount }} 条计时记录待核对</p>
            <p class="mt-1 text-xs text-muted-foreground">
              异常中断前的临时片段在核对前不计入正式统计。
            </p>
            <Button size="sm" variant="outline" class="mt-2" @click="timerStore.openPanel()">
              去核对
            </Button>
          </div>

          <div
            v-else-if="timerStore.pausedCount > 0"
            class="mt-3 rounded-lg border border-border p-3"
          >
            <p class="text-xs font-medium">有 {{ timerStore.pausedCount }} 个暂停中的活动</p>
            <p class="mt-1 text-xs text-muted-foreground">暂停中的活动不会自动恢复，也不会自动切换。</p>
            <Button size="sm" variant="outline" class="mt-2" @click="timerStore.openPanel()">
              查看并恢复
            </Button>
          </div>

          <div v-else class="mt-3 rounded-lg border border-dashed border-border p-4 text-center">
            <Clock3 class="mx-auto size-5 text-muted-foreground/60" />
            <p class="mt-1.5 text-xs font-medium">暂无正在进行的活动</p>
            <p class="mt-1 text-xs text-muted-foreground">
              开始计时后，这里会显示当前活动与实时投入。
            </p>
            <Button size="sm" class="mt-2" @click="timerStore.openStart()">开始新活动</Button>
          </div>
        </section>

        <section class="rounded-xl border border-border bg-card p-4">
          <header class="flex items-center justify-between gap-2">
            <div class="flex items-center gap-2">
              <ChevronRight class="size-4 text-primary" />
              <h3 class="text-sm font-semibold">下一步</h3>
            </div>
            <span v-if="agenda.nextStep.value" class="text-xs" :class="statusChip.className">
              {{ statusChip.label }}
            </span>
          </header>

          <button
            v-if="agenda.nextStep.value"
            type="button"
            class="mt-3 w-full rounded-lg border border-border bg-muted/30 p-3 text-left transition-colors hover:border-primary/40 hover:bg-accent/40"
            @click="openTask(agenda.nextStep.value)"
          >
            <p class="text-sm font-medium">{{ agenda.nextStep.value.title }}</p>
            <p class="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
              <span v-if="agenda.nextStep.value.scheduledStartAt && agenda.nextStep.value.estimatedDurationMinutes">
                <Clock3 class="mr-1 inline size-3" />
                {{ formatTimeRange(agenda.nextStep.value.scheduledStartAt, agenda.nextStep.value.estimatedDurationMinutes) }}
              </span>
              <span v-if="agenda.nextStep.value.dueDate">
                <CalendarDays class="mr-1 inline size-3" />
                截止 {{ formatDueDate(agenda.nextStep.value.dueDate) }}
              </span>
            </p>
            <p class="mt-2 text-xs text-primary">点击打开任务详情，不会自动开始计时。</p>
          </button>

          <div v-else class="mt-3 rounded-lg border border-dashed border-border p-4 text-center">
            <p class="text-xs font-medium">今天没有可执行的计划</p>
            <p class="mt-1 text-xs text-muted-foreground">
              添加时间块或截止日期任务后，这里会显示最近的一项。
            </p>
          </div>
        </section>

        <section class="rounded-xl border border-border bg-card p-4">
          <header class="flex items-center gap-2">
            <BellRing class="size-4 text-primary" />
            <h3 class="text-sm font-semibold">近期提醒</h3>
          </header>

          <div v-if="agenda.reminders.value.length > 0" class="mt-3 space-y-1.5">
            <button
              v-for="reminder in agenda.reminders.value"
              :key="reminder.id"
              type="button"
              class="flex w-full items-center justify-between gap-2 rounded-lg border border-border px-3 py-2 text-left text-xs transition-colors hover:border-primary/40 hover:bg-accent/30"
              @click="openReminder(reminder)"
            >
              <span class="min-w-0">
                <span class="block truncate font-medium">{{ reminder.taskTitle }}</span>
                <span class="text-muted-foreground">{{ formatDateTime(reminder.remindAt) }}</span>
              </span>
              <ChevronRight class="size-3.5 shrink-0 text-muted-foreground" />
            </button>
          </div>

          <div v-else class="mt-3 rounded-lg border border-dashed border-border p-4 text-center">
            <p class="text-xs font-medium">暂无待触发提醒</p>
            <p class="mt-1 text-xs text-muted-foreground">
              在任务编辑面板或详情中设置提醒；应用驻留托盘期间会按时通知。
            </p>
          </div>
        </section>
      </div>
    </div>

    <!-- 底部：近期待办与时间投入 -->
    <div class="grid gap-4 md:grid-cols-2">
      <section class="rounded-xl border border-border bg-card">
        <header class="flex items-center justify-between gap-2 border-b border-border px-4 py-3">
          <div class="flex items-center gap-2">
            <CalendarDays class="size-4 text-primary" />
            <h3 class="text-sm font-semibold">近期待办</h3>
          </div>
          <span class="text-xs text-muted-foreground">有截止日期的未完成任务</span>
        </header>

        <div class="space-y-1.5 p-4">
          <div
            v-if="agenda.upcomingDue.value.length === 0"
            class="rounded-lg border border-dashed border-border p-6 text-center"
          >
            <p class="text-xs font-medium">没有待处理的截止日期任务</p>
            <p class="mt-1 text-xs text-muted-foreground">
              在任务中填写截止日期后会出现在这里，不会进入时间轴。
            </p>
          </div>

          <button
            v-for="task in agenda.upcomingDue.value"
            :key="task.id"
            type="button"
            class="flex w-full items-center justify-between gap-3 rounded-lg border border-border px-3 py-2 text-left transition-colors hover:border-primary/40 hover:bg-accent/30"
            @click="openTask(task)"
          >
            <span class="min-w-0">
              <span class="block truncate text-sm">{{ task.title }}</span>
              <span
                class="text-xs"
                :class="isOverdue(task, today) ? 'font-medium text-destructive' : 'text-muted-foreground'"
              >
                截止 {{ task.dueDate ? formatDueDate(task.dueDate) : "—" }}
                <span v-if="isOverdue(task, today)">（已延期）</span>
              </span>
            </span>
            <span class="flex shrink-0 items-center gap-1.5">
              <span class="rounded-full px-2 py-0.5 text-xs" :class="upcomingStatus(task).className">
                {{ upcomingStatus(task).label }}
              </span>
              <ChevronRight class="size-3.5 text-muted-foreground" />
            </span>
          </button>
        </div>
      </section>

      <section class="rounded-xl border border-border bg-card p-4">
        <header class="flex items-center gap-2">
          <TrendingUp class="size-4 text-primary" />
          <h3 class="text-sm font-semibold">时间投入摘要</h3>
        </header>

        <div class="mt-4 rounded-xl bg-secondary/60 p-4">
          <p class="text-xs text-muted-foreground">今天已确认的实际投入</p>
          <p class="mt-1 text-2xl font-semibold text-accent-foreground">
            {{ formatMinutes(agenda.actualFocusMinutes.value) }}
          </p>
          <p class="mt-2 text-xs text-muted-foreground">
            只统计已确认的专注计时片段，不含暂停与待核对记录，也不使用预计时长。
          </p>
        </div>

        <div class="mt-3 flex items-center justify-between rounded-lg border border-dashed border-border px-3 py-2 text-xs text-muted-foreground">
          <span>日 / 周 / 月趋势与分类分布</span>
          <RouterLink to="/statistics" class="text-primary hover:underline">
            打开时间统计
          </RouterLink>
        </div>
      </section>
    </div>

    <TaskDetailDrawer
      v-model:open="detailOpen"
      :task="detailTask"
      :category="detailCategory"
      :topic="detailTopic"
      :project="detailProject"
      :phase="detailPhase"
      :recurrence-rule="detailRule"
      :pending="actionPending"
      :error-message="actionError"
      @edit="openEdit"
      @set-status="handleSetStatus"
      @delete="handleDelete"
      @toggle-recurrence="handleToggleRecurrence"
      @start-timer="startTimerFromTask"
    />

    <TaskEditPanel
      v-model:open="editOpen"
      :task="editingTask"
      :recurrence-rule="editingRule"
      :categories="agenda.categories.value"
      :learning-topics="agenda.learningTopics.value"
      :projects="agenda.projects.value"
      :project-phases="agenda.projectPhases.value"
      :saving="saving"
      :error-message="saveError"
      @submit="handleSubmit"
    />
  </div>
</template>
