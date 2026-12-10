<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch, type Component } from "vue";
import { RouterLink, RouterView, useRoute } from "vue-router";
import {
  CalendarDays,
  ChartColumn,
  FolderKanban,
  GraduationCap,
  LayoutDashboard,
  PanelLeftClose,
  PanelLeftOpen,
  Settings,
  Sparkles,
} from "lucide-vue-next";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import { Separator } from "@/components/ui/separator";
import QuickInputPanel from "@/components/quickinput/QuickInputPanel.vue";
import TaskEditPanel from "@/components/tasks/TaskEditPanel.vue";
import TimerPanel from "@/components/timer/TimerPanel.vue";
import TimerStartDialog from "@/components/timer/TimerStartDialog.vue";
import TimerWidget from "@/components/timer/TimerWidget.vue";
import { useLocalToday } from "@/composables/useLocalToday";
import { toAppError } from "@/lib/errors";
import { categoryList, learningTopicList, projectList, projectPhaseList, recurrenceCreate, taskCreate } from "@/services/ipc";
import { useAppStore } from "@/stores/app";
import { useTimerStore } from "@/stores/timer";
import type {
  ActivityCategory,
  LearningTopic,
  Project,
  ProjectPhase,
  QuickParseResult,
  TaskPanelDraft,
  TaskPanelSubmit,
} from "@/types/ipc";

interface NavItem {
  name: string;
  label: string;
  path: string;
  icon: Component;
}

const navItems: NavItem[] = [
  { name: "dashboard", label: "首页", path: "/", icon: LayoutDashboard },
  { name: "schedule", label: "日程与任务", path: "/schedule", icon: CalendarDays },
  { name: "projects", label: "项目管理", path: "/projects", icon: FolderKanban },
  { name: "learning", label: "学习档案", path: "/learning", icon: GraduationCap },
  { name: "statistics", label: "时间统计", path: "/statistics", icon: ChartColumn },
  { name: "settings", label: "设置", path: "/settings", icon: Settings },
];

const appStore = useAppStore();
const timerStore = useTimerStore();
const route = useRoute();
const { today } = useLocalToday();

let unlistenTimer: UnlistenFn | undefined;
let unlistenReminders: UnlistenFn[] = [];

onMounted(async () => {
  timerStore.ensureTicker();
  await timerStore.refresh();
  try {
    // 计时命令在事务提交后发出事件；这里只负责同步显示，不把它当作唯一数据来源。
    unlistenTimer = await listen("timer-state-changed", () => {
      void timerStore.syncFromEvent();
    });
  } catch {
    // 事件监听不可用时，仍可在打开面板或切换页面时读取最新状态。
  }

  try {
    // T09：提醒创建、改期、取消或到期触发后，当前页面重新读取任务与首页汇总。
    unlistenReminders = [
      await listen("reminders-changed", () => appStore.notifyTasksChanged()),
      await listen("reminder-fired", () => appStore.notifyTasksChanged()),
      await listen<{ message: string }>("reminder-notify-failed", (event) => {
        showNotice(
          event.payload?.message ?? "提醒通知发送失败，请检查 Windows 通知与勿扰设置。",
        );
      }),
    ];
  } catch {
    // 事件不可用不影响提醒本身的持久化状态。
  }
});

onBeforeUnmount(() => {
  unlistenTimer?.();
  unlistenReminders.forEach((unlisten) => unlisten());
  unlistenReminders = [];
  timerStore.stopTicker();
});

// 顶栏日期与首页使用同一个本地日期来源，跨天或从托盘恢复时一起更新。
watch(
  today,
  (value) => {
    appStore.activeDate = value;
  },
  { immediate: true },
);

const pageTitle = computed(
  () => (route.meta.title as string | undefined) ?? "Personal Life Hub · 个人生活管理",
);
const pageDescription = computed(() => (route.meta.description as string | undefined) ?? "");

// ---------------------------------------------------------------------------
// T06 全局快速输入：解析只产出草稿，保存必须经过统一任务编辑面板。
// ---------------------------------------------------------------------------

const quickOpen = ref(false);
const editOpen = ref(false);
const draft = ref<TaskPanelDraft | null>(null);
const saving = ref(false);
const saveError = ref("");
const quickNotice = ref("");

const categories = ref<ActivityCategory[]>([]);
const learningTopics = ref<LearningTopic[]>([]);
const projects = ref<Project[]>([]);
const projectPhases = ref<ProjectPhase[]>([]);
let referencesLoaded = false;
let noticeTimer: ReturnType<typeof setTimeout> | undefined;

function toggleQuickInput() {
  if (!quickOpen.value) {
    timerStore.closePanel();
  }
  quickOpen.value = !quickOpen.value;
}

watch(
  () => timerStore.panelOpen,
  (open) => {
    if (open) {
      quickOpen.value = false;
    }
  },
);

function closeQuickInput() {
  quickOpen.value = false;
}

/** 分类与学习方向是编辑面板的下拉选项，首次打开时读取一次。 */
async function ensureReferences() {
  if (referencesLoaded) return;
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
  } catch (error) {
    // 读取失败不阻塞解析与保存：面板可先保存不带分类的任务，随后重试。
    saveError.value = `分类、学习方向与项目读取失败：${toAppError(error).message}`;
  }
}

function showNotice(message: string) {
  quickNotice.value = message;
  if (noticeTimer) clearTimeout(noticeTimer);
  noticeTimer = setTimeout(() => {
    quickNotice.value = "";
  }, 4000);
}

onBeforeUnmount(() => {
  if (noticeTimer) clearTimeout(noticeTimer);
});

