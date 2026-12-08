<script setup lang="ts">
import { computed } from "vue";
import { CalendarDays, CheckCircle2, ChevronRight, Circle, Clock, Repeat } from "lucide-vue-next";
import {
  formatDueDate,
  formatMinutes,
  formatScheduled,
  isActiveStatus,
  isOverdue,
  isInboxTask,
  taskStatusMeta,
} from "@/lib/task";
import type { ActivityCategory, LearningTopic, Task } from "@/types/ipc";

const props = defineProps<{
  task: Task;
  category: ActivityCategory | null;
  topic: LearningTopic | null;
  today: string;
}>();

const emit = defineEmits<{
  open: [];
  complete: [];
}>();

const status = computed(() => taskStatusMeta(props.task, props.today));
const overdue = computed(() => isOverdue(props.task, props.today));
const hasSchedule = computed(
  () => props.task.scheduledStartAt !== null && props.task.estimatedDurationMinutes !== null,
);
const muted = computed(
  () => props.task.status === "completed" || props.task.status === "cancelled",
);
const completable = computed(() => isActiveStatus(props.task.status));
const isRecurring = computed(() => Boolean(props.task.recurrenceRuleId));
const occurrence = computed(() =>
  props.task.occurrenceDate ? formatDueDate(props.task.occurrenceDate) : null,
);
</script>

<template>
  <div
    class="group flex w-full cursor-pointer items-start gap-3 rounded-xl border border-border bg-card px-4 py-3 text-left transition-colors hover:border-primary/40 hover:bg-accent/30"
    @click="emit('open')"
  >
    <button
      type="button"
      class="mt-0.5 flex size-5 shrink-0 items-center justify-center rounded-full text-muted-foreground transition-colors"
      :class="completable ? 'hover:text-success' : 'cursor-default'"
      :disabled="!completable"
      :title="completable ? '标记完成' : '该状态无需完成操作'"
      @click.stop="emit('complete')"
    >
      <CheckCircle2 v-if="task.status === 'completed'" class="size-5 text-success" />
      <CheckCircle2 v-else-if="task.status === 'cancelled'" class="size-5 opacity-40" />
      <Circle v-else class="size-5" />
    </button>

    <div class="min-w-0 flex-1 space-y-1.5">
      <p
        class="truncate text-sm font-medium"
        :class="muted ? 'text-muted-foreground line-through' : ''"
      >
        {{ task.title }}
      </p>
      <div class="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
        <span v-if="category" class="inline-flex items-center gap-1">
          <span
            class="size-2 rounded-full"
            :style="{ backgroundColor: category.color ?? 'var(--primary)' }"
          />
          {{ category.name }}
          <span v-if="category.isArchived">（已归档）</span>
        </span>
        <span v-if="topic" class="inline-flex items-center gap-1">· {{ topic.name }}</span>
        <span
          v-if="task.dueDate"
          class="inline-flex items-center gap-1"
          :class="overdue ? 'font-medium text-destructive' : ''"
        >
          <CalendarDays class="size-3" />
          截止 {{ formatDueDate(task.dueDate) }}
          <span v-if="overdue">（已延期）</span>
        </span>
        <span
          v-if="hasSchedule && task.scheduledStartAt && task.estimatedDurationMinutes"
          class="inline-flex items-center gap-1"
        >
          <Clock class="size-3" />
          {{ formatScheduled(task.scheduledStartAt) }} ·
          {{ formatMinutes(task.estimatedDurationMinutes) }}
        </span>
        <span v-if="isRecurring" class="inline-flex items-center gap-1">
          <Repeat class="size-3" />
          重复<span v-if="occurrence"> · {{ occurrence }}</span>
        </span>
        <span v-if="isInboxTask(task)">未安排</span>
      </div>
    </div>

    <div class="flex shrink-0 items-center gap-1.5">
      <span
        class="inline-flex items-center rounded-full px-2.5 py-0.5 text-xs font-medium"
        :class="status.className"
      >
        {{ status.label }}
      </span>
      <ChevronRight class="size-4 text-muted-foreground/60 transition-transform group-hover:translate-x-0.5" />
    </div>
  </div>
</template>
