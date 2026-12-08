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
import { CalendarClock, ChevronDown, Eraser, FolderKanban, Repeat, X } from "lucide-vue-next";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import ReminderSection from "@/components/tasks/ReminderSection.vue";
import {
  composeScheduledUtc,
  decodeWeekdaysMask,
  encodeWeekdaysMask,
  formatRecurrence,
  parseScheduledLocal,
  toLocalDateKey,
  WEEKDAY_OPTIONS,
} from "@/lib/task";
import type {
  ActivityCategory,
  LearningTopic,
  Project,
  ProjectPhase,
  RecurrenceRule,
  RecurrenceRuleInput,
  Task,
  TaskCreateInput,
  TaskPanelDraft,
  TaskPanelSubmit,
  TaskUpdateInput,
} from "@/types/ipc";

const props = defineProps<{
  open: boolean;
  task: Task | null;
  recurrenceRule: RecurrenceRule | null;
  categories: ActivityCategory[];
  learningTopics: LearningTopic[];
  projects: Project[];
  projectPhases: ProjectPhase[];
  saving: boolean;
  errorMessage: string;
  /** 快速输入解析出的初始值；仅在新建任务时生效，不改变保存流程。 */
  draft?: TaskPanelDraft | null;
}>();

const emit = defineEmits<{
  "update:open": [value: boolean];
  submit: [payload: TaskPanelSubmit];
}>();

type RepeatOption = "none" | "daily" | "weekly";
type EditScope = "instance" | "rule";

interface FormState {
  title: string;
  description: string;
  categoryId: string;
  learningTopicId: string;
  projectId: string;
  projectPhaseId: string;
  dueDate: string;
  scheduleDate: string;
  scheduleTime: string;
  duration: string;
  repeat: RepeatOption;
  weekdays: number[];
  repeatStartDate: string;
  repeatEndDate: string;
  editScope: EditScope;
}

const fieldClass =
  "flex h-9 w-full min-w-0 rounded-lg border border-input bg-card px-3 py-1 text-sm text-foreground outline-none transition-colors placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/25";

const blankForm: FormState = {
  title: "",
  description: "",
  categoryId: "",
  learningTopicId: "",
  projectId: "",
  projectPhaseId: "",
  dueDate: "",
  scheduleDate: "",
  scheduleTime: "",
  duration: "",
  repeat: "none",
  weekdays: [],
  repeatStartDate: "",
  repeatEndDate: "",
  editScope: "instance",
};

const form = reactive<FormState>({ ...blankForm });
const localError = ref("");
const discardConfirm = ref(false);
const showMore = ref(false);
const initialSnapshot = ref("");

function snapshot(): string {
  return JSON.stringify(form);
}

function isDirty(): boolean {
  return snapshot() !== initialSnapshot.value;
}

const isRecurringInstance = computed(() => Boolean(props.task?.recurrenceRuleId));
const isRuleMode = computed(() => isRecurringInstance.value && form.editScope === "rule");
const isNewRecurring = computed(() => props.task === null && form.repeat !== "none");
const usesRecurrence = computed(() => isRecurringInstance.value || isNewRecurring.value);
/** 重复任务不固定执行时间，隐藏截止日期与时间块。 */
const showSchedule = computed(() => !usesRecurrence.value);

function initialize() {
  const task = props.task;
  const rule = props.recurrenceRule;
  const draft = task === null ? props.draft ?? null : null;
  const schedule = parseScheduledLocal(task?.scheduledStartAt ?? null);
  const today = toLocalDateKey();

  Object.assign(form, {
    title: task?.title ?? draft?.title ?? "",
    description: task?.description ?? "",
    categoryId: task?.categoryId ?? "",
    learningTopicId: task?.learningTopicId ?? "",
    projectId: task?.projectId ?? "",
    projectPhaseId: task?.projectPhaseId ?? "",
    dueDate: task?.dueDate ?? "",
    scheduleDate: schedule.date || draft?.scheduleDate || "",
    scheduleTime: schedule.time || draft?.scheduleTime || "",
    duration:
      task?.estimatedDurationMinutes
        ? String(task.estimatedDurationMinutes)
        : draft?.durationMinutes
          ? String(draft.durationMinutes)
          : "",
    repeat: task?.recurrenceRuleId
      ? (rule?.frequency ?? "daily")
      : "none",
    weekdays: rule ? decodeWeekdaysMask(rule.weekdaysMask) : [],
    repeatStartDate: rule?.startDate ?? today,
    repeatEndDate: rule?.endDate ?? "",
    editScope: "instance",
  } satisfies FormState);

  showMore.value = Boolean(task?.description);
  localError.value = "";
  discardConfirm.value = false;
  initialSnapshot.value = snapshot();
}

