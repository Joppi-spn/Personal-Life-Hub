<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  DialogContent,
  DialogDescription,
  DialogOverlay,
  DialogPortal,
  DialogRoot,
  DialogTitle,
} from "reka-ui";
import { Pencil, Play, Repeat, RotateCcw, Trash2, X } from "lucide-vue-next";
import { Button } from "@/components/ui/button";
import ReminderSection from "@/components/tasks/ReminderSection.vue";
import {
  describeTaskType,
  formatDueDate,
  formatMinutes,
  formatRecurrence,
  formatScheduled,
  formatTimestamp,
  isOverdue,
  taskStatusMeta,
  toLocalDateKey,
} from "@/lib/task";
import type {
  ActivityCategory,
  LearningTopic,
  Project,
  ProjectPhase,
  RecurrenceRule,
  Task,
  TaskStatus,
} from "@/types/ipc";

const props = defineProps<{
  open: boolean;
  task: Task | null;
  category: ActivityCategory | null;
  topic: LearningTopic | null;
  project: Project | null;
  phase: ProjectPhase | null;
  recurrenceRule: RecurrenceRule | null;
  pending: boolean;
  errorMessage: string;
}>();

const emit = defineEmits<{
  "update:open": [value: boolean];
  edit: [];
  setStatus: [status: TaskStatus];
  delete: [];
  toggleRecurrence: [isActive: boolean];
  startTimer: [];
}>();

const deleteConfirm = ref(false);
const recurrenceConfirm = ref(false);

watch(
  () => [props.open, props.task?.id] as const,
  () => {
    deleteConfirm.value = false;
    recurrenceConfirm.value = false;
  },
);

const today = computed(() => toLocalDateKey());
const status = computed(() =>
  props.task ? taskStatusMeta(props.task, today.value) : { label: "", className: "" },
);
const overdue = computed(() => (props.task ? isOverdue(props.task, today.value) : false));
const isRecurring = computed(() => Boolean(props.task?.recurrenceRuleId));
const recurrenceLabel = computed(() => {
  if (!isRecurring.value) return null;
  if (!props.recurrenceRule) return "规则不可用";
  const label = formatRecurrence(props.recurrenceRule);
  return props.recurrenceRule.isActive ? label : `${label}（已停用）`;
});
const occurrenceLabel = computed(() =>
  props.task?.occurrenceDate ? formatDueDate(props.task.occurrenceDate) : null,
);
const ruleActive = computed(() => props.recurrenceRule?.isActive ?? false);

function confirmToggleRecurrence() {
  if (!props.recurrenceRule) return;
  recurrenceConfirm.value = false;
  emit("toggleRecurrence", !props.recurrenceRule.isActive);
}

interface StatusAction {
  label: string;
  status: TaskStatus;
  variant: "default" | "outline" | "ghost";
}

const statusActions = computed<StatusAction[]>(() => {
  switch (props.task?.status) {
    case "todo":
      return [
        { label: "开始进行", status: "in_progress", variant: "outline" },
        { label: "标记部分完成", status: "partially_completed", variant: "outline" },
        { label: "标记完成", status: "completed", variant: "default" },
      ];
    case "in_progress":
      return [
        { label: "标记部分完成", status: "partially_completed", variant: "outline" },
        { label: "标记完成", status: "completed", variant: "default" },
        { label: "回到待办", status: "todo", variant: "ghost" },
      ];
    case "partially_completed":
      return [
        { label: "标记完成", status: "completed", variant: "default" },
        { label: "回到待办", status: "todo", variant: "ghost" },
      ];
    case "completed":
    case "cancelled":
      return [{ label: "重新打开", status: "todo", variant: "outline" }];
    default:
      return [];
  }
});

const canCancel = computed(
  () =>
    props.task !== null &&
    props.task.status !== "completed" &&
    props.task.status !== "cancelled",
);

function categoryLabel(category: ActivityCategory): string {
  return category.isArchived ? `${category.name}（已归档）` : category.name;
}

function topicLabel(topic: LearningTopic): string {
  return topic.isArchived ? `${topic.name}（已归档）` : topic.name;
}

function projectLabel(project: Project): string {
  return project.status === "archived" ? `${project.name}（已归档）` : project.name;
}

function phaseLabel(phase: ProjectPhase): string {
  return phase.status === "archived" ? `${phase.name}（已归档）` : phase.name;
}

function close() {
  if (props.pending) return;
  emit("update:open", false);
}
</script>

