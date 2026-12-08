<script setup lang="ts">
import { computed } from "vue";
import { GraduationCap, Timer } from "lucide-vue-next";
import { formatMinutes } from "@/lib/task";
import type { LearningGoal, LearningTopic } from "@/types/ipc";

const props = defineProps<{
  topic: LearningTopic;
  goals: LearningGoal[];
  taskCount: number;
  focusMinutes: number;
  active: boolean;
}>();

const emit = defineEmits<{ select: [] }>();

const currentGoal = computed(() => {
  const active = props.goals.filter((goal) => goal.status !== "archived");
  return (
    active.find((goal) => goal.status === "in_progress") ??
    active.find((goal) => goal.status === "not_started") ??
    active[0] ??
    null
  );
});

const completedGoals = computed(
  () => props.goals.filter((goal) => goal.status === "completed").length,
);
</script>

<template>
  <button
    type="button"
    class="w-full rounded-xl border bg-card p-4 text-left transition-colors hover:border-primary/40"
    :class="active ? 'border-primary ring-1 ring-primary/30' : 'border-border'"
    @click="emit('select')"
  >
    <div class="flex items-start justify-between gap-2">
      <div class="flex min-w-0 items-center gap-2">
        <GraduationCap class="size-4 shrink-0 text-primary" />
        <p class="truncate text-sm font-semibold">{{ topic.name }}</p>
      </div>
      <span
        v-if="topic.isArchived"
        class="inline-flex shrink-0 items-center rounded-full bg-muted px-2 py-0.5 text-xs text-muted-foreground"
      >
        已归档
      </span>
    </div>

    <p class="mt-1.5 line-clamp-2 text-xs text-muted-foreground">
      {{ currentGoal ? `当前目标：${currentGoal.title}` : "还没有学习目标，可自定义添加" }}
    </p>

    <div class="mt-3 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
      <span>目标 {{ goals.length }} · 已完成 {{ completedGoals }}</span>
      <span>关联任务 {{ taskCount }}</span>
    </div>

    <p class="mt-2 inline-flex items-center gap-1 text-xs text-muted-foreground/80">
      <Timer class="size-3" />
      累计学习 {{ formatMinutes(focusMinutes) }}
    </p>
  </button>
</template>
