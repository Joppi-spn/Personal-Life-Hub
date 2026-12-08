<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import {
  ArrowLeft,
  ArrowRight,
  ChartColumn,
  ChevronRight,
  Minus,
  PlayCircle,
  RefreshCw,
  TrendingDown,
  TrendingUp,
  XCircle,
} from "lucide-vue-next";
import { Button } from "@/components/ui/button";
import StatsDistributionChart from "@/components/statistics/StatsDistributionChart.vue";
import StatsRecordDialog from "@/components/statistics/StatsRecordDialog.vue";
import StatsTrendCharts from "@/components/statistics/StatsTrendCharts.vue";
import { useLocalToday } from "@/composables/useLocalToday";
import { toAppError } from "@/lib/errors";
import {
  STATS_DIMENSION_OPTIONS,
  STATS_PERIOD_OPTIONS,
  bucketShare,
  chartPalette,
  comparisonText,
  dimensionBuckets,
  formatDuration,
  periodLabel,
  periodRange,
  shiftAnchor,
} from "@/lib/stats";
import { formatMinutes } from "@/lib/task";
import { statsGetSummary, statsListRecords } from "@/services/ipc";
import { useAppStore } from "@/stores/app";
import { useTimerStore } from "@/stores/timer";
import type {
  StatsBucket,
  StatsDimension,
  StatsPeriod,
  StatsRecord,
  StatsSummary,
} from "@/types/ipc";

const { today } = useLocalToday();
const appStore = useAppStore();
const timerStore = useTimerStore();

const palette = chartPalette();

const period = ref<StatsPeriod>("day");
const anchor = ref(today.value);
const dimension = ref<StatsDimension>("category");

const summary = ref<StatsSummary | null>(null);
const loading = ref(false);
const loadError = ref("");

const range = computed(() => periodRange(period.value, anchor.value));
const currentRange = computed(() => periodRange(period.value, today.value));
const label = computed(() => periodLabel(period.value, range.value.from, range.value.to, anchor.value));
const canGoNext = computed(() => range.value.from < currentRange.value.from);
const buckets = computed(() =>
  summary.value ? dimensionBuckets(summary.value, dimension.value) : [],
);
const dimensionLabel = computed(
  () =>
    STATS_DIMENSION_OPTIONS.find((option) => option.value === dimension.value)?.label ??
    "活动分类",
);
const comparison = computed(() => (summary.value ? comparisonText(summary.value) : null));
const trendIcon = computed(() => {
  switch (comparison.value?.tone) {
    case "up":
      return TrendingUp;
    case "down":
      return TrendingDown;
    default:
      return Minus;
  }
});
const trendClass = computed(() => {
  switch (comparison.value?.tone) {
    case "up":
      return "text-success";
    case "down":
      return "text-destructive";
    default:
      return "text-muted-foreground";
  }
});

let requestId = 0;

async function load() {
  const id = ++requestId;
  loading.value = true;
  loadError.value = "";

  try {
    const result = await statsGetSummary({
      period: period.value,
      from: range.value.from,
      to: range.value.to,
      groupBy: dimension.value,
    });
    if (id !== requestId) return;
    summary.value = result;
  } catch (error) {
    if (id !== requestId) return;
    loadError.value = toAppError(error).message;
  } finally {
    if (id === requestId) loading.value = false;
  }
}

function goPrevious() {
  anchor.value = shiftAnchor(period.value, anchor.value, -1);
}

function goNext() {
  if (!canGoNext.value) return;
  anchor.value = shiftAnchor(period.value, anchor.value, 1);
}

function goCurrent() {
  anchor.value = today.value;
}

watch(
  () => appStore.taskRevision,
  () => {
    void load();
  },
);

watch(
  () => timerStore.revision,
  () => {
    void load();
  },
);

// 跨过午夜时，如果用户正停留在「本期」，跟随本地日期一起前进。
watch(today, (value, previous) => {
  if (anchor.value === previous) {
    anchor.value = value;
  }
});

onMounted(() => {
  void load();
});

// ---------------------------------------------------------------------------
// 分类明细下钻
// ---------------------------------------------------------------------------

const recordsOpen = ref(false);
const selectedBucket = ref<StatsBucket | null>(null);
const records = ref<StatsRecord[]>([]);
const recordsTotalSeconds = ref(0);
const recordsLoading = ref(false);
const recordsError = ref("");
let recordsRequestId = 0;

const recordsTitle = computed(
  () => `${dimensionLabel.value} · ${selectedBucket.value?.name ?? "明细"}`,
);
const recordsSubtitle = computed(
  () => `${range.value.from} 至 ${range.value.to}，只包含已确认 Focus`,
);