watch(
  () => [props.open, props.task?.id, props.draft] as const,
  ([open]) => {
    if (open) initialize();
  },
  { immediate: true },
);

const selectableCategories = computed(() => {
  const active = props.categories.filter((item) => !item.isArchived);
  const currentId = props.task?.categoryId;
  if (!currentId || active.some((item) => item.id === currentId)) {
    return active;
  }
  const archived = props.categories.find((item) => item.id === currentId);
  return archived ? [...active, archived] : active;
});

const selectableTopics = computed(() => {
  const active = props.learningTopics.filter((item) => !item.isArchived);
  const currentId = props.task?.learningTopicId;
  if (!currentId || active.some((item) => item.id === currentId)) {
    return active;
  }
  const archived = props.learningTopics.find((item) => item.id === currentId);
  return archived ? [...active, archived] : active;
});

const selectedCategory = computed(
  () => props.categories.find((item) => item.id === form.categoryId) ?? null,
);

/** 分类已被删除或不在引用数据中时，明确提示用户重新选择。 */
const missingCategory = computed(
  () => Boolean(form.categoryId) && selectedCategory.value === null,
);

const showLearningTopic = computed(() => selectedCategory.value?.categoryType === "learning");

watch(
  () => form.categoryId,
  () => {
    if (!showLearningTopic.value) {
      form.learningTopicId = "";
    }
  },
);

// 项目与阶段：阶段选项只来自当前项目，切换项目时清除失效的阶段选择。
const selectedProject = computed(
  () => props.projects.find((item) => item.id === form.projectId) ?? null,
);

const missingProject = computed(
  () => Boolean(form.projectId) && selectedProject.value === null,
);

const projectPhaseOptions = computed(() => {
  if (!form.projectId) return [];
  return props.projectPhases
    .filter((phase) => phase.projectId === form.projectId)
    .sort((left, right) => left.sortOrder - right.sortOrder);
});

const missingPhase = computed(
  () =>
    Boolean(form.projectPhaseId) &&
    !projectPhaseOptions.value.some((phase) => phase.id === form.projectPhaseId),
);

watch(
  () => form.projectId,
  () => {
    if (
      form.projectPhaseId &&
      !projectPhaseOptions.value.some((phase) => phase.id === form.projectPhaseId)
    ) {
      form.projectPhaseId = "";
    }
  },
);

const hasAnyScheduleInput = computed(
  () => Boolean(form.scheduleDate || form.scheduleTime || String(form.duration).trim()),
);

/** 预计时长保持字符串存储，避免 number 输入框被 Vue 自动转换为数字后破坏空值判断。 */
function handleDurationInput(event: Event) {
  form.duration = (event.target as HTMLInputElement).value;
}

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

function clearSchedule() {
  form.dueDate = "";
  form.scheduleDate = "";
  form.scheduleTime = "";
  form.duration = "";
  localError.value = "";
}

function toggleWeekday(day: number) {
  form.weekdays = form.weekdays.includes(day)
    ? form.weekdays.filter((item) => item !== day)
    : [...form.weekdays, day].sort((left, right) => left - right);
}

const currentRuleLabel = computed(() => formatRecurrence(props.recurrenceRule));

