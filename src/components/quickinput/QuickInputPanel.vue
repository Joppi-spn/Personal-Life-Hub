<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { CornerDownLeft, Loader2, RefreshCw, Sparkles, TriangleAlert, XCircle } from "lucide-vue-next";
import { Button } from "@/components/ui/button";
import { todayKey } from "@/lib/clock";
import { toAppError } from "@/lib/errors";
import { formatDateLabel, formatMinutes } from "@/lib/task";
import { quickParseInput } from "@/services/ipc";
import type { QuickParseResult } from "@/types/ipc";

/**
 * 全局快速输入入口（T06）。
 *
 * 只做本地规则解析和结果展示：解析、重新解析、取消、关闭都不会创建任务；
 * 真正写库发生在统一任务编辑面板点击「保存任务」之后。
 */

const emit = defineEmits<{
  close: [];
  confirm: [result: QuickParseResult];
}>();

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

function handleCancel() {
  emit("close");
}
</script>

<template>
  <section
    class="w-[min(560px,calc(100vw-2.5rem))] rounded-xl border border-border bg-card p-4 shadow-xl"
    @keydown.esc="handleCancel"
  >
    <header class="flex items-start justify-between gap-2">
      <div class="min-w-0">
        <h2 class="flex items-center gap-1.5 text-sm font-semibold">
          <Sparkles class="size-4 text-primary" />
          快速输入
        </h2>
        <p class="mt-0.5 text-xs text-muted-foreground">
          本地规则解析，不联网、不自动创建任务；解析结果会带入统一任务编辑面板。
        </p>
      </div>
      <Button variant="ghost" size="sm" @click="handleCancel">关闭</Button>
    </header>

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
  </section>
</template>
