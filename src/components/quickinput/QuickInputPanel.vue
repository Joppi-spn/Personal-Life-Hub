<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import {
  CalendarClock,
  ClipboardPaste,
  CornerDownLeft,
  Loader2,
  RefreshCw,
  Sparkles,
  TriangleAlert,
  XCircle,
} from "lucide-vue-next";
import { Button } from "@/components/ui/button";
import { todayKey } from "@/lib/clock";
import { toAppError } from "@/lib/errors";
import { formatDateLabel, formatMinutes } from "@/lib/task";
import { quickParseInput, scheduleImportCommit, scheduleImportPreview } from "@/services/ipc";
import type {
  QuickParseResult,
  ScheduleImportCommitItem,
  SchedulePreview,
} from "@/types/ipc";

/**
 * 全局快速输入入口（T06）。
 *
 * 单条输入只做本地规则解析和结果展示；粘贴时间表同样只解析预览，
 * 解析、重新解析、取消、关闭都不会创建任务，点击「导入所选日程」才写库。
 */

type Mode = "single" | "paste";

interface EditableScheduleItem {
  startTime: string;
  endTime: string;
  title: string;
  note: string;
  lineNumber: number;
  rawLine: string;
  duplicate: boolean;
  checked: boolean;
}

const emit = defineEmits<{
  close: [];
  confirm: [result: QuickParseResult];
  imported: [count: number];
}>();

const mode = ref<Mode>("single");

// ---------------------------------------------------------------------------
// 单条输入
// ---------------------------------------------------------------------------

const text = ref("");
const result = ref<QuickParseResult | null>(null);
const parsedText = ref("");
const parsing = ref(false);
const errorMessage = ref("");
const textarea = ref<HTMLTextAreaElement | null>(null);

onMounted(() => textarea.value?.focus());

/** 解析后用户又改了原句：必须重新解析，避免带着旧结果进入面板。 */
const isStale = computed(
  () => result.value !== null && text.value.trim() !== parsedText.value,
);

const fieldRows = computed(() => {
  const current = result.value;
  if (!current) return [];
  return [
    {
      label: "任务标题",
      value: current.title ?? "未识别",
      missing: !current.title,
    },
    {
      label: "执行日期",
      value: current.date ? formatDateLabel(current.date) : "未识别",
      missing: !current.date,
    },
    {
      label: "开始时间",
      value: current.startTime ?? "未识别",
      missing: !current.startTime,
    },
    {
      label: "预计时长",
      value:
        current.durationMinutes !== null
          ? formatMinutes(current.durationMinutes)
          : "未识别",
      missing: current.durationMinutes === null,
    },
  ];
});

async function handleParse() {
  const raw = text.value.trim();
  if (!raw) {
    errorMessage.value = "请先输入一句任务描述";
    result.value = null;
    return;
  }

  parsing.value = true;
  errorMessage.value = "";
  try {
    result.value = await quickParseInput(raw, todayKey());
    parsedText.value = raw;
  } catch (error) {
    result.value = null;
    errorMessage.value = toAppError(error).message;
  } finally {
    parsing.value = false;
  }
}

function handleConfirm() {
  if (!result.value || isStale.value) return;
  emit("confirm", result.value);
}

// ---------------------------------------------------------------------------
// 粘贴时间表
// ---------------------------------------------------------------------------

const fieldClass =
  "flex h-9 w-full min-w-0 rounded-lg border border-input bg-card px-3 py-1 text-sm text-foreground outline-none transition-colors placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/25";

const pasteText = ref("");
const pasteDate = ref(todayKey());
const preview = ref<SchedulePreview | null>(null);
const previewText = ref("");
const previewDate = ref("");
const pasteParsing = ref(false);
const pasteSubmitting = ref(false);
const pasteError = ref("");
const editableItems = ref<EditableScheduleItem[]>([]);