async function openBucket(bucket: StatsBucket) {
  const id = ++recordsRequestId;
  selectedBucket.value = bucket;
  recordsOpen.value = true;
  recordsLoading.value = true;
  recordsError.value = "";
  records.value = [];
  recordsTotalSeconds.value = 0;

  try {
    const result = await statsListRecords({
      from: range.value.from,
      to: range.value.to,
      dimension: dimension.value,
      groupId: bucket.id,
    });
    if (id !== recordsRequestId) return;
    records.value = result.records;
    recordsTotalSeconds.value = result.totalSeconds;
  } catch (error) {
    if (id !== recordsRequestId) return;
    recordsError.value = toAppError(error).message;
  } finally {
    if (id === recordsRequestId) recordsLoading.value = false;
  }
}

watch([period, anchor], () => {
  recordsRequestId += 1;
  recordsOpen.value = false;
  void load();
});

function bucketColor(bucket: StatsBucket, index: number): string {
  return bucket.color ?? palette[index % palette.length];
}
</script>

<template>
  <div class="mx-auto max-w-6xl space-y-4">
    <section class="rounded-xl border border-border bg-card p-5">
      <div class="flex flex-wrap items-start justify-between gap-3">
        <div class="min-w-0">
          <p class="text-xs font-medium text-muted-foreground">时间统计</p>
          <h2 class="mt-1 text-xl font-semibold">{{ label }}</h2>
          <p class="mt-1 text-xs text-muted-foreground">
            只统计已确认的 Focus 片段；计划时长与实际投入分开展示。
          </p>
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <div class="flex rounded-lg border border-border p-0.5">
            <button
              v-for="option in STATS_PERIOD_OPTIONS"
              :key="option.value"
              type="button"
              class="rounded-md px-3 py-1.5 text-xs font-medium transition-colors"
              :class="
                period === option.value
                  ? 'bg-primary text-primary-foreground'
                  : 'text-muted-foreground hover:bg-muted hover:text-foreground'
              "
              @click="period = option.value"
            >
              {{ option.label }}
            </button>
          </div>

          <Button variant="outline" size="sm" @click="goPrevious">
            <ArrowLeft />
            上一周期
          </Button>
          <Button variant="outline" size="sm" :disabled="!canGoNext" @click="goNext">
            下一周期
            <ArrowRight />
          </Button>
          <Button v-if="anchor !== today" variant="ghost" size="sm" @click="goCurrent">
            回到本期
          </Button>
          <Button variant="outline" size="sm" :disabled="loading" @click="load">
            <RefreshCw :class="loading ? 'animate-spin' : ''" />
            刷新
          </Button>
        </div>
      </div>

      <p class="mt-3 text-xs text-muted-foreground">
        日、周、月边界按电脑本地时区划分；跨午夜片段按与各日期实际重叠的秒数分摊。
      </p>
    </section>

    <p
      v-if="loadError"
      class="flex items-center gap-1.5 rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
    >
      <XCircle class="size-3.5" />
      读取统计失败：{{ loadError }}
      <button type="button" class="ml-auto underline" @click="load">重试</button>
    </p>

    <div
      v-if="loading && !summary"
      class="rounded-xl border border-dashed border-border bg-card p-10 text-center text-xs text-muted-foreground"
    >
      正在从原始计时片段计算统计…
    </div>

    <template v-else-if="summary">
      <div
        class="grid gap-4 md:grid-cols-3"
        :class="{ 'xl:grid-cols-4': period !== 'day' }"
      >
        <section class="rounded-xl border border-border bg-card p-4">
          <p class="text-xs text-muted-foreground">本周期实际投入</p>
          <p class="mt-2 text-2xl font-semibold">{{ formatMinutes(summary.totalMinutes) }}</p>
          <p class="mt-1 text-xs text-muted-foreground">
            已确认 Focus 共 {{ summary.totalSeconds }} 秒
          </p>
        </section>

        <section class="rounded-xl border border-border bg-card p-4">
          <p class="text-xs text-muted-foreground">与上一周期比较</p>
          <p class="mt-2 flex items-center gap-1.5 text-2xl font-semibold" :class="trendClass">
            <component :is="trendIcon" class="size-5" />
            {{ comparison?.headline }}
          </p>
          <p class="mt-1 text-xs text-muted-foreground">{{ comparison?.detail }}</p>
        </section>

        <section class="rounded-xl border border-border bg-card p-4">
          <p class="text-xs text-muted-foreground">计划投入（单独统计）</p>
          <p class="mt-2 text-2xl font-semibold">{{ formatMinutes(summary.plannedMinutes) }}</p>
          <p class="mt-1 text-xs text-muted-foreground">
            来自时间块任务的预计时长，不计入实际投入
          </p>
        </section>

        <section v-if="period !== 'day'" class="rounded-xl border border-border bg-card p-4">
          <p class="text-xs text-muted-foreground">日均实际投入</p>
          <p class="mt-2 text-2xl font-semibold">
            {{ formatMinutes(summary.dailyAverageMinutes) }}
          </p>
          <p class="mt-1 text-xs text-muted-foreground">按自然日平均，先汇总秒数再取整</p>
        </section>
      </div>

      <section
        v-if="!summary.hasData"
        class="rounded-xl border border-dashed border-border bg-card p-8 text-center"
      >
        <ChartColumn class="mx-auto size-8 text-muted-foreground/60" />
        <p class="mt-2 text-sm font-medium">这个周期还没有已确认的实际投入</p>
        <p class="mt-1 text-xs text-muted-foreground">
          开始一次专注计时后，柱状图、趋势图和分类分布会出现在这里；计划时长不会冒充实际投入。
        </p>
        <Button class="mt-4" size="sm" @click="timerStore.openStart()">
          <PlayCircle />
          开始第一次计时
        </Button>
        <p v-if="summary.plannedMinutes > 0" class="mt-3 text-xs text-muted-foreground">
          本周期已安排计划 {{ formatMinutes(summary.plannedMinutes) }}，但没有实际计时记录。
        </p>
      </section>

      <template v-else>
        <StatsTrendCharts :summary="summary" />

        <div class="grid gap-4 xl:grid-cols-2">
          <section class="rounded-xl border border-border bg-card">
            <header class="flex flex-wrap items-center justify-between gap-2 border-b border-border px-4 py-3">
              <h3 class="text-sm font-semibold">投入构成</h3>
              <div class="flex rounded-lg border border-border p-0.5">
                <button
                  v-for="option in STATS_DIMENSION_OPTIONS"
                  :key="option.value"
                  type="button"
                  class="rounded-md px-2.5 py-1 text-xs transition-colors"
                  :class="
                    dimension === option.value
                      ? 'bg-secondary font-medium text-accent-foreground'
                      : 'text-muted-foreground hover:bg-muted'
                  "
                  @click="dimension = option.value"
                >
                  {{ option.label }}
                </button>
              </div>
            </header>
            <div class="p-3">
              <StatsDistributionChart
                :buckets="buckets"
                :total-seconds="summary.totalSeconds"
                :dimension-label="dimensionLabel"
              />
            </div>
          </section>

          <section class="rounded-xl border border-border bg-card">
            <header class="flex items-center justify-between gap-2 border-b border-border px-4 py-3">
              <h3 class="text-sm font-semibold">{{ dimensionLabel }}明细</h3>
              <span class="text-xs text-muted-foreground">点击查看原始记录</span>
            </header>

            <div class="space-y-1.5 p-3">
              <button
                v-for="(bucket, index) in buckets"
                :key="bucket.id ?? `unassigned-${index}`"
                type="button"
                class="flex w-full items-center gap-2.5 rounded-lg border border-border px-3 py-2 text-left transition-colors hover:border-primary/40 hover:bg-accent/30"
                @click="openBucket(bucket)"
              >
                <span
                  class="size-2.5 shrink-0 rounded-full"
                  :style="{ backgroundColor: bucketColor(bucket, index) }"
                />
                <span class="min-w-0 flex-1">
                  <span class="flex items-center justify-between gap-2">
                    <span class="truncate text-sm">{{ bucket.name }}</span>
                    <span class="shrink-0 text-xs tabular-nums">
                      {{ formatDuration(bucket.seconds) }}
                    </span>
                  </span>
                  <span class="mt-1 flex items-center gap-2">
                    <span class="h-1.5 flex-1 overflow-hidden rounded-full bg-muted">
                      <span
                        class="block h-full rounded-full"
                        :style="{
                          width: `${bucketShare(bucket, summary.totalSeconds)}%`,
                          backgroundColor: bucketColor(bucket, index),
                        }"
                      />
                    </span>
                    <span class="w-10 text-right text-xs text-muted-foreground">
                      {{ bucketShare(bucket, summary.totalSeconds).toFixed(1) }}%
                    </span>
                  </span>
                </span>
                <ChevronRight class="size-3.5 shrink-0 text-muted-foreground" />
              </button>
            </div>

            <p class="px-4 pb-3 text-xs text-muted-foreground">
              同一段专注可以同时出现在活动分类、学习方向和项目视图中，但总投入只计一次。
            </p>
          </section>
        </div>
      </template>
    </template>

    <StatsRecordDialog
      v-model:open="recordsOpen"
      :title="recordsTitle"
      :subtitle="recordsSubtitle"
      :total-seconds="recordsTotalSeconds"
      :records="records"
      :loading="recordsLoading"
      :error-message="recordsError"
    />
  </div>
</template>
