<script setup lang="ts">
import { computed, ref } from "vue";
import { Archive, Flag, Pencil, Plus, Trash2 } from "lucide-vue-next";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  goalStatusMeta,
  LEARNING_GOAL_STATUS_OPTIONS,
  LEARNING_MILESTONE_STATUS_OPTIONS,
  milestoneStatusMeta,
} from "@/lib/learning";
import { formatDueDate } from "@/lib/task";
import type {
  LearningGoal,
  LearningGoalStatus,
  LearningMilestone,
  LearningMilestoneStatus,
} from "@/types/ipc";

const props = defineProps<{
  goal: LearningGoal;
  milestones: LearningMilestone[];
  pending: boolean;
}>();

const emit = defineEmits<{
  update: [
    changes: {
      title?: string;
      description?: string | null;
      startDate?: string | null;
      targetDate?: string | null;
      status?: LearningGoalStatus;
    },
  ];
  archive: [];
  createMilestone: [title: string];
  updateMilestone: [milestone: LearningMilestone, changes: { title?: string; status?: LearningMilestoneStatus }];
  deleteMilestone: [milestone: LearningMilestone];
}>();

const editing = ref(false);
const editTitle = ref("");
const editDescription = ref("");
const editStartDate = ref("");
const editTargetDate = ref("");
const editStatus = ref<LearningGoalStatus>("not_started");
const archiveConfirm = ref(false);
const milestoneTitle = ref("");
const milestoneError = ref("");
const deletingMilestoneId = ref<string | null>(null);

const meta = computed(() => goalStatusMeta(props.goal.status));
const archived = computed(() => props.goal.status === "archived");
const completedMilestones = computed(
  () => props.milestones.filter((item) => item.status === "completed").length,
);

function startEdit() {
  editTitle.value = props.goal.title;
  editDescription.value = props.goal.description ?? "";
  editStartDate.value = props.goal.startDate ?? "";
  editTargetDate.value = props.goal.targetDate ?? "";
  editStatus.value = props.goal.status;
  editing.value = true;
}

function cancelEdit() {
  editing.value = false;
}

function submitEdit() {
  const title = editTitle.value.trim();
  if (!title) return;

  emit("update", {
    title,
    description: editDescription.value.trim() ? editDescription.value.trim() : null,
    startDate: editStartDate.value || null,
    targetDate: editTargetDate.value || null,
    status: editStatus.value,
  });
  editing.value = false;
}

function changeStatus(event: Event) {
  emit("update", {
    status: (event.target as HTMLSelectElement).value as LearningGoalStatus,
  });
}

function changeMilestoneStatus(milestone: LearningMilestone, event: Event) {
  emit("updateMilestone", milestone, {
    status: (event.target as HTMLSelectElement).value as LearningMilestoneStatus,
  });
}

function addMilestone() {
  const title = milestoneTitle.value.trim();
  if (!title) {
    milestoneError.value = "里程碑名称不能为空";
    return;
  }
  milestoneError.value = "";
  emit("createMilestone", title);
  milestoneTitle.value = "";
}
</script>