const pasteStale = computed(
  () =>
    preview.value !== null &&
    (pasteText.value.trim() !== previewText.value || pasteDate.value !== previewDate.value),
);

function minutesOf(time: string): number | null {
  const match = /^(\d{1,2}):(\d{2})$/.exec(time.trim());
  if (!match) return null;
  const hour = Number(match[1]);
  const minute = Number(match[2]);
  if (hour > 23 || minute > 59) return null;
  return hour * 60 + minute;
}

function itemDuration(item: EditableScheduleItem): number | null {
  const start = minutesOf(item.startTime);
  const end = minutesOf(item.endTime);
  if (start === null || end === null || end <= start) return null;
  return end - start;
}

function itemError(item: EditableScheduleItem): string | null {
  if (!item.title.trim()) return "标题不能为空";
  const start = minutesOf(item.startTime);
  const end = minutesOf(item.endTime);
  if (start === null || end === null) return "时间格式应为 HH:mm";
  if (end <= start) return "结束时间必须晚于开始时间";
  return null;
}

const selectedItems = computed(() => editableItems.value.filter((item) => item.checked));
const selectedMinutes = computed(() =>
  selectedItems.value.reduce((sum, item) => sum + (itemDuration(item) ?? 0), 0),
);
const pasteTotalMinutes = computed(() =>
  editableItems.value.reduce((sum, item) => sum + (itemDuration(item) ?? 0), 0),
);
const hasSelectedInvalid = computed(() =>
  selectedItems.value.some((item) => itemError(item) !== null),
);

function resetPreview() {
  preview.value = null;
  editableItems.value = [];
  previewText.value = "";
  previewDate.value = "";
  pasteError.value = "";
}

async function handlePasteParse() {
  const raw = pasteText.value.trim();
  if (!raw) {
    resetPreview();
    pasteError.value = "请先粘贴整段日程文本";
    return;
  }
  if (!pasteDate.value) {
    pasteError.value = "请选择导入日期";
    return;
  }

  pasteParsing.value = true;
  pasteError.value = "";
  try {
    const parsed = await scheduleImportPreview(raw, pasteDate.value);
    preview.value = parsed;
    previewText.value = raw;
    previewDate.value = pasteDate.value;
    editableItems.value = parsed.items.map((item) => ({
      startTime: item.startTime,
      endTime: item.endTime,
      title: item.title,
      note: item.note,
      lineNumber: item.lineNumber,
      rawLine: item.rawLine,
      duplicate: item.duplicate,
      checked: !item.duplicate,
    }));
  } catch (error) {
    resetPreview();
    pasteError.value = toAppError(error).message;
  } finally {
    pasteParsing.value = false;
  }
}

async function handlePasteImport() {
  if (pasteSubmitting.value) return;
  if (!pasteDate.value) {
    pasteError.value = "请选择导入日期";
    return;
  }
  if (selectedItems.value.length === 0) {
    pasteError.value = "请至少勾选一项日程";
    return;
  }
  if (hasSelectedInvalid.value) {
    pasteError.value = "有勾选项的时间或标题需要修正后再导入";
    return;
  }

  const items: ScheduleImportCommitItem[] = selectedItems.value.map((item) => ({
    startTime: item.startTime,
    endTime: item.endTime,
    title: item.title.trim(),
    note: item.note.trim() ? item.note : null,
  }));

  pasteSubmitting.value = true;
  pasteError.value = "";
  try {
    const created = await scheduleImportCommit(pasteDate.value, items);
    emit("imported", created.length);
  } catch (error) {
    pasteError.value = toAppError(error).message;
  } finally {
    pasteSubmitting.value = false;
  }
}

function handleCancel() {
  if (pasteSubmitting.value) return;
  emit("close");
}

function switchMode(next: Mode) {
  if (pasteSubmitting.value) return;
  mode.value = next;
}
</script>

