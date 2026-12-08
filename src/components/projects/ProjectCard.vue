<script setup lang="ts">
import { computed } from "vue";
import { CheckCircle2, FolderKanban, Timer } from "lucide-vue-next";
import { formatMinutes } from "@/lib/task";
import { phaseProgress, projectStatusMeta } from "@/lib/project";
import type { Project, ProjectPhase } from "@/types/ipc";

const props = defineProps<{
  project: Project;
  phases: ProjectPhase[];
  taskCount: number;
  focusMinutes: number;
  active: boolean;
}>();

const emit = defineEmits<{ select: [] }>();

const meta = computed(() => projectStatusMeta(props.project.status));
const progress = computed(() => phaseProgress(props.phases));
const currentPhase = computed(() => {
  return (
    props.phases.find((phase) => phase.status === "in_progress") ??
    props.phases.find((phase) => phase.status === "todo") ??
    null
  );
});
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
        <FolderKanban class="size-4 shrink-0 text-primary" />
        <p class="truncate text-sm font-semibold">{{ project.name }}</p>
      </div>
      <span
        class="inline-flex shrink-0 items-center rounded-full px-2 py-0.5 text-xs font-medium"
        :class="meta.className"
      >
        {{ meta.label }}
      </span>
    </div>

    <p v-if="project.description" class="mt-1.5 line-clamp-2 text-xs text-muted-foreground">
      {{ project.description }}
    </p>

    <div class="mt-3 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
      <span class="inline-flex items-center gap-1">
        <CheckCircle2 class="size-3" />
        阶段 {{ progress.completed }}/{{ progress.total }}
      </span>
      <span v-if="currentPhase" class="truncate">当前：{{ currentPhase.name }}</span>
      <span v-else class="text-muted-foreground/80">暂无待办阶段</span>
      <span>任务 {{ taskCount }}</span>
    </div>

    <p class="mt-2 inline-flex items-center gap-1 text-xs text-muted-foreground/80">
      <Timer class="size-3" />
      累计投入 {{ formatMinutes(focusMinutes) }}
    </p>
  </button>
</template>