function validate(): string | null {
  if (!form.title.trim()) {
    return "任务名称不能为空";
  }

  if (isNewRecurring.value || isRuleMode.value) {
    if (!form.repeatStartDate) {
      return "重复规则需要开始日期";
    }
    if (form.repeatEndDate && form.repeatEndDate < form.repeatStartDate) {
      return "结束日期不能早于开始日期";
    }
    if (form.repeat === "weekly" && form.weekdays.length === 0) {
      return "每周重复至少需要选择一个星期";
    }
  }

  if (showSchedule.value) {
    if (hasAnyScheduleInput.value) {
      if (!form.scheduleDate || !form.scheduleTime || !String(form.duration).trim()) {
        return "时间块需要同时填写执行日期、开始时间和预计时长";
      }
      const minutes = Number(form.duration);
      if (!Number.isFinite(minutes) || minutes <= 0 || !Number.isInteger(minutes)) {
        return "预计时长必须是大于 0 的整数分钟";
      }
    }
  }

  return null;
}

function buildTaskCreateInput(): TaskCreateInput {
  const hasTimeBlock = Boolean(
    form.scheduleDate && form.scheduleTime && String(form.duration).trim(),
  );

  return {
    title: form.title.trim(),
    description: form.description.trim() ? form.description.trim() : null,
    categoryId: form.categoryId || null,
    learningTopicId: showLearningTopic.value ? form.learningTopicId || null : null,
    projectId: form.projectId || null,
    projectPhaseId: form.projectId ? form.projectPhaseId || null : null,
    dueDate: form.dueDate || null,
    scheduledStartAt: hasTimeBlock
      ? composeScheduledUtc(form.scheduleDate, form.scheduleTime)
      : null,
    estimatedDurationMinutes: hasTimeBlock ? Math.trunc(Number(form.duration)) : null,
    recurrenceRuleId: null,
    occurrenceDate: null,
    sortOrder: null,
  };
}

function buildTaskUpdateInput(): TaskUpdateInput {
  const task = props.task;
  const hasTimeBlock = Boolean(
    form.scheduleDate && form.scheduleTime && String(form.duration).trim(),
  );

  return {
    title: form.title.trim(),
    description: form.description.trim() ? form.description.trim() : null,
    categoryId: form.categoryId || null,
    learningTopicId: showLearningTopic.value ? form.learningTopicId || null : null,
    projectId: form.projectId || null,
    projectPhaseId: form.projectId ? form.projectPhaseId || null : null,
    dueDate: form.dueDate || null,
    scheduledStartAt: hasTimeBlock
      ? composeScheduledUtc(form.scheduleDate, form.scheduleTime)
      : null,
    estimatedDurationMinutes: hasTimeBlock ? Math.trunc(Number(form.duration)) : null,
    sortOrder: task?.sortOrder ?? null,
  };
}

function buildRecurrenceInput(base: RecurrenceRule | null): RecurrenceRuleInput {
  const weekly = form.repeat === "weekly";

  return {
    title: form.title.trim(),
    description: form.description.trim() ? form.description.trim() : null,
    frequency: weekly ? "weekly" : "daily",
    weekdaysMask: weekly ? encodeWeekdaysMask(form.weekdays) : null,
    startDate: form.repeatStartDate,
    endDate: form.repeatEndDate || null,
    categoryId: form.categoryId || null,
    learningTopicId: showLearningTopic.value ? form.learningTopicId || null : null,
    projectId: form.projectId || null,
    projectPhaseId: form.projectId ? form.projectPhaseId || null : null,
    estimatedDurationMinutes: base?.estimatedDurationMinutes ?? null,
    isActive: base?.isActive ?? true,
  };
}

function handleSubmit() {
  const message = validate();
  localError.value = message ?? "";
  if (message) return;

  if (props.task === null) {
    if (form.repeat === "none") {
      emit("submit", { kind: "create-task", taskInput: buildTaskCreateInput() });
    } else {
      emit("submit", {
        kind: "create-recurrence",
        recurrenceInput: buildRecurrenceInput(null),
      });
    }
    return;
  }

  if (isRuleMode.value && props.task.recurrenceRuleId) {
    emit("submit", {
      kind: "update-recurrence",
      recurrenceId: props.task.recurrenceRuleId,
      recurrenceInput: buildRecurrenceInput(props.recurrenceRule),
    });
    return;
  }

  emit("submit", {
    kind: "update-task",
    taskId: props.task.id,
    taskInput: buildTaskUpdateInput(),
  });
}

