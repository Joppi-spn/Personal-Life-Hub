<script setup lang="ts">
import { computed } from "vue";
import { AlertTriangle, PauseCircle, Timer } from "lucide-vue-next";
import { formatElapsed } from "@/lib/timer";
import { useTimerStore } from "@/stores/timer";

const timer = useTimerStore();

const label = computed(() => {
  if (timer.activeSession) return timer.activeSession.session.title;
  if (timer.reviewCount > 0) return `待核对 ${timer.reviewCount}`;
  if (timer.pausedCount > 0) return `已暂停 ${timer.pausedCount}`;
  return "开始计时";
});
</script>

<template>
  <button
    type="button"
    class="flex h-9 min-w-0 max-w-[260px] items-center gap-2 rounded-lg border px-3 text-sm transition-colors"
    :class="
      timer.activeSession
        ? 'border-primary/40 bg-accent/50 text-accent-foreground'
        : timer.reviewCount > 0
          ? 'border-warning/50 bg-warning/10 text-foreground'
          : 'border-input bg-card text-muted-foreground hover:border-primary/40 hover:text-foreground'
    "
    title="打开全局计时器面板"
    @click="timer.togglePanel()"
  >
    <AlertTriangle v-if="!timer.activeSession && timer.reviewCount > 0" class="size-4 shrink-0 text-warning" />
    <PauseCircle
      v-else-if="!timer.activeSession && timer.pausedCount > 0"
      class="size-4 shrink-0"
    />
    <Timer v-else class="size-4 shrink-0" />
    <span class="min-w-0 truncate">{{ label }}</span>
    <span
      v-if="timer.activeSession"
      class="shrink-0 font-mono text-xs tabular-nums text-primary"
    >
      {{ formatElapsed(timer.activeElapsedSeconds) }}
    </span>
  </button>
</template>
