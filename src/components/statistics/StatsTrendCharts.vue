<script setup lang="ts">
import { computed } from "vue";
import type { EChartsOption } from "echarts";
import { VChart } from "@/lib/echarts";
import { chartLabel, chartPalette, formatDuration } from "@/lib/stats";
import type { StatsSummary } from "@/types/ipc";

const props = defineProps<{ summary: StatsSummary }>();

const palette = chartPalette();
const labels = computed(() => props.summary.series.map(chartLabel));
const currentData = computed(() => props.summary.series.map((point) => point.seconds));
const previousData = computed(() =>
  props.summary.series.map((_, index) => props.summary.previousSeries[index]?.seconds ?? 0),
);

const axisLabel = { color: "#8d899b", fontSize: 11 };
const splitLine = { lineStyle: { color: "#f1eef9" } };
const axisLine = { lineStyle: { color: "#e8e3f4" } };

function minutesAxisLabel(value: number): string {
  return String(Math.round(value / 60));
}

const barOption = computed<EChartsOption>(() => ({
  grid: { left: 8, right: 12, top: 16, bottom: 8, containLabel: true },
  tooltip: {
    trigger: "axis",
    valueFormatter: (value: unknown) => formatDuration(Number(value)),
  },
  xAxis: {
    type: "category",
    data: labels.value,
    axisTick: { show: false },
    axisLine,
    axisLabel,
  },
  yAxis: {
    type: "value",
    name: "分钟",
    nameTextStyle: { color: "#8d899b", fontSize: 11 },
    axisLine: { show: false },
    axisLabel: { ...axisLabel, formatter: minutesAxisLabel },
    splitLine,
  },
  series: [
    {
      name: "实际投入",
      type: "bar",
      data: currentData.value,
      barMaxWidth: 26,
      itemStyle: { color: palette[0], borderRadius: [4, 4, 0, 0] },
    },
  ],
}));

const lineOption = computed<EChartsOption>(() => ({
  grid: { left: 8, right: 12, top: 16, bottom: 30, containLabel: true },
  legend: {
    bottom: 0,
    icon: "roundRect",
    textStyle: { color: "#8d899b", fontSize: 11 },
  },
  tooltip: {
    trigger: "axis",
    valueFormatter: (value: unknown) => formatDuration(Number(value)),
  },
  xAxis: {
    type: "category",
    data: labels.value,
    boundaryGap: false,
    axisTick: { show: false },
    axisLine,
    axisLabel,
  },
  yAxis: {
    type: "value",
    name: "分钟",
    nameTextStyle: { color: "#8d899b", fontSize: 11 },
    axisLine: { show: false },
    axisLabel: { ...axisLabel, formatter: minutesAxisLabel },
    splitLine,
  },
  series: [
    {
      name: "本期",
      type: "line",
      smooth: true,
      symbol: "circle",
      symbolSize: 5,
      data: currentData.value,
      lineStyle: { width: 2, color: palette[0] },
      itemStyle: { color: palette[0] },
      areaStyle: { color: "rgba(121, 88, 214, 0.12)" },
    },
    {
      name: "上一周期",
      type: "line",
      smooth: true,
      symbol: "none",
      data: previousData.value,
      lineStyle: { width: 2, type: "dashed", color: palette[7] },
      itemStyle: { color: palette[7] },
    },
  ],
}));
</script>

<template>
  <div class="grid gap-4 xl:grid-cols-2">
    <section class="rounded-xl border border-border bg-card">
      <header class="flex items-center justify-between gap-2 border-b border-border px-4 py-3">
        <h3 class="text-sm font-semibold">时间投入分布</h3>
        <span class="text-xs text-muted-foreground">
          {{ summary.period === "day" ? "按本地小时" : "按本地日期" }}
        </span>
      </header>
      <div class="p-3">
        <div class="h-[240px]">
          <VChart class="h-full w-full" :option="barOption" autoresize />
        </div>
      </div>
    </section>

    <section class="rounded-xl border border-border bg-card">
      <header class="flex items-center justify-between gap-2 border-b border-border px-4 py-3">
        <h3 class="text-sm font-semibold">与上一周期趋势对比</h3>
        <span class="text-xs text-muted-foreground">
          {{ summary.previousFrom }} 至 {{ summary.previousTo }}
        </span>
      </header>
      <div class="p-3">
        <div class="h-[240px]">
          <VChart class="h-full w-full" :option="lineOption" autoresize />
        </div>
      </div>
    </section>
  </div>

  <p class="text-xs text-muted-foreground">
    图表按时间桶展示分钟；周期总量与上一周期比较都先汇总秒数再统一取整。悬停可查看精确时长。
  </p>
</template>
