<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import {
  CheckCircle2,
  GraduationCap,
  History,
  Pencil,
  Plus,
  RefreshCw,
  Timer,
  XCircle,
} from "lucide-vue-next";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import LearningGoalItem from "@/components/learning/LearningGoalItem.vue";
import LearningTopicCard from "@/components/learning/LearningTopicCard.vue";
import { useLearning } from "@/composables/useLearning";
import { toAppError } from "@/lib/errors";
import { formatDueDate, formatMinutes, formatTimestamp, taskStatusMeta, toLocalDateKey } from "@/lib/task";
import { useTimerStore } from "@/stores/timer";
import type {
  LearningGoal,
  LearningGoalStatus,
  LearningMilestone,
  LearningMilestoneStatus,
  LearningTopic,
} from "@/types/ipc";

const {
  topics,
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
} = useLearning();

const timerStore = useTimerStore();

const today = toLocalDateKey();
const filter = ref<"active" | "archived">("active");
const selectedId = ref<string | null>(null);
const pending = ref(false);

const creating = ref(false);
const createName = ref("");
const createError = ref("");
const createSaving = ref(false);

const editingTopic = ref(false);
const editTopicName = ref("");
const archiveConfirm = ref(false);

const goalFormOpen = ref(false);
const goalTitle = ref("");
const goalDescription = ref("");
const goalStartDate = ref("");
const goalTargetDate = ref("");
const goalError = ref("");

const filteredTopics = computed(() =>
  topics.value.filter((topic) => (filter.value === "archived" ? topic.isArchived : !topic.isArchived)),
);

const selectedTopic = computed(() =>
  selectedId.value ? topicsById.value.get(selectedId.value) ?? null : null,
);

const selectedGoals = computed(() =>
  selectedTopic.value ? goalsByTopic.value.get(selectedTopic.value.id) ?? [] : [],
);

const selectedTasks = computed(() =>
  selectedTopic.value ? tasksByTopic.value.get(selectedTopic.value.id) ?? [] : [],
);

const selectedHistory = computed(() =>
  selectedTopic.value ? historyByTopic.value.get(selectedTopic.value.id) ?? [] : [],
);

const openTaskCount = computed(
  () =>
    selectedTasks.value.filter(
      (task) => task.status !== "completed" && task.status !== "cancelled",
    ).length,
);

function selectTopic(topic: LearningTopic) {
  selectedId.value = topic.id;
}

function resetDetailState(topic: LearningTopic | null) {
  editingTopic.value = false;
  archiveConfirm.value = false;
  goalFormOpen.value = false;
  goalError.value = "";
  editTopicName.value = topic?.name ?? "";
}

watch(
  () => selectedTopic.value?.id,
  () => resetDetailState(selectedTopic.value),
);

onMounted(async () => {
  await load();
  void timerStore.loadTotals();
  const first =
    topics.value.find((topic) => !topic.isArchived) ?? topics.value[0] ?? null;
  if (!selectedId.value || !topicsById.value.has(selectedId.value)) {
    selectedId.value = first?.id ?? null;
    resetDetailState(first);
  }
});

// 计时状态变化后刷新学习方向累计投入。
watch(
  () => timerStore.revision,
  () => {
    void timerStore.loadTotals();
  },
);

function startCreate() {
  creating.value = true;
  createName.value = "";
  createError.value = "";
  filter.value = "active";
}

async function submitCreate() {
  const name = createName.value.trim();
  if (!name) {
    createError.value = "学习方向名称不能为空";
    return;
  }

  createSaving.value = true;
  createError.value = "";
  try {
    const topic = await createTopic(name);
    creating.value = false;
    selectedId.value = topic.id;
    resetDetailState(topic);
  } catch (error) {
    createError.value = toAppError(error).message;
  } finally {
    createSaving.value = false;
  }
}

async function submitTopicName() {
  const topic = selectedTopic.value;
  if (!topic) return;
  const name = editTopicName.value.trim();
  if (!name) return;

  pending.value = true;
  try {
    await updateTopic(topic.id, name);
    editingTopic.value = false;
  } catch {
    // 错误信息由 composable 统一保存。
  } finally {
    pending.value = false;
  }
}

async function submitArchive() {
  const topic = selectedTopic.value;
  if (!topic) return;

  pending.value = true;
  try {
    await archiveTopic(topic.id);
    archiveConfirm.value = false;
    filter.value = "archived";
  } catch {
    // 错误信息由 composable 统一保存。
  } finally {
    pending.value = false;
  }
}

function openGoalForm() {
  goalFormOpen.value = true;
  goalTitle.value = "";
  goalDescription.value = "";
  goalStartDate.value = "";
  goalTargetDate.value = "";
  goalError.value = "";
}