<template>
  <div class="rounded-xl border border-border bg-card p-3">
    <div class="flex flex-wrap items-start justify-between gap-2">
      <div class="min-w-0">
        <div class="flex flex-wrap items-center gap-2">
          <p class="text-sm font-semibold" :class="archived ? 'text-muted-foreground' : ''">
            {{ goal.title }}
          </p>
          <span
            class="inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium"
            :class="meta.className"
          >
            {{ meta.label }}
          </span>
        </div>
        <p class="mt-1 text-xs text-muted-foreground">
          <span v-if="goal.startDate">开始 {{ formatDueDate(goal.startDate) }}</span>
          <span v-if="goal.startDate && goal.targetDate"> · </span>
          <span v-if="goal.targetDate">目标 {{ formatDueDate(goal.targetDate) }}</span>
          <span v-if="!goal.startDate && !goal.targetDate">未设置日期</span>
          <span> · 里程碑 {{ completedMilestones }}/{{ milestones.length }}</span>
        </p>
        <p v-if="goal.description" class="mt-1 whitespace-pre-wrap text-xs text-muted-foreground">
          {{ goal.description }}
        </p>
      </div>

      <div class="flex flex-wrap items-center gap-1.5">
        <select
          v-if="!archived"
          :value="goal.status"
          class="h-8 rounded-lg border border-input bg-card px-2 text-xs outline-none focus-visible:border-ring"
          :disabled="pending"
          @change="changeStatus"
        >
          <option v-for="option in LEARNING_GOAL_STATUS_OPTIONS" :key="option.value" :value="option.value">
            {{ option.label }}
          </option>
        </select>
        <Button v-if="!editing" variant="ghost" size="sm" :disabled="pending" @click="startEdit">
          <Pencil />
          编辑
        </Button>
        <Button
          v-if="!archived && !archiveConfirm"
          variant="ghost"
          size="sm"
          :disabled="pending"
          @click="archiveConfirm = true"
        >
          <Archive />
          归档
        </Button>
      </div>
    </div>

    <div v-if="editing" class="mt-3 grid gap-2 rounded-lg border border-border bg-muted/30 p-3">
      <div class="grid gap-1.5">
        <label class="text-xs text-muted-foreground">目标标题</label>
        <Input v-model="editTitle" class="h-9" :disabled="pending" />
      </div>
      <div class="grid gap-2 sm:grid-cols-2">
        <div class="grid gap-1.5">
          <label class="text-xs text-muted-foreground">开始日期（可选）</label>
          <input
            v-model="editStartDate"
            type="date"
            class="h-9 rounded-lg border border-input bg-card px-2 text-sm outline-none focus-visible:border-ring"
            :disabled="pending"
          />
        </div>
        <div class="grid gap-1.5">
          <label class="text-xs text-muted-foreground">目标日期（可选）</label>
          <input
            v-model="editTargetDate"
            type="date"
            class="h-9 rounded-lg border border-input bg-card px-2 text-sm outline-none focus-visible:border-ring"
            :disabled="pending"
          />
        </div>
      </div>
      <div class="grid gap-1.5">
        <label class="text-xs text-muted-foreground">目标说明（可选）</label>
        <textarea
          v-model="editDescription"
          rows="2"
          class="w-full resize-none rounded-lg border border-input bg-card px-3 py-2 text-sm outline-none focus-visible:border-ring"
          :disabled="pending"
        />
      </div>
      <div class="grid gap-1.5">
        <label class="text-xs text-muted-foreground">目标状态</label>
        <select
          v-model="editStatus"
          class="h-9 rounded-lg border border-input bg-card px-2 text-sm outline-none focus-visible:border-ring"
          :disabled="pending"
        >
          <option v-for="option in LEARNING_GOAL_STATUS_OPTIONS" :key="option.value" :value="option.value">
            {{ option.label }}
          </option>
        </select>
      </div>
      <div class="flex justify-end gap-2">
        <Button variant="ghost" size="sm" :disabled="pending" @click="cancelEdit">取消</Button>
        <Button size="sm" :disabled="pending" @click="submitEdit">保存目标</Button>
      </div>
    </div>

    <div v-if="archiveConfirm" class="mt-2 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-warning/40 bg-warning/10 px-3 py-2 text-xs">
      <span>归档目标不会删除里程碑或关联任务，历史记录继续保留。</span>
      <span class="flex gap-2">
        <Button variant="ghost" size="sm" :disabled="pending" @click="archiveConfirm = false">取消</Button>
        <Button size="sm" :disabled="pending" @click="archiveConfirm = false; emit('archive')">确认归档</Button>
      </span>
    </div>

    <div class="mt-3 border-t border-border pt-2">
      <p class="flex items-center gap-1 text-xs font-medium text-muted-foreground">
        <Flag class="size-3.5" />
        里程碑
      </p>

      <div class="mt-2 space-y-1.5">
        <div
          v-for="milestone in milestones"
          :key="milestone.id"
          class="flex flex-wrap items-center gap-2 rounded-lg border border-border px-2.5 py-1.5"
        >
          <span
            class="inline-flex shrink-0 items-center rounded-full px-2 py-0.5 text-xs font-medium"
            :class="milestoneStatusMeta(milestone.status).className"
          >
            {{ milestoneStatusMeta(milestone.status).label }}
          </span>
          <p class="min-w-0 flex-1 truncate text-xs">{{ milestone.title }}</p>
          <select
            v-if="!archived"
            :value="milestone.status"
            class="h-7 rounded-lg border border-input bg-card px-1.5 text-xs outline-none focus-visible:border-ring"
            :disabled="pending"
            @change="changeMilestoneStatus(milestone, $event)"
          >
            <option
              v-for="option in LEARNING_MILESTONE_STATUS_OPTIONS"
              :key="option.value"
              :value="option.value"
            >
              {{ option.label }}
            </option>
          </select>

          <template v-if="deletingMilestoneId === milestone.id">
            <Button variant="ghost" size="sm" :disabled="pending" @click="deletingMilestoneId = null">
              取消
            </Button>
            <Button
              variant="destructive"
              size="sm"
              :disabled="pending"
              @click="deletingMilestoneId = null; emit('deleteMilestone', milestone)"
            >
              确认删除
            </Button>
          </template>
          <Button
            v-else
            variant="ghost"
            size="icon"
            class="size-7 text-muted-foreground hover:text-destructive"
            title="删除里程碑"
            :disabled="pending"
            @click="deletingMilestoneId = milestone.id"
          >
            <Trash2 />
          </Button>
        </div>

        <p v-if="milestones.length === 0" class="text-xs text-muted-foreground">
          还没有里程碑。里程碑由你自定义，软件不自动生成或判断掌握程度。
        </p>
      </div>

      <div v-if="!archived" class="mt-2 flex flex-wrap items-center gap-2">
        <Input
          v-model="milestoneTitle"
          class="h-8 min-w-[9rem] flex-1"
          placeholder="新增里程碑，例如：读完第三章"
          :disabled="pending"
          @keydown.enter.prevent="addMilestone"
        />
        <Button variant="outline" size="sm" :disabled="pending" @click="addMilestone">
          <Plus />
          添加
        </Button>
      </div>
      <p v-if="milestoneError" class="mt-1 text-xs text-destructive">{{ milestoneError }}</p>
    </div>
  </div>
</template>