<template>
  <section
    class="max-h-[calc(100vh-5.5rem)] overflow-y-auto rounded-xl border border-border bg-card p-4 shadow-xl"
    :class="
      mode === 'paste'
        ? 'w-[min(820px,calc(100vw-2.5rem))]'
        : 'w-[min(560px,calc(100vw-2.5rem))]'
    "
    @keydown.esc="handleCancel"
  >
    <header class="flex items-start justify-between gap-2">
      <div class="min-w-0">
        <h2 class="flex items-center gap-1.5 text-sm font-semibold">
          <Sparkles class="size-4 text-primary" />
          快速输入
        </h2>
        <p class="mt-0.5 text-xs text-muted-foreground">
          {{
            mode === "paste"
              ? "整段日程仅在本地解析；预览确认并点击导入后才会写入任务。"
              : "本地规则解析，不联网、不自动创建任务；解析结果会带入统一任务编辑面板。"
          }}
        </p>
      </div>
      <Button variant="ghost" size="sm" @click="handleCancel">关闭</Button>
    </header>

    <div class="mt-3 inline-flex rounded-lg border border-border bg-muted/40 p-1">
      <button
        type="button"
        class="inline-flex items-center gap-1.5 rounded-md px-3 py-1 text-xs transition-colors"
        :class="
          mode === 'single'
            ? 'bg-primary font-medium text-primary-foreground'
            : 'text-muted-foreground hover:text-foreground'
        "
        @click="switchMode('single')"
      >
        <Sparkles class="size-3.5" />
        单条输入
      </button>
      <button
        type="button"
        class="inline-flex items-center gap-1.5 rounded-md px-3 py-1 text-xs transition-colors"
        :class="
          mode === 'paste'
            ? 'bg-primary font-medium text-primary-foreground'
            : 'text-muted-foreground hover:text-foreground'
        "
        @click="switchMode('paste')"
      >
        <ClipboardPaste class="size-3.5" />
        粘贴时间表
      </button>
    </div>

    <!-- 单条输入：保留原有体验 -->
    <template v-if="mode === 'single'">
      <div class="mt-3 space-y-2">
        <textarea
          ref="textarea"
          v-model="text"
          rows="2"
          class="w-full resize-none rounded-lg border border-input bg-card px-3 py-2 text-sm outline-none transition-colors placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/25"
          placeholder="例如：明天 14:00 复习 Java 两小时"
          @keydown.enter.exact.prevent="handleParse"
        />
        <p class="text-xs text-muted-foreground">
          支持：今天/明天/后天、年月日或月日、明确开始时间、预计时长；其余文字作为任务标题。
        </p>
      </div>

      <p v-if="errorMessage" class="mt-2 flex items-center gap-1.5 text-xs text-destructive">
        <XCircle class="size-3.5 shrink-0" />
        {{ errorMessage }}
      </p>

      <div v-if="result" class="mt-3 space-y-2 rounded-xl border border-border bg-muted/40 p-3">
        <p class="text-xs text-muted-foreground">
          原句：<span class="text-foreground">{{ result.rawText }}</span>
        </p>

        <dl class="grid grid-cols-2 gap-2">
          <div v-for="row in fieldRows" :key="row.label" class="rounded-lg bg-card px-2.5 py-2">
            <dt class="text-[11px] text-muted-foreground">{{ row.label }}</dt>
            <dd
              class="mt-0.5 truncate text-xs"
              :class="row.missing ? 'text-warning' : 'font-medium'"
              :title="row.value"
            >
              {{ row.value }}
            </dd>
          </div>
        </dl>

        <p v-if="result.missingFields.length > 0" class="text-xs text-warning">
          需要补充：{{ result.missingFields.join("、") }}（可在编辑面板中填写）
        </p>

        <ul v-if="result.warnings.length > 0" class="space-y-1">
          <li
            v-for="warning in result.warnings"
            :key="warning"
            class="flex items-start gap-1.5 rounded-lg border border-warning/40 bg-warning/10 px-2.5 py-1.5 text-xs leading-relaxed"
          >
            <TriangleAlert class="mt-0.5 size-3.5 shrink-0 text-warning" />
            {{ warning }}
          </li>
        </ul>

        <p v-if="isStale" class="text-xs text-warning">
          原句已修改，请重新解析后再带入编辑面板。
        </p>
      </div>

      <footer class="mt-3 flex flex-wrap items-center justify-end gap-2">
        <Button variant="ghost" size="sm" @click="handleCancel">取消</Button>
        <Button variant="outline" size="sm" :disabled="parsing" @click="handleParse">
          <Loader2 v-if="parsing" class="animate-spin" />
          <RefreshCw v-else-if="result" />
          <CornerDownLeft v-else />
          {{ result ? "重新解析" : "解析" }}
        </Button>
        <Button size="sm" :disabled="parsing || !result || isStale" @click="handleConfirm">
          带入编辑面板
        </Button>
      </footer>
    </template>

    <!-- 粘贴时间表 -->
    <template v-else>
      <div class="mt-3 space-y-3">
        <textarea
          v-model="pasteText"
          rows="8"
          class="w-full resize-y rounded-lg border border-input bg-card px-3 py-2 font-mono text-xs leading-relaxed outline-none transition-colors placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/25"
          placeholder="粘贴整段日程，例如：&#10;1. 13:00—14:00｜昨天六级题对答案&#10;   - 把昨天做完的题全部对完。&#10;15:00—17:30 游戏时间&#10;放松一下"
        />

        <div class="flex flex-wrap items-end gap-2">
          <label class="grid gap-1 text-xs text-muted-foreground">
            导入日期
            <input v-model="pasteDate" type="date" :class="fieldClass" />
          </label>
          <Button variant="outline" size="sm" :disabled="pasteParsing" @click="handlePasteParse">
            <Loader2 v-if="pasteParsing" class="animate-spin" />
            <RefreshCw v-else-if="preview" />
            <CornerDownLeft v-else />
            {{ preview ? "重新解析" : "解析预览" }}
          </Button>
          <span class="text-xs text-muted-foreground">
            默认今天 {{ formatDateLabel(todayKey()) }}，可手动改日期。
          </span>
        </div>

        <p class="text-xs text-muted-foreground">
          识别「开始—结束｜标题」，也支持「开始—结束 标题」；行首编号、加粗标记和多余空格会被忽略。
        </p>

        <p v-if="pasteError" class="flex items-center gap-1.5 text-xs text-destructive">
          <XCircle class="size-3.5 shrink-0" />
          {{ pasteError }}
        </p>

        <p v-if="pasteStale" class="text-xs text-warning">
          原文或导入日期已修改，请重新解析后再导入，避免用过旧预览写入。
        </p>

        <div
          v-if="preview"
          class="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border bg-muted/40 px-3 py-2 text-xs"
        >
          <span class="flex items-center gap-1.5 font-medium">
            <CalendarClock class="size-3.5 text-primary" />
            {{ formatDateLabel(preview.date) }}
          </span>
          <span class="text-muted-foreground">
            共识别 {{ editableItems.length }} 个时间块 · 合计 {{ pasteTotalMinutes }} 分钟 ·
            已选 {{ selectedItems.length }} 项（{{ selectedMinutes }} 分钟）
          </span>
        </div>

        <div
          v-if="preview && preview.errors.length > 0"
          class="space-y-1.5 rounded-xl border border-warning/40 bg-warning/10 p-3"
        >
          <p class="flex items-center gap-1.5 text-xs font-medium">
            <TriangleAlert class="size-3.5 text-warning" />
            以下内容疑似时间块但需要修正，本次不会导入：
          </p>
          <div
            v-for="issue in preview.errors"
            :key="`${issue.lineNumber}-${issue.message}`"
            class="rounded-lg bg-card px-2.5 py-2 text-xs leading-relaxed"
          >
            <p class="font-medium text-warning">第 {{ issue.lineNumber }} 行：{{ issue.message }}</p>
            <p class="mt-0.5 break-all font-mono text-[11px] text-muted-foreground">
              {{ issue.rawLine }}
            </p>
          </div>
          <p class="text-xs text-muted-foreground">
            可以修改原文后重新解析，或直接跳过这些行继续导入其余日程。
          </p>
        </div>

        <div v-if="editableItems.length > 0" class="space-y-2">
          <div
            v-for="(item, index) in editableItems"
            :key="`${item.lineNumber}-${index}`"
            class="rounded-xl border p-3"
            :class="item.checked ? 'border-border bg-muted/20' : 'border-border/70 bg-muted/10 opacity-80'"
          >
            <div class="flex items-start gap-2.5">
              <input
                v-model="item.checked"
                type="checkbox"
                class="mt-2 size-4 shrink-0 accent-primary"
                :aria-label="`导入第 ${item.lineNumber} 行`"
              />
              <div class="grid min-w-0 flex-1 gap-2">
                <div class="flex flex-wrap items-center gap-2">
                  <input v-model="item.startTime" type="time" class="h-8 w-[7.5rem] rounded-lg border border-input bg-card px-2 text-xs outline-none focus-visible:border-ring" />
                  <span class="text-xs text-muted-foreground">—</span>
                  <input v-model="item.endTime" type="time" class="h-8 w-[7.5rem] rounded-lg border border-input bg-card px-2 text-xs outline-none focus-visible:border-ring" />
                  <span class="rounded-full bg-secondary px-2 py-0.5 text-[11px] text-accent-foreground">
                    {{ itemDuration(item) !== null ? `${itemDuration(item)} 分钟` : "时间无效" }}
                  </span>
                  <span
                    v-if="item.duplicate"
                    class="rounded-full bg-warning/15 px-2 py-0.5 text-[11px] font-medium text-warning"
                  >
                    已存在
                  </span>
                  <span class="ml-auto text-[11px] text-muted-foreground">原第 {{ item.lineNumber }} 行</span>
                </div>

                <input
                  v-model="item.title"
                  type="text"
                  placeholder="任务标题"
                  class="h-9 w-full rounded-lg border border-input bg-card px-3 text-sm outline-none transition-colors placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/25"
                  :class="itemError(item) && !item.title.trim() ? 'border-destructive' : ''"
                />

                <textarea
                  v-model="item.note"
                  rows="2"
                  placeholder="备注（可选，保留换行）"
                  class="w-full resize-y rounded-lg border border-input bg-card px-3 py-2 text-xs leading-relaxed outline-none transition-colors placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/25"
                />

                <p v-if="itemError(item)" class="text-xs text-destructive">{{ itemError(item) }}</p>
              </div>
            </div>
          </div>
        </div>

        <div
          v-else-if="preview && preview.errors.length === 0"
          class="rounded-lg border border-dashed border-border p-6 text-center text-xs text-muted-foreground"
        >
          没有识别到时间块。请检查开始—结束时间格式，或重新粘贴完整日程。
        </div>
      </div>

      <footer class="mt-3 flex flex-wrap items-center justify-end gap-2">
        <Button variant="ghost" size="sm" :disabled="pasteSubmitting" @click="handleCancel">
          取消
        </Button>
        <Button
          size="sm"
          :disabled="
            pasteSubmitting ||
            pasteParsing ||
            pasteStale ||
            selectedItems.length === 0 ||
            hasSelectedInvalid
          "
          @click="handlePasteImport"
        >
          <Loader2 v-if="pasteSubmitting" class="animate-spin" />
          {{ pasteSubmitting ? "导入中…" : `导入所选日程（${selectedItems.length}）` }}
        </Button>
      </footer>
    </template>
  </section>
</template>