async function submitGoal() {
  const topic = selectedTopic.value;
  const title = goalTitle.value.trim();
  if (!topic) return;
  if (!title) {
    goalError.value = "学习目标标题不能为空";
    return;
  }

  pending.value = true;
  goalError.value = "";
  try {
    await createGoal({
      learningTopicId: topic.id,
      title,
      description: goalDescription.value.trim() ? goalDescription.value.trim() : null,
      startDate: goalStartDate.value || null,
      targetDate: goalTargetDate.value || null,
    });
    goalFormOpen.value = false;
  } catch (error) {
    goalError.value = toAppError(error).message;
  } finally {
    pending.value = false;
  }
}

async function handleGoalUpdate(
  goal: LearningGoal,
  changes: {
    title?: string;
    description?: string | null;
    startDate?: string | null;
    targetDate?: string | null;
    status?: LearningGoalStatus;
  },
) {
  pending.value = true;
  try {
    await updateGoal(goal, changes);
  } catch {
    // 错误信息由 composable 统一保存。
  } finally {
    pending.value = false;
  }
}

async function handleGoalArchive(goal: LearningGoal) {
  pending.value = true;
  try {
    await archiveGoal(goal);
  } catch {
    // 错误信息由 composable 统一保存。
  } finally {
    pending.value = false;
  }
}

async function handleCreateMilestone(goalId: string, title: string) {
  pending.value = true;
  try {
    await createMilestone(goalId, title);
  } catch {
    // 错误信息由 composable 统一保存。
  } finally {
    pending.value = false;
  }
}

async function handleUpdateMilestone(
  milestone: LearningMilestone,
  changes: { title?: string; status?: LearningMilestoneStatus },
) {
  pending.value = true;
  try {
    await updateMilestone(milestone, changes);
  } catch {
    // 错误信息由 composable 统一保存。
  } finally {
    pending.value = false;
  }
}

async function handleDeleteMilestone(milestone: LearningMilestone) {
  pending.value = true;
  try {
    await deleteMilestone(milestone);
  } catch {
    // 错误信息由 composable 统一保存。
  } finally {
    pending.value = false;
  }
}
</script>

