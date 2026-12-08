<script setup lang="ts">
import { computed } from "vue";
import { CalendarDays, CheckCircle2, Circle, Clock, Repeat } from "lucide-vue-next";
import {
  formatClockTime,
  formatDueDate,
  formatMinutes,
  formatTimeRange,
  isActiveStatus,
  isOverdue,
  taskStatusMeta,
} from "@/lib/task";
import type { ActivityCategory, LearningTopic, Task } from "@/types/ipc";

const props = defineProps<{
  tasks: Task[];
  categoriesById: Map<string, ActivityCategory>;
  topicsById: Map<string, LearningTopic>;
  today: string;
}>();

const emit = defineEmits<{
  open: [task: Task];
  complete: [task: Task];
}>();

function categoryOf(task: Task): ActivityCategory | null {
  return task.categoryId ? props.categoriesById.get(task.categoryId) ?? null : null;
}

function topicOf(task: Task): LearningTopic | null {
  return task.learningTopicId ? props.topicsById.get(task.learningTopicId) ?? null : null;
}

function statusOf(task: Task) {
  return taskStatusMeta(task, props.today);
}

function isMuted(task: Task): boolean {
  return task.status === "completed" || task.status === "cancelled";
}

function canComplete(task: Task): boolean {
  return isActiveStatus(task.status);
}

const hasTasks = computed(() => props.tasks.length > 0);
</script>

<template>
  <div v-if="hasTasks" class="space-y-2">
    <div
      v-for="task in tasks"
      :key="task.id"
      class="group flex cursor-pointer gap-3 rounded-xl border border-border bg-card px-4 py-3 transition-colors hover:border-primary/40 hover:bg-accent/30"
      @click="emit('open', task)"
    >
      <div class="w-[4.75rem] shrink-0 text-right">
        <p class="text-sm font-semibold tabular-nums">
          {{ formatClockTime(task.scheduledStartAt ?? "") }}
        </p>
        <p class="text-[11px] tabular-nums text-muted-foreground">
          {{ formatMinutes(task.estimatedDurationMinutes ?? 0) }}
        </p>
      </div>

      <div class="min-w-0 flex-1 space-y-1.5 border-l-2 border-primary/30 pl-3">
        <p
          class="truncate text-sm font-medium"
          :class="isMuted(task) ? 'text-muted-foreground line-through' : ''"
        >
          {{ task.title }}
        </p>
        <div class="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
          <span class="inline-flex items-center gap-1">
            <Clock class="size-3" />
            {{ formatTimeRange(task.scheduledStartAt ?? "", task.estimatedDurationMinutes ?? 0) }}
          </span>
          <span v-if="categoryOf(task)" class="inline-flex items-center gap-1">
            <span
              class="size-2 rounded-full"
              :style="{ backgroundColor: categoryOf(task)?.color ?? 'var(--primary)' }"
            />
            {{ categoryOf(task)?.name }}
            <span v-if="categoryOf(task)?.isArchived">（已归档）</span>
          </span>
          <span v-if="topicOf(task)">· {{ topicOf(task)?.name }}</span>
          <span
            v-if="task.dueDate"
            class="inline-flex items-center gap-1"
            :class="isOverdue(task, today) ? 'font-medium text-destructive' : ''"
          >
            <CalendarDays class="size-3" />
            截止 {{ formatDueDate(task.dueDate) }}
          </span>
          <span v-if="task.recurrenceRuleId" class="inline-flex items-center gap-1">
            <Repeat class="size-3" />
            重复
          </span>
        </div>
      </div>

      <div class="flex shrink-0 items-start gap-1.5">
        <span
          class="inline-flex items-center rounded-full px-2.5 py-0.5 text-xs font-medium"
          :class="statusOf(task).className"
        >
          {{ statusOf(task).label }}
        </span>
        <button
          type="button"
          class="flex size-5 items-center justify-center rounded-full text-muted-foreground transition-colors"
          :class="canComplete(task) ? 'hover:text-success' : 'cursor-default'"
          :disabled="!canComplete(task)"
          :title="canComplete(task) ? '标记完成' : '该状态无需完成操作'"
          @click.stop="emit('complete', task)"
        >
          <CheckCircle2 v-if="task.status === 'completed'" class="size-5 text-success" />
          <CheckCircle2 v-else-if="task.status === 'cancelled'" class="size-5 opacity-40" />
          <Circle v-else class="size-5" />
        </button>
      </div>
    </div>
  </div>
</template>
