<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { ChevronDown, ChevronUp, Trash2 } from "lucide-vue-next";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { PHASE_STATUS_OPTIONS, phaseStatusMeta } from "@/lib/project";
import type { ProjectPhase, ProjectPhaseStatus } from "@/types/ipc";

const props = defineProps<{
  phase: ProjectPhase;
  canMoveUp: boolean;
  canMoveDown: boolean;
  pending: boolean;
}>();

const emit = defineEmits<{
  move: [direction: -1 | 1];
  update: [changes: { name?: string; status?: ProjectPhaseStatus }];
  delete: [];
}>();

const name = ref(props.phase.name);
const deleteConfirm = ref(false);

watch(
  () => props.phase.name,
  (value) => {
    name.value = value;
  },
);

function commitName() {
  const next = name.value.trim();
  if (!next) {
    name.value = props.phase.name;
    return;
  }
  if (next !== props.phase.name) {
    emit("update", { name: next });
  }
}

function handleStatusChange(event: Event) {
  emit("update", { status: (event.target as HTMLSelectElement).value as ProjectPhaseStatus });
}

const meta = computed(() => phaseStatusMeta(props.phase.status));
</script>

<template>
  <div class="rounded-xl border border-border bg-card px-3 py-2">
    <div class="flex flex-wrap items-center gap-2">
      <Input
        v-model="name"
        class="h-8 min-w-[8rem] flex-1"
        :disabled="pending"
        @blur="commitName"
        @keydown.enter.prevent="($event.target as HTMLInputElement).blur()"
      />

      <span
        class="inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium"
        :class="meta.className"
      >
        {{ meta.label }}
      </span>

      <select
        :value="phase.status"
        class="h-8 rounded-lg border border-input bg-card px-2 text-xs outline-none focus-visible:border-ring"
        :disabled="pending"
        @change="handleStatusChange"
      >
        <option v-for="option in PHASE_STATUS_OPTIONS" :key="option.value" :value="option.value">
          {{ option.label }}
        </option>
      </select>

      <div class="flex items-center gap-1">
        <Button
          variant="ghost"
          size="icon"
          class="size-8"
          title="上移"
          :disabled="pending || !canMoveUp"
          @click="emit('move', -1)"
        >
          <ChevronUp />
        </Button>
        <Button
          variant="ghost"
          size="icon"
          class="size-8"
          title="下移"
          :disabled="pending || !canMoveDown"
          @click="emit('move', 1)"
        >
          <ChevronDown />
        </Button>
        <Button
          v-if="!deleteConfirm"
          variant="ghost"
          size="icon"
          class="size-8 text-muted-foreground hover:text-destructive"
          title="删除阶段"
          :disabled="pending"
          @click="deleteConfirm = true"
        >
          <Trash2 />
        </Button>
      </div>
    </div>

    <div
      v-if="deleteConfirm"
      class="mt-2 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-1.5 text-xs"
    >
      <span>删除阶段不会删除关联任务，任务会保留在项目中。</span>
      <span class="flex gap-2">
        <Button variant="ghost" size="sm" :disabled="pending" @click="deleteConfirm = false">
          取消
        </Button>
        <Button variant="destructive" size="sm" :disabled="pending" @click="emit('delete')">
          确认删除
        </Button>
      </span>
    </div>
  </div>
</template>
