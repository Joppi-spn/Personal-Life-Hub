<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import {
  DialogContent,
  DialogDescription,
  DialogOverlay,
  DialogPortal,
  DialogRoot,
  DialogTitle,
} from "reka-ui";
import { AlertTriangle, Play, X } from "lucide-vue-next";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { toAppError } from "@/lib/errors";
import { useTimerStore } from "@/stores/timer";

const timer = useTimerStore();

const fieldClass =
  "flex h-9 w-full min-w-0 rounded-lg border border-input bg-card px-3 py-1 text-sm text-foreground outline-none transition-colors placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/25";

interface FormState {
  title: string;
  taskId: string | null;
  categoryId: string;
  learningTopicId: string;
  projectId: string;
  projectPhaseId: string;
}

const form = reactive<FormState>({
  title: "",
  taskId: null,
  categoryId: "",
  learningTopicId: "",
  projectId: "",
  projectPhaseId: "",
});
const conflictAction = ref<"pause" | "stop">("pause");
const pending = ref(false);
const localError = ref("");

const hasConflict = computed(() => Boolean(timer.activeSession));

const selectedCategory = computed(() =>
  form.categoryId ? timer.categoriesById.get(form.categoryId) ?? null : null,
);
const isLearningCategory = computed(
  () => selectedCategory.value?.categoryType === "learning",
);

const topicOptions = computed(() => {
  if (!isLearningCategory.value) return [];
  return timer.learningTopics.filter(
    (topic) => !topic.isArchived || topic.id === form.learningTopicId,
  );
});

const projectOptions = computed(() => timer.projects);

const phaseOptions = computed(() => {
  if (!form.projectId) return [];
  return timer.projectPhases.filter((phase) => phase.projectId === form.projectId);
});

watch(
  () => timer.startOpen,
  (open) => {
    if (!open) return;
    const preset = timer.startPreset;
    form.title = preset?.title ?? "";
    form.taskId = preset?.taskId ?? null;
    form.categoryId = preset?.categoryId ?? "";
    form.learningTopicId = preset?.learningTopicId ?? "";
    form.projectId = preset?.projectId ?? "";
    form.projectPhaseId = preset?.projectPhaseId ?? "";
    conflictAction.value = "pause";
    localError.value = "";
  },
);

watch(
  () => form.categoryId,
  () => {
    if (timer.categories.length > 0 && !isLearningCategory.value) {
      form.learningTopicId = "";
    }
  },
);

watch(
  () => form.projectId,
  () => {
    if (
      timer.projectPhases.length > 0 &&
      form.projectPhaseId &&
      !phaseOptions.value.some((phase) => phase.id === form.projectPhaseId)
    ) {
      form.projectPhaseId = "";
    }
  },
);

async function submit() {
  const title = form.title.trim();
  if (!title) {
    localError.value = "活动名称不能为空";
    return;
  }
  if (!form.categoryId) {
    localError.value = "开始新活动前必须选择活动分类";
    return;
  }

  pending.value = true;
  localError.value = "";

  try {
    const active = timer.activeSession;
    if (active) {
      if (conflictAction.value === "pause") {
        await timer.pause(null);
      } else {
        await timer.stop(active.session.id);
      }
    }

    await timer.start({
      title,
      taskId: form.taskId,
      categoryId: form.categoryId,
      learningTopicId: isLearningCategory.value && form.learningTopicId
        ? form.learningTopicId
        : null,
      projectId: form.projectId || null,
      projectPhaseId: form.projectPhaseId || null,
    });
  } catch (error) {
    localError.value = toAppError(error).message;
  } finally {
    pending.value = false;
  }
}

function close() {
  if (pending.value) return;
  timer.closeStart();
}
</script>