<template>
  <DialogRoot :open="open" @update:open="(value) => emit('update:open', value)">
    <DialogPortal>
      <DialogOverlay
        class="fixed inset-0 z-40 bg-foreground/20 backdrop-blur-[1px] data-[state=open]:animate-in data-[state=open]:fade-in-0 data-[state=closed]:animate-out data-[state=closed]:fade-out-0"
      />
      <DialogContent
        class="fixed right-0 top-0 z-50 flex h-full w-full max-w-[420px] flex-col border-l border-border bg-card shadow-2xl outline-none data-[state=open]:animate-in data-[state=open]:slide-in-from-right data-[state=closed]:animate-out data-[state=closed]:slide-out-to-right"
      >
        <template v-if="task">
          <header class="flex items-start justify-between gap-3 border-b border-border px-5 py-4">
            <div class="min-w-0 space-y-2">
              <DialogTitle class="break-words text-base font-semibold leading-snug">
                {{ task.title }}
              </DialogTitle>
              <DialogDescription as="div" class="flex flex-wrap items-center gap-2">
                <span
                  class="inline-flex items-center rounded-full px-2.5 py-0.5 text-xs font-medium"
                  :class="status.className"
                >
                  {{ status.label }}
                </span>
                <span class="text-xs text-muted-foreground">{{ describeTaskType(task) }}</span>
              </DialogDescription>
            </div>
            <Button variant="ghost" size="icon" title="关闭" class="-mr-1 -mt-1" @click="close">
              <X />
            </Button>
          </header>

          <div class="min-h-0 flex-1 space-y-4 overflow-y-auto px-5 py-4">
            <p
              v-if="errorMessage"
              class="rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
            >
              {{ errorMessage }}
            </p>

            <dl class="grid gap-3 text-sm">
              <div class="grid grid-cols-[6.5rem_1fr] gap-3">
                <dt class="text-xs text-muted-foreground">截止日期</dt>
                <dd :class="overdue ? 'font-medium text-destructive' : ''">
                  {{ task.dueDate ? formatDueDate(task.dueDate) : "未设置" }}
                </dd>
              </div>
              <div class="grid grid-cols-[6.5rem_1fr] gap-3">
                <dt class="text-xs text-muted-foreground">执行安排</dt>
                <dd>
                  <span v-if="task.scheduledStartAt && task.estimatedDurationMinutes">
                    {{ formatScheduled(task.scheduledStartAt) }} ·
                    {{ formatMinutes(task.estimatedDurationMinutes) }}
                  </span>
                  <span v-else class="text-muted-foreground">未安排时间块</span>
                </dd>
              </div>
              <div v-if="recurrenceLabel" class="grid grid-cols-[6.5rem_1fr] gap-3">
                <dt class="text-xs text-muted-foreground">重复规则</dt>
                <dd class="flex items-center gap-1.5">
                  <Repeat class="size-3.5 text-primary" />
                  {{ recurrenceLabel }}
                </dd>
              </div>
              <div v-if="occurrenceLabel" class="grid grid-cols-[6.5rem_1fr] gap-3">
                <dt class="text-xs text-muted-foreground">本次日期</dt>
                <dd>{{ occurrenceLabel }}</dd>
              </div>
              <div class="grid grid-cols-[6.5rem_1fr] gap-3">
                <dt class="text-xs text-muted-foreground">活动分类</dt>
                <dd class="flex items-center gap-2">
                  <template v-if="category">
                    <span
                      class="size-2 rounded-full"
                      :style="{ backgroundColor: category.color ?? 'var(--primary)' }"
                    />
                    {{ categoryLabel(category) }}
                  </template>
                  <span v-else class="text-muted-foreground">未分类</span>
                </dd>
              </div>
              <div v-if="topic" class="grid grid-cols-[6.5rem_1fr] gap-3">
                <dt class="text-xs text-muted-foreground">学习方向</dt>
                <dd>{{ topicLabel(topic) }}</dd>
              </div>
              <div v-if="project" class="grid grid-cols-[6.5rem_1fr] gap-3">
                <dt class="text-xs text-muted-foreground">关联项目</dt>
                <dd>{{ projectLabel(project) }}</dd>
              </div>
              <div v-if="phase" class="grid grid-cols-[6.5rem_1fr] gap-3">
                <dt class="text-xs text-muted-foreground">项目阶段</dt>
                <dd>{{ phaseLabel(phase) }}</dd>
              </div>
              <div v-if="task.description" class="grid grid-cols-[6.5rem_1fr] gap-3">
                <dt class="text-xs text-muted-foreground">任务描述</dt>
                <dd class="whitespace-pre-wrap break-words">{{ task.description }}</dd>
              </div>
              <div class="grid grid-cols-[6.5rem_1fr] gap-3">
                <dt class="text-xs text-muted-foreground">创建时间</dt>
                <dd class="text-muted-foreground">{{ formatTimestamp(task.createdAt) }}</dd>
              </div>
              <div class="grid grid-cols-[6.5rem_1fr] gap-3">
                <dt class="text-xs text-muted-foreground">更新时间</dt>
                <dd class="text-muted-foreground">{{ formatTimestamp(task.updatedAt) }}</dd>
              </div>
              <div v-if="task.completedAt" class="grid grid-cols-[6.5rem_1fr] gap-3">
                <dt class="text-xs text-muted-foreground">完成时间</dt>
                <dd class="text-muted-foreground">{{ formatTimestamp(task.completedAt) }}</dd>
              </div>
            </dl>

            <section class="space-y-2 border-t border-border pt-4">
              <h3 class="text-xs font-medium text-muted-foreground">状态操作</h3>
              <div class="flex flex-wrap gap-2">
                <Button
                  v-for="action in statusActions"
                  :key="action.status"
                  size="sm"
                  :variant="action.variant"
                  :disabled="pending"
                  @click="emit('setStatus', action.status)"
                >
                  <Play v-if="action.status === 'in_progress'" />
                  <RotateCcw v-else-if="action.status === 'todo'" />
                  {{ action.label }}
                </Button>
                <Button
                  v-if="canCancel"
                  size="sm"
                  variant="ghost"
                  :disabled="pending"
                  @click="emit('setStatus', 'cancelled')"
                >
                  取消任务
                </Button>
              </div>
              <p class="text-xs text-muted-foreground">
                “已延期”根据截止日期动态显示，不是可写入的状态；完成、取消与删除互不相同。
              </p>
            </section>

            <section v-if="isRecurring && recurrenceRule" class="space-y-2 border-t border-border pt-4">
              <h3 class="text-xs font-medium text-muted-foreground">重复规则</h3>
              <p class="text-xs text-muted-foreground">
                每个发生日期是独立实例，完成本次不会结束规则；未完成的历史实例会继续保留。
              </p>
              <div v-if="!recurrenceConfirm" class="flex flex-wrap gap-2">
                <Button
                  size="sm"
                  variant="outline"
                  :disabled="pending"
                  @click="recurrenceConfirm = true"
                >
                  <Repeat />
                  {{ ruleActive ? "停用重复规则" : "启用重复规则" }}
                </Button>
              </div>
              <div
                v-else
                class="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-warning/40 bg-warning/10 px-3 py-2 text-xs"
              >
                <span>
                  {{ ruleActive
                    ? "停用后不再生成新实例，已生成的实例会保留。"
                    : "启用后将按规则生成尚未存在的未来实例。" }}
                </span>
                <span class="flex gap-2">
                  <Button
                    variant="ghost"
                    size="sm"
                    :disabled="pending"
                    @click="recurrenceConfirm = false"
                  >
                    取消
                  </Button>
                  <Button size="sm" :disabled="pending" @click="confirmToggleRecurrence">
                    确认{{ ruleActive ? "停用" : "启用" }}
                  </Button>
                </span>
              </div>
            </section>

            <section class="space-y-2 border-t border-border pt-4">
              <h3 class="text-xs font-medium text-muted-foreground">计时</h3>
              <div class="flex flex-wrap gap-2">
                <Button size="sm" variant="outline" :disabled="pending" @click="emit('startTimer')">
                  <Play />
                  开始计时
                </Button>
              </div>
              <p class="text-xs text-muted-foreground">
                从任务开始会计时带入该任务的分类、学习方向与项目；不会自动修改任务状态。
              </p>
            </section>

            <ReminderSection
              :task-id="task.id"
              :task-status="task.status"
              :disabled="pending"
            />

            <section class="space-y-2 border-t border-border pt-4">
              <div v-if="!deleteConfirm" class="flex flex-wrap gap-2">
                <Button size="sm" variant="outline" :disabled="pending" @click="emit('edit')">
                  <Pencil />
                  编辑任务
                </Button>
                <Button
                  v-if="!isRecurring"
                  size="sm"
                  variant="ghost"
                  class="text-destructive hover:bg-destructive/10 hover:text-destructive"
                  :disabled="pending"
                  @click="deleteConfirm = true"
                >
                  <Trash2 />
                  删除任务
                </Button>
              </div>
              <div
                v-else
                class="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs"
              >
                <span>删除后无法恢复，确定删除这条任务吗？</span>
                <span class="flex gap-2">
                  <Button variant="ghost" size="sm" :disabled="pending" @click="deleteConfirm = false">
                    取消
                  </Button>
                  <Button variant="destructive" size="sm" :disabled="pending" @click="emit('delete')">
                    确认删除
                  </Button>
                </span>
              </div>
              <p v-if="isRecurring" class="text-xs text-muted-foreground">
                重复实例不支持单独删除，避免查询时被重新生成；如需停止后续实例，请停用重复规则。
              </p>
            </section>
          </div>
        </template>

        <div v-else class="p-5">
          <DialogTitle class="text-sm font-semibold">任务详情</DialogTitle>
          <DialogDescription class="mt-1 text-xs text-muted-foreground">
            请选择一条任务查看详情。
          </DialogDescription>
        </div>
      </DialogContent>
    </DialogPortal>
  </DialogRoot>
</template>