<template>
  <div class="mx-auto max-w-6xl space-y-4">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div class="inline-flex gap-1 rounded-xl border border-border bg-card p-1">
        <button
          type="button"
          class="rounded-lg px-3 py-1.5 text-sm transition-colors"
          :class="
            filter === 'active'
              ? 'bg-primary font-medium text-primary-foreground'
              : 'text-muted-foreground hover:bg-muted hover:text-foreground'
          "
          @click="filter = 'active'"
        >
          活跃方向
        </button>
        <button
          type="button"
          class="rounded-lg px-3 py-1.5 text-sm transition-colors"
          :class="
            filter === 'archived'
              ? 'bg-primary font-medium text-primary-foreground'
              : 'text-muted-foreground hover:bg-muted hover:text-foreground'
          "
          @click="filter = 'archived'"
        >
          已归档
        </button>
      </div>

      <div class="flex items-center gap-2">
        <Button variant="outline" size="sm" :disabled="loading" @click="load">
          <RefreshCw :class="loading ? 'animate-spin' : ''" />
          刷新
        </Button>
        <Button @click="startCreate">
          <Plus />
          新建学习方向
        </Button>
      </div>
    </div>

    <p
      v-if="loadError"
      class="flex items-center gap-1.5 rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      <XCircle class="size-3.5" />
      读取学习档案失败：{{ loadError }}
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
      <h2 class="text-sm font-semibold">新建学习方向</h2>
      <p class="mt-1 text-xs text-muted-foreground">
        例如英语、Java、计算机网络。学习目标与里程碑由你自行定义，软件只负责记录与展示。
      </p>
      <div class="mt-3 flex flex-wrap items-center gap-2">
        <Input
          v-model="createName"
          class="h-9 min-w-[12rem] flex-1"
          placeholder="学习方向名称"
          @keydown.enter.prevent="submitCreate"
        />
        <Button variant="ghost" :disabled="createSaving" @click="creating = false">取消</Button>
        <Button :disabled="createSaving" @click="submitCreate">
          {{ createSaving ? "创建中…" : "创建方向" }}
        </Button>
      </div>
      <p v-if="createError" class="mt-2 text-xs text-destructive">{{ createError }}</p>
    </section>

    <div v-if="loading && !loaded" class="rounded-xl border border-border bg-card p-8 text-center text-xs text-muted-foreground">
      正在读取学习档案…
    </div>

    <div v-else-if="topics.length === 0" class="rounded-xl border border-dashed border-border bg-card p-10 text-center">
      <GraduationCap class="mx-auto size-8 text-muted-foreground/60" />
      <p class="mt-3 text-sm font-medium">还没有学习方向</p>
      <p class="mt-1 text-xs text-muted-foreground">
        创建方向后，可以添加自定义目标与里程碑，并在任务面板关联学习任务。
      </p>
      <Button size="sm" class="mt-3" @click="startCreate">
        <Plus />
        新建学习方向
      </Button>
    </div>

    <div v-else class="grid gap-4 lg:grid-cols-[320px_minmax(0,1fr)]">
      <div class="space-y-2">
        <p
          v-if="filteredTopics.length === 0"
          class="rounded-xl border border-dashed border-border bg-card p-6 text-center text-xs text-muted-foreground"
        >
          {{ filter === "archived" ? "没有已归档的学习方向。" : "没有活跃的学习方向。" }}
        </p>
        <LearningTopicCard
          v-for="topic in filteredTopics"
          :key="topic.id"
          :topic="topic"
          :goals="goalsByTopic.get(topic.id) ?? []"
          :task-count="(tasksByTopic.get(topic.id) ?? []).length"
          :focus-minutes="timerStore.topicTotals.get(topic.id) ?? 0"
          :active="topic.id === selectedId"
          @select="selectTopic(topic)"
        />
      </div>

      <section v-if="selectedTopic" class="space-y-4">
        <div class="rounded-xl border border-border bg-card">
          <header class="flex flex-wrap items-start justify-between gap-3 border-b border-border px-4 py-3">
            <div class="min-w-0">
              <div class="flex flex-wrap items-center gap-2">
                <h2 class="text-base font-semibold">{{ selectedTopic.name }}</h2>
                <span
                  v-if="selectedTopic.isArchived"
                  class="inline-flex items-center rounded-full bg-muted px-2 py-0.5 text-xs text-muted-foreground"
                >
                  已归档
                </span>
              </div>
              <p class="mt-1 text-xs text-muted-foreground">
                目标与进度由你维护；软件不自动判断是否掌握知识。
              </p>
            </div>
            <div class="flex flex-wrap gap-2">
              <Button v-if="!editingTopic" variant="outline" size="sm" :disabled="pending" @click="editingTopic = true; editTopicName = selectedTopic.name">
                <Pencil />
                改名
              </Button>
              <Button
                v-if="!selectedTopic.isArchived && !archiveConfirm"
                variant="ghost"
                size="sm"
                :disabled="pending"
                @click="archiveConfirm = true"
              >
                归档方向
              </Button>
            </div>
          </header>

          <div v-if="editingTopic" class="flex flex-wrap items-center gap-2 px-4 py-3">
            <Input v-model="editTopicName" class="h-9 min-w-[10rem] flex-1" />
            <Button variant="ghost" size="sm" :disabled="pending" @click="editingTopic = false">取消</Button>
            <Button size="sm" :disabled="pending" @click="submitTopicName">保存名称</Button>
          </div>

          <div
            v-if="archiveConfirm"
            class="m-4 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-warning/40 bg-warning/10 px-3 py-2 text-xs"
          >
            <span>归档不会删除目标、里程碑或历史任务，学习记录继续保留。</span>
            <span class="flex gap-2">
              <Button variant="ghost" size="sm" :disabled="pending" @click="archiveConfirm = false">取消</Button>
              <Button size="sm" :disabled="pending" @click="submitArchive">确认归档</Button>
            </span>
          </div>
        </div>

        <div class="rounded-xl border border-border bg-card">
          <header class="flex flex-wrap items-center justify-between gap-2 border-b border-border px-4 py-3">
            <h3 class="text-sm font-semibold">学习目标与里程碑</h3>
            <Button v-if="!selectedTopic.isArchived" variant="outline" size="sm" :disabled="pending" @click="openGoalForm">
              <Plus />
              新增目标
            </Button>
          </header>

          <div class="space-y-2 p-4">
            <div v-if="goalFormOpen" class="grid gap-2 rounded-lg border border-border bg-muted/30 p-3">
              <div class="grid gap-1.5">
                <label class="text-xs text-muted-foreground">目标标题</label>
                <Input v-model="goalTitle" class="h-9" placeholder="例如：通过六级" />
              </div>
              <div class="grid gap-2 sm:grid-cols-2">
                <div class="grid gap-1.5">
                  <label class="text-xs text-muted-foreground">开始日期（可选）</label>
                  <input v-model="goalStartDate" type="date" class="h-9 rounded-lg border border-input bg-card px-2 text-sm outline-none focus-visible:border-ring" />
                </div>
                <div class="grid gap-1.5">
                  <label class="text-xs text-muted-foreground">目标日期（可选）</label>
                  <input v-model="goalTargetDate" type="date" class="h-9 rounded-lg border border-input bg-card px-2 text-sm outline-none focus-visible:border-ring" />
                </div>
              </div>
              <div class="grid gap-1.5">
                <label class="text-xs text-muted-foreground">目标说明（可选）</label>
                <textarea
                  v-model="goalDescription"
                  rows="2"
                  class="w-full resize-none rounded-lg border border-input bg-card px-3 py-2 text-sm outline-none focus-visible:border-ring"
                  placeholder="例如：每天 30 分钟听力，两个月内完成"
                />
              </div>
              <div class="flex justify-end gap-2">
                <Button variant="ghost" size="sm" :disabled="pending" @click="goalFormOpen = false">取消</Button>
                <Button size="sm" :disabled="pending" @click="submitGoal">保存目标</Button>
              </div>
              <p v-if="goalError" class="text-xs text-destructive">{{ goalError }}</p>
            </div>

            <p v-if="selectedGoals.length === 0 && !goalFormOpen" class="text-xs text-muted-foreground">
              还没有学习目标。目标由你自定义，可先写一个阶段目标，再拆成里程碑。
            </p>

            <LearningGoalItem
              v-for="goal in selectedGoals"
              :key="goal.id"
              :goal="goal"
              :milestones="milestonesByGoal.get(goal.id) ?? []"
              :pending="pending"
              @update="handleGoalUpdate(goal, $event)"
              @archive="handleGoalArchive(goal)"
              @create-milestone="handleCreateMilestone(goal.id, $event)"
              @update-milestone="handleUpdateMilestone"
              @delete-milestone="handleDeleteMilestone"
            />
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
              还没有任务关联到这个方向。在任务编辑面板选择「学习」分类后即可选择学习方向；学习类任务也可以不选方向。
            </div>

            <div
              v-for="task in selectedTasks"
              :key="task.id"
              class="flex flex-wrap items-center gap-2 rounded-lg border border-border px-3 py-2"
            >
              <div class="min-w-0 flex-1">
                <p class="truncate text-sm font-medium">{{ task.title }}</p>
                <p class="mt-0.5 text-xs text-muted-foreground">
                  <span v-if="task.dueDate">截止 {{ formatDueDate(task.dueDate) }}</span>
                  <span v-else>无截止日期</span>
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
          </div>
        </div>

        <div class="rounded-xl border border-border bg-card">
          <header class="flex items-center gap-2 border-b border-border px-4 py-3">
            <History class="size-4 text-primary" />
            <h3 class="text-sm font-semibold">学习历史</h3>
          </header>
          <div class="space-y-2 p-4">
            <div
              v-if="selectedHistory.length === 0"
              class="rounded-lg border border-dashed border-border p-6 text-center text-xs text-muted-foreground"
            >
              还没有已完成的学习任务。完成任务后，完成记录会出现在这里；预计时长不计为实际投入。
            </div>

            <div
              v-for="task in selectedHistory"
              :key="task.id"
              class="flex flex-wrap items-center gap-2 rounded-lg border border-border px-3 py-2"
            >
              <CheckCircle2 class="size-4 shrink-0 text-success" />
              <p class="min-w-0 flex-1 truncate text-sm">{{ task.title }}</p>
              <span class="text-xs text-muted-foreground">
                完成于 {{ formatTimestamp(task.completedAt) }}
              </span>
            </div>
          </div>
        </div>

        <div class="rounded-xl border border-border bg-card p-4">
          <h3 class="flex items-center gap-1.5 text-sm font-semibold">
            <Timer class="size-4 text-primary" />
            累计学习投入
          </h3>
          <div class="mt-3 rounded-lg bg-secondary/60 p-4">
            <p class="text-2xl font-semibold text-accent-foreground">
              {{ formatMinutes(timerStore.topicTotals.get(selectedTopic.id) ?? 0) }}
            </p>
            <p class="mt-1 text-xs text-muted-foreground">
              只统计该学习方向的已确认 Focus 片段，不含暂停、待核对与预计时长。
            </p>
          </div>
          <p class="mt-2 text-xs text-muted-foreground">
            同一计时片段同时关联项目与学习方向时，会在两个维度各计一次，但不会相加形成重复总时长。
          </p>
        </div>
      </section>

      <section v-else class="flex items-center justify-center rounded-xl border border-dashed border-border bg-card p-10 text-center">
        <div>
          <GraduationCap class="mx-auto size-8 text-muted-foreground/60" />
          <p class="mt-2 text-sm font-medium">选择一个学习方向</p>
          <p class="mt-1 text-xs text-muted-foreground">左侧卡片可以查看目标、里程碑、关联任务与历史。</p>
        </div>
      </section>
    </div>
  </div>
</template>