function handleOpenChange(next: boolean) {
  if (next) {
    emit("update:open", true);
    return;
  }
  if (isDirty()) {
    discardConfirm.value = true;
    return;
  }
  emit("update:open", false);
}

function discardAndClose() {
  discardConfirm.value = false;
  emit("update:open", false);
}
</script>

<template>
  <DialogRoot :open="open" @update:open="handleOpenChange">
    <DialogPortal>
      <DialogOverlay
        class="fixed inset-0 z-40 bg-foreground/25 backdrop-blur-[1px] data-[state=open]:animate-in data-[state=open]:fade-in-0 data-[state=closed]:animate-out data-[state=closed]:fade-out-0"
      />
      <DialogContent
        class="fixed right-0 top-0 z-50 flex h-full w-full max-w-[520px] flex-col border-l border-border bg-card shadow-2xl outline-none data-[state=open]:animate-in data-[state=open]:slide-in-from-right data-[state=closed]:animate-out data-[state=closed]:slide-out-to-right"
      >
        <header class="flex items-start justify-between gap-3 border-b border-border px-5 py-4">
          <div class="space-y-1">
            <DialogTitle class="text-base font-semibold">
              {{ task ? "编辑任务" : "新建任务" }}
            </DialogTitle>
            <DialogDescription class="text-xs text-muted-foreground">
              只填任务名称即可保存到 Inbox；重复任务按发生日期生成独立实例，不固定执行时间。
            </DialogDescription>
          </div>
          <Button
            variant="ghost"
            size="icon"
            title="关闭"
            class="-mr-1 -mt-1"
            @click="handleOpenChange(false)"
          >
            <X />
          </Button>
        </header>

        <div class="min-h-0 flex-1 space-y-5 overflow-y-auto px-5 py-4">
          <p
            v-if="errorMessage"
            class="rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs leading-relaxed text-destructive"
          >
            {{ errorMessage }}
          </p>

          <div
            v-if="discardConfirm"
            class="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-warning/40 bg-warning/10 px-3 py-2 text-xs"
          >
            <span>有未保存的修改，确定放弃吗？</span>
            <span class="flex gap-2">
              <Button variant="ghost" size="sm" @click="discardConfirm = false">继续编辑</Button>
              <Button variant="destructive" size="sm" @click="discardAndClose">放弃修改</Button>
            </span>
          </div>

          <p
            v-if="task === null && draft"
            class="rounded-lg border border-border bg-muted/40 px-3 py-2 text-xs leading-relaxed text-muted-foreground"
          >
            来自快速输入：<span class="text-foreground">{{ draft.rawText }}</span>。
            已识别字段可直接修改，缺少的字段补充完整后再保存；未点击保存不会创建任务。
          </p>

          <section class="space-y-2">
            <label for="task-title" class="text-xs font-medium text-muted-foreground">
              任务名称
            </label>
            <Input
              id="task-title"
              v-model="form.title"
              class="h-10"
              placeholder="例如：每天背单词"
              @keydown.enter.prevent="handleSubmit"
            />
          </section>

          <!-- 重复设置：新建任务选择是否重复；已有重复实例选择修改范围 -->
          <section
            v-if="task === null || isRecurringInstance"
            class="space-y-3 border-t border-border pt-4"
          >
            <h3 class="flex items-center gap-1.5 text-sm font-medium">
              <Repeat class="size-4 text-primary" />
              重复
            </h3>

            <template v-if="task === null">
              <div class="grid gap-2">
                <label for="task-repeat" class="text-xs font-medium text-muted-foreground">
                  重复方式
                </label>
                <select id="task-repeat" v-model="form.repeat" :class="fieldClass">
                  <option value="none">不重复</option>
                  <option value="daily">每天重复</option>
                  <option value="weekly">每周重复</option>
                </select>
              </div>

              <div v-if="form.repeat !== 'none'" class="space-y-3 rounded-xl border border-border bg-muted/40 p-3">
                <div v-if="form.repeat === 'weekly'" class="grid gap-1.5">
                  <span class="text-xs text-muted-foreground">重复星期（至少选择一天）</span>
                  <div class="flex flex-wrap gap-1.5">
                    <button
                      v-for="option in WEEKDAY_OPTIONS"
                      :key="option.value"
                      type="button"
                      class="rounded-lg border px-2.5 py-1 text-xs transition-colors"
                      :class="
                        form.weekdays.includes(option.value)
                          ? 'border-primary bg-primary/10 font-medium text-primary'
                          : 'border-input text-muted-foreground hover:bg-muted'
                      "
                      @click="toggleWeekday(option.value)"
                    >
                      {{ option.label }}
                    </button>
                  </div>
                </div>

                <div class="grid gap-3 sm:grid-cols-2">
                  <div class="grid gap-1.5">
                    <label for="task-repeat-start" class="text-xs text-muted-foreground">
                      开始日期
                    </label>
                    <input
                      id="task-repeat-start"
                      v-model="form.repeatStartDate"
                      type="date"
                      :class="fieldClass"
                    />
                  </div>
                  <div class="grid gap-1.5">
                    <label for="task-repeat-end" class="text-xs text-muted-foreground">
                      结束日期（可选）
                    </label>
                    <input
                      id="task-repeat-end"
                      v-model="form.repeatEndDate"
                      type="date"
                      :class="fieldClass"
                    />
                  </div>
                </div>

                <p class="text-xs text-muted-foreground">
                  重复任务不固定执行时间，无需填写开始时间或预计时长。每个发生日期生成一条独立实例。
                </p>
              </div>
            </template>

            <template v-else>
              <div class="grid gap-1.5">
                <span class="text-xs font-medium text-muted-foreground">修改范围</span>
                <div class="inline-flex w-fit rounded-lg border border-border bg-muted/40 p-1">
                  <button
                    type="button"
                    class="rounded-md px-3 py-1 text-xs transition-colors"
                    :class="
                      form.editScope === 'instance'
                        ? 'bg-primary font-medium text-primary-foreground'
                        : 'text-muted-foreground hover:text-foreground'
                    "
                    @click="form.editScope = 'instance'"
                  >
                    仅修改本次
                  </button>
                  <button
                    type="button"
                    class="rounded-md px-3 py-1 text-xs transition-colors"
                    :class="
                      form.editScope === 'rule'
                        ? 'bg-primary font-medium text-primary-foreground'
                        : 'text-muted-foreground hover:text-foreground'
                    "
                    @click="form.editScope = 'rule'"
                  >
                    修改重复规则
                  </button>
                </div>
              </div>

              <p v-if="!isRuleMode" class="text-xs text-muted-foreground">
                当前重复规则：{{ currentRuleLabel }}。仅修改本次只影响这条实例，不改动规则和其他日期。
              </p>

              <template v-else>
                <div class="grid gap-2">
                  <label for="task-repeat-mode" class="text-xs font-medium text-muted-foreground">
                    重复方式
                  </label>
                  <select id="task-repeat-mode" v-model="form.repeat" :class="fieldClass">
                    <option value="daily">每天重复</option>
                    <option value="weekly">每周重复</option>
                  </select>
                </div>

                <div v-if="form.repeat === 'weekly'" class="grid gap-1.5">
                  <span class="text-xs text-muted-foreground">重复星期（至少选择一天）</span>
                  <div class="flex flex-wrap gap-1.5">
                    <button
                      v-for="option in WEEKDAY_OPTIONS"
                      :key="option.value"
                      type="button"
                      class="rounded-lg border px-2.5 py-1 text-xs transition-colors"
                      :class="
                        form.weekdays.includes(option.value)
                          ? 'border-primary bg-primary/10 font-medium text-primary'
                          : 'border-input text-muted-foreground hover:bg-muted'
                      "
                      @click="toggleWeekday(option.value)"
                    >
                      {{ option.label }}
                    </button>
                  </div>
                </div>

                <div class="grid gap-3 sm:grid-cols-2">
                  <div class="grid gap-1.5">
                    <label for="task-rule-start" class="text-xs text-muted-foreground">
                      开始日期
                    </label>
                    <input
                      id="task-rule-start"
                      v-model="form.repeatStartDate"
                      type="date"
                      :class="fieldClass"
                    />
                  </div>
                  <div class="grid gap-1.5">
                    <label for="task-rule-end" class="text-xs text-muted-foreground">
                      结束日期（可选）
                    </label>
                    <input
                      id="task-rule-end"
                      v-model="form.repeatEndDate"
                      type="date"
                      :class="fieldClass"
                    />
                  </div>
                </div>

                <p class="rounded-lg border border-warning/40 bg-warning/10 px-3 py-2 text-xs leading-relaxed">
                  修改规则只影响尚未生成的未来实例；本次及已生成的实例保留原内容。停用规则后既有实例也会保留。
                </p>
              </template>
            </template>
          </section>

          <section v-if="showSchedule" class="space-y-3 border-t border-border pt-4">
            <div class="flex items-center justify-between">
              <h3 class="flex items-center gap-1.5 text-sm font-medium">
                <CalendarClock class="size-4 text-primary" />
                任务安排
              </h3>
              <Button
                v-if="form.dueDate || hasAnyScheduleInput"
                variant="ghost"
                size="sm"
                @click="clearSchedule"
              >
                <Eraser />
                清除全部安排
              </Button>
            </div>

            <div class="grid gap-2">
              <label for="task-due-date" class="text-xs font-medium text-muted-foreground">
                截止日期（可选，不会占用时间轴）
              </label>
              <input id="task-due-date" v-model="form.dueDate" type="date" :class="fieldClass" />
            </div>

            <div class="rounded-xl border border-border bg-muted/40 p-3">
              <p class="mb-3 text-xs font-medium text-muted-foreground">
                时间块（执行日期、开始时间、预计时长需完整填写）
              </p>
              <div class="grid gap-3 sm:grid-cols-2">
                <div class="grid gap-1.5">
                  <label for="task-schedule-date" class="text-xs text-muted-foreground">执行日期</label>
                  <input
                    id="task-schedule-date"
                    v-model="form.scheduleDate"
                    type="date"
                    :class="fieldClass"
                  />
                </div>
                <div class="grid gap-1.5">
                  <label for="task-schedule-time" class="text-xs text-muted-foreground">开始时间</label>
                  <input
                    id="task-schedule-time"
                    v-model="form.scheduleTime"
                    type="time"
                    :class="fieldClass"
                  />
                </div>
                <div class="grid gap-1.5 sm:col-span-2">
                  <label for="task-duration" class="text-xs text-muted-foreground">
                    预计时长（分钟）
                  </label>
                  <input
                    id="task-duration"
                    :value="form.duration"
                    type="number"
                    min="1"
                    step="1"
                    placeholder="例如：90"
                    :class="fieldClass"
                    @input="handleDurationInput"
                  />
                </div>
              </div>
            </div>

            <p
              v-if="hasAnyScheduleInput && (!form.scheduleDate || !form.scheduleTime || !String(form.duration).trim())"
              class="text-xs text-warning"
            >
              时间块还缺少字段：执行日期、开始时间和预计时长需同时填写。
            </p>
          </section>

          <section class="space-y-3 border-t border-border pt-4">
            <h3 class="text-sm font-medium">分类</h3>
            <div class="grid gap-2">
              <label for="task-category" class="text-xs font-medium text-muted-foreground">
                活动分类（可选）
              </label>
              <select id="task-category" v-model="form.categoryId" :class="fieldClass">
                <option value="">未选择分类</option>
                <option v-if="missingCategory" :value="form.categoryId" disabled>
                  已失效分类（请重新选择）
                </option>
                <option
                  v-for="category in selectableCategories"
                  :key="category.id"
                  :value="category.id"
                >
                  {{ categoryLabel(category) }}
                </option>
              </select>
              <p v-if="missingCategory" class="text-xs text-destructive">
                当前任务引用的分类已不存在，请重新选择后再保存。
              </p>
            </div>

            <div v-if="showLearningTopic" class="grid gap-2">
              <label for="task-topic" class="text-xs font-medium text-muted-foreground">
                学习方向（可选）
              </label>
              <select id="task-topic" v-model="form.learningTopicId" :class="fieldClass">
                <option value="">不指定学习方向</option>
                <option v-for="topic in selectableTopics" :key="topic.id" :value="topic.id">
                  {{ topicLabel(topic) }}
                </option>
              </select>
              <p v-if="selectableTopics.length === 0" class="text-xs text-muted-foreground">
                还没有学习方向，可先留空，稍后在学习档案中创建。
              </p>
            </div>
          </section>

          <section class="space-y-3 border-t border-border pt-4">
            <h3 class="flex items-center gap-1.5 text-sm font-medium">
              <FolderKanban class="size-4 text-primary" />
              项目
            </h3>

            <div class="grid gap-2">
              <label for="task-project" class="text-xs font-medium text-muted-foreground">
                关联项目（可选）
              </label>
              <select id="task-project" v-model="form.projectId" :class="fieldClass">
                <option value="">不关联项目</option>
                <option v-if="missingProject" :value="form.projectId" disabled>
                  已失效项目（请重新选择）
                </option>
                <option v-for="project in projects" :key="project.id" :value="project.id">
                  {{ projectLabel(project) }}
                </option>
              </select>
              <p v-if="missingProject" class="text-xs text-destructive">
                当前任务引用的项目已不存在，请重新选择后再保存。
              </p>
              <p v-if="projects.length === 0" class="text-xs text-muted-foreground">
                还没有项目，可先留空，稍后在项目管理中创建。
              </p>
            </div>

            <div class="grid gap-2">
              <label for="task-project-phase" class="text-xs font-medium text-muted-foreground">
                项目阶段（可选）
              </label>
              <select
                id="task-project-phase"
                v-model="form.projectPhaseId"
                :class="fieldClass"
                :disabled="!form.projectId"
              >
                <option value="">
                  {{ form.projectId ? "不指定阶段" : "先选择项目" }}
                </option>
                <option v-if="missingPhase" :value="form.projectPhaseId" disabled>
                  已失效阶段（请重新选择）
                </option>
                <option v-for="phase in projectPhaseOptions" :key="phase.id" :value="phase.id">
                  {{ phaseLabel(phase) }}
                </option>
              </select>
              <p v-if="missingPhase" class="text-xs text-destructive">
                当前任务引用的阶段已失效，请重新选择或留空。
              </p>
              <p
                v-else-if="form.projectId && projectPhaseOptions.length === 0"
                class="text-xs text-muted-foreground"
              >
                该项目还没有阶段，可在项目管理页添加；也可以只关联项目。
              </p>
            </div>

            <p class="text-xs text-muted-foreground">
              任务可以只关联项目；选择阶段时，阶段必须属于同一个项目。切换项目会清除不再有效的阶段选择。
            </p>
          </section>

          <ReminderSection :task-id="task?.id ?? null" :task-status="task?.status ?? null" :disabled="saving" />

          <section class="space-y-3 border-t border-border pt-4">
            <button
              type="button"
              class="flex w-full items-center justify-between text-sm font-medium"
              @click="showMore = !showMore"
            >
              更多设置
              <ChevronDown
                class="size-4 text-muted-foreground transition-transform"
                :class="showMore ? 'rotate-180' : ''"
              />
            </button>
            <div v-if="showMore" class="grid gap-2">
              <label for="task-description" class="text-xs font-medium text-muted-foreground">
                任务描述（可选）
              </label>
              <textarea
                id="task-description"
                v-model="form.description"
                rows="3"
                placeholder="补充说明、参考资料等"
                class="w-full resize-none rounded-lg border border-input bg-card px-3 py-2 text-sm outline-none transition-colors placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/25"
              />
            </div>
          </section>

          <p v-if="localError" class="text-xs text-destructive">{{ localError }}</p>
        </div>

        <footer class="flex items-center justify-end gap-2 border-t border-border px-5 py-3">
          <Button variant="ghost" :disabled="saving" @click="handleOpenChange(false)">取消</Button>
          <Button :disabled="saving" @click="handleSubmit">
            {{ saving ? "保存中…" : "保存任务" }}
          </Button>
        </footer>
      </DialogContent>
    </DialogPortal>
  </DialogRoot>
</template>
