<script setup lang="ts">
import { computed } from "vue";
import type { EChartsOption } from "echarts";
import { VChart } from "@/lib/echarts";
import { chartPalette, formatDuration } from "@/lib/stats";
import { formatMinutes } from "@/lib/task";
import type { StatsBucket } from "@/types/ipc";

const props = defineProps<{
  buckets: StatsBucket[];
  totalSeconds: number;
  dimensionLabel: string;
}>();

const palette = chartPalette();

interface PieTooltip {
  name: string;
  value: number;
  percent: number;
  marker: string;
}

const option = computed<EChartsOption>(() => ({
  title: {
    text: formatMinutes(Math.floor(props.totalSeconds / 60)),
    subtext: "合计",
    left: "center",
    top: "32%",
    textStyle: { color: "#292536", fontSize: 16, fontWeight: 600 },
    subtextStyle: { color: "#8d899b", fontSize: 11 },
    itemGap: 2,
  },
  tooltip: {
    trigger: "item",
    formatter: (params: unknown) => {
      const item = params as PieTooltip;
      return `${item.marker}${item.name}<br/>${formatDuration(Number(item.value))} · ${item.percent}%`;
    },
  },
  legend: {
    bottom: 0,
    type: "scroll",
    icon: "circle",
    textStyle: { color: "#8d899b", fontSize: 11 },
  },
  series: [
    {
      type: "pie",
      radius: ["50%", "74%"],
      center: ["50%", "44%"],
      avoidLabelOverlap: true,
      itemStyle: { borderColor: "#ffffff", borderWidth: 2 },
      label: { show: false },
      labelLine: { show: false },
      emphasis: { scale: true, scaleSize: 6 },
      data: props.buckets.map((bucket, index) => ({
        name: bucket.name,
        value: bucket.seconds,
        itemStyle: { color: bucket.color ?? palette[index % palette.length] },
      })),
    },
  ],
}));
</script>

<template>
  <div v-if="buckets.length > 0" class="h-[260px]">
    <VChart class="h-full w-full" :option="option" autoresize />
  </div>
  <div
    v-else
    class="flex h-[260px] items-center justify-center rounded-lg border border-dashed border-border text-xs text-muted-foreground"
  >
    当前周期没有{{ dimensionLabel }}投入
  </div>
</template>