<template>
  <DialogRoot :open="timer.startOpen" @update:open="(value) => !value && close()">
    <DialogPortal>
      <DialogOverlay
        class="fixed inset-0 z-40 bg-foreground/20 backdrop-blur-[1px] data-[state=open]:animate-in data-[state=open]:fade-in-0"
      />
      <DialogContent
        class="fixed left-1/2 top-1/2 z-50 max-h-[90vh] w-[calc(100%-2rem)] max-w-[460px] -translate-x-1/2 -translate-y-1/2 overflow-y-auto rounded-xl border border-border bg-card p-5 shadow-2xl outline-none data-[state=open]:animate-in data-[state=open]:fade-in-0"
      >
        <div class="flex items-start justify-between gap-3">
          <div>
            <DialogTitle class="text-base font-semibold">开始计时</DialogTitle>
            <DialogDescription class="mt-1 text-xs text-muted-foreground">
              每次开始都会创建新的计时记录；同一时间只能有一个运行中的活动。
            </DialogDescription>
          </div>
          <Button variant="ghost" size="icon" title="关闭" :disabled="pending" @click="close">
            <X />
          </Button>
        </div>

        <p
          v-if="hasConflict && timer.activeSession"
          class="mt-3 flex gap-2 rounded-lg border border-warning/40 bg-warning/10 px-3 py-2 text-xs"
        >
          <AlertTriangle class="mt-0.5 size-4 shrink-0 text-warning" />
          <span>
            当前正在运行「{{ timer.activeSession.session.title }}」。不会自动切换，
            请先选择暂停或结束它。
          </span>
        </p>

        <div v-if="hasConflict" class="mt-3 grid grid-cols-2 gap-2">
          <button
            type="button"
            class="rounded-lg border px-3 py-2 text-left text-xs transition-colors"
            :class="
              conflictAction === 'pause'
                ? 'border-primary bg-accent/40 font-medium text-accent-foreground'
                : 'border-border hover:border-primary/40'
            "
            @click="conflictAction = 'pause'"
          >
            暂停当前活动
            <span class="mt-0.5 block text-[11px] text-muted-foreground">保留进度，稍后可恢复</span>
          </button>
          <button
            type="button"
            class="rounded-lg border px-3 py-2 text-left text-xs transition-colors"
            :class="
              conflictAction === 'stop'
                ? 'border-primary bg-accent/40 font-medium text-accent-foreground'
                : 'border-border hover:border-primary/40'
            "
            @click="conflictAction = 'stop'"
          >
            结束当前活动
            <span class="mt-0.5 block text-[11px] text-muted-foreground">保存记录后开始新的活动</span>
          </button>
        </div>

        <div class="mt-4 space-y-3">
          <div class="grid gap-1.5">
            <label for="timer-title" class="text-xs font-medium text-muted-foreground">
              活动名称
            </label>
            <Input id="timer-title" v-model="form.title" placeholder="例如：复习计算机网络" />
            <p v-if="form.taskId" class="text-[11px] text-muted-foreground">
              已带入任务关联的分类、项目与学习方向，可继续调整。
            </p>
          </div>

          <div class="grid gap-1.5">
            <label for="timer-category" class="text-xs font-medium text-muted-foreground">
              活动分类（必选）
            </label>
            <select id="timer-category" v-model="form.categoryId" :class="fieldClass">
              <option value="" disabled>请选择活动分类</option>
              <option
                v-for="category in timer.categories"
                :key="category.id"
                :value="category.id"
              >
                {{ category.isArchived ? `${category.name}（已归档）` : category.name }}
              </option>
            </select>
            <p v-if="timer.referenceError" class="text-[11px] text-destructive">
              {{ timer.referenceError }}
            </p>
          </div>

          <div v-if="isLearningCategory" class="grid gap-1.5">
            <label for="timer-topic" class="text-xs font-medium text-muted-foreground">
              学习方向（可选）
            </label>
            <select id="timer-topic" v-model="form.learningTopicId" :class="fieldClass">
              <option value="">不关联学习方向</option>
              <option v-for="topic in topicOptions" :key="topic.id" :value="topic.id">
                {{ topic.isArchived ? `${topic.name}（已归档）` : topic.name }}
              </option>
            </select>
          </div>

          <div class="grid gap-2 sm:grid-cols-2">
            <div class="grid gap-1.5">
              <label for="timer-project" class="text-xs font-medium text-muted-foreground">
                关联项目（可选）
              </label>
              <select id="timer-project" v-model="form.projectId" :class="fieldClass">
                <option value="">不关联项目</option>
                <option v-for="project in projectOptions" :key="project.id" :value="project.id">
                  {{ project.status === "archived" ? `${project.name}（已归档）` : project.name }}
                </option>
              </select>
            </div>
            <div class="grid gap-1.5">
              <label for="timer-phase" class="text-xs font-medium text-muted-foreground">
                项目阶段（可选）
              </label>
              <select
                id="timer-phase"
                v-model="form.projectPhaseId"
                :class="fieldClass"
                :disabled="!form.projectId"
              >
                <option value="">不指定阶段</option>
                <option v-for="phase in phaseOptions" :key="phase.id" :value="phase.id">
                  {{ phase.name }}
                </option>
              </select>
            </div>
          </div>
        </div>

        <p v-if="localError" class="mt-3 text-xs text-destructive">{{ localError }}</p>

        <div class="mt-4 flex justify-end gap-2">
          <Button variant="ghost" :disabled="pending" @click="close">取消</Button>
          <Button :disabled="pending" @click="submit">
            <Play />
            {{ pending ? "处理中…" : hasConflict ? "按所选处理并开始" : "开始计时" }}
          </Button>
        </div>
      </DialogContent>
    </DialogPortal>
  </DialogRoot>
</template>