function handleQuickConfirm(result: QuickParseResult) {
  draft.value = {
    rawText: result.rawText,
    title: result.title ?? "",
    scheduleDate: result.date,
    scheduleTime: result.startTime,
    durationMinutes: result.durationMinutes,
  };
  quickOpen.value = false;
  saveError.value = "";
  editOpen.value = true;
  // 每次带入面板前重新读取引用数据，避免刚创建的项目/方向在下拉中缺失。
  referencesLoaded = false;
  void ensureReferences();
}

function handleScheduleImported(count: number) {
  quickOpen.value = false;
  showNotice(`已导入 ${count} 项日程，正在刷新首页与日程页。`);
  appStore.notifyTasksChanged();
}

async function handleQuickSubmit(payload: TaskPanelSubmit) {
  saving.value = true;
  saveError.value = "";

  try {
    let title = "";
    if (payload.kind === "create-task") {
      title = (await taskCreate(payload.taskInput)).title;
    } else if (payload.kind === "create-recurrence") {
      title = (await recurrenceCreate(payload.recurrenceInput)).title;
    } else {
      return;
    }

    editOpen.value = false;
    showNotice(`已保存「${title}」，正在刷新当前页面数据。`);
    // 顶栏入口独立于页面，保存后通知当前页面重新读取任务与当天汇总。
    appStore.notifyTasksChanged();
  } catch (error) {
    // 保存失败保持面板打开，用户可直接修正字段后重试。
    saveError.value = toAppError(error).message;
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <div class="flex h-full bg-background">
    <aside
      class="flex shrink-0 flex-col border-r border-border bg-card transition-[width] duration-200"
      :class="appStore.sidebarCollapsed ? 'w-[72px]' : 'w-[220px]'"
    >
      <div class="flex h-14 items-center gap-2.5 px-4">
        <span class="flex size-8 shrink-0 items-center justify-center rounded-lg bg-primary text-sm font-bold text-primary-foreground">
          P
        </span>
        <div v-if="!appStore.sidebarCollapsed" class="min-w-0">
          <p class="text-sm font-semibold leading-snug">
            Personal Life Hub
            <span class="text-muted-foreground">· 个人生活管理</span>
          </p>
        </div>
      </div>

      <Separator />

      <nav class="flex flex-1 flex-col gap-1 p-2">
        <RouterLink
          v-for="item in navItems"
          :key="item.name"
          :to="item.path"
          :title="appStore.sidebarCollapsed ? item.label : undefined"
          class="flex h-10 items-center gap-3 rounded-lg px-3 text-sm transition-colors"
          :class="
            route.name === item.name
              ? 'bg-accent font-medium text-primary'
              : 'text-muted-foreground hover:bg-muted hover:text-foreground'
          "
        >
          <component :is="item.icon" class="size-4 shrink-0" />
          <span v-if="!appStore.sidebarCollapsed" class="truncate">{{ item.label }}</span>
        </RouterLink>
      </nav>

      <div class="p-3">
        <Badge v-if="!appStore.sidebarCollapsed" variant="outline" class="w-full justify-center">
          MVP · T10
        </Badge>
      </div>
    </aside>

    <div class="flex min-w-0 flex-1 flex-col">
      <header class="relative flex h-14 shrink-0 items-center gap-3 border-b border-border bg-card px-4">
        <Button
          variant="ghost"
          size="icon"
          :title="appStore.sidebarCollapsed ? '展开导航' : '收起导航'"
          @click="appStore.toggleSidebar"
        >
          <PanelLeftOpen v-if="appStore.sidebarCollapsed" />
          <PanelLeftClose v-else />
        </Button>

        <div class="min-w-0">
          <h1 class="truncate text-sm font-semibold">{{ pageTitle }}</h1>
          <p class="truncate text-xs text-muted-foreground">{{ pageDescription }}</p>
        </div>

        <div class="ml-auto flex items-center gap-2">
          <span
            v-if="quickNotice"
            class="hidden max-w-[240px] truncate text-xs text-success md:inline"
            :title="quickNotice"
          >
            {{ quickNotice }}
          </span>
          <span class="hidden text-xs text-muted-foreground sm:inline">{{ appStore.activeDateLabel }}</span>
          <Button
            variant="outline"
            size="sm"
            :class="quickOpen ? 'border-primary text-primary' : ''"
            title="本地规则快速输入"
            @click="toggleQuickInput"
          >
            <Sparkles />
            快速输入
          </Button>
          <TimerWidget />
        </div>

        <QuickInputPanel
          v-if="quickOpen"
          class="absolute right-4 top-[calc(100%+6px)] z-30"
          @close="closeQuickInput"
          @confirm="handleQuickConfirm"
          @imported="handleScheduleImported"
        />

        <div
          v-if="timerStore.panelOpen"
          class="fixed inset-0 z-20"
          @click="timerStore.closePanel()"
        />
        <TimerPanel
          v-if="timerStore.panelOpen"
          class="absolute right-4 top-[calc(100%+6px)] z-30"
        />
      </header>

      <main class="min-h-0 flex-1 overflow-y-auto p-5">
        <RouterView />
      </main>
    </div>

    <TaskEditPanel
      v-model:open="editOpen"
      :task="null"
      :recurrence-rule="null"
      :draft="draft"
      :categories="categories"
      :learning-topics="learningTopics"
      :projects="projects"
      :project-phases="projectPhases"
      :saving="saving"
      :error-message="saveError"
      @submit="handleQuickSubmit"
    />

    <TimerStartDialog />
  </div>
</template>
