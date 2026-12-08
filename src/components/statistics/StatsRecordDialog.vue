<script setup lang="ts">
import {
  DialogContent,
  DialogDescription,
  DialogOverlay,
  DialogPortal,
  DialogRoot,
  DialogTitle,
} from "reka-ui";
import { FolderKanban, GraduationCap, Timer, X } from "lucide-vue-next";
import { Button } from "@/components/ui/button";
import { formatDuration, formatRecordRange } from "@/lib/stats";
import type { StatsRecord } from "@/types/ipc";

const props = defineProps<{
  open: boolean;
  title: string;
  subtitle: string;
  totalSeconds: number;
  records: StatsRecord[];
  loading: boolean;
  errorMessage: string;
}>();

const emit = defineEmits<{
  "update:open": [value: boolean];
}>();
</script>

<template>
  <DialogRoot :open="open" @update:open="(value) => emit('update:open', value)">
    <DialogPortal>
      <DialogOverlay
        class="fixed inset-0 z-40 bg-foreground/20 backdrop-blur-[1px] data-[state=open]:animate-in data-[state=open]:fade-in-0 data-[state=closed]:animate-out data-[state=closed]:fade-out-0"
      />
      <DialogContent
        class="fixed right-0 top-0 z-50 flex h-full w-full max-w-[520px] flex-col border-l border-border bg-card shadow-2xl outline-none data-[state=open]:animate-in data-[state=open]:slide-in-from-right data-[state=closed]:animate-out data-[state=closed]:slide-out-to-right"
      >
        <header class="flex items-start justify-between gap-3 border-b border-border px-5 py-4">
          <div class="min-w-0 space-y-1.5">
            <DialogTitle class="break-words text-base font-semibold leading-snug">
              {{ title }}
            </DialogTitle>
            <DialogDescription class="text-xs text-muted-foreground">
              {{ subtitle }}
            </DialogDescription>
          </div>
          <Button variant="ghost" size="icon" title="关闭" class="-mr-1 -mt-1" @click="emit('update:open', false)">
            <X />
          </Button>
        </header>

        <div class="min-h-0 flex-1 space-y-3 overflow-y-auto px-5 py-4">
          <div class="flex items-center justify-between rounded-lg bg-secondary/60 px-3 py-2 text-xs">
            <span class="text-accent-foreground">明细合计</span>
            <span class="font-mono font-medium tabular-nums text-accent-foreground">
              {{ formatDuration(totalSeconds) }}
            </span>
          </div>

          <p
            v-if="errorMessage"
            class="rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
          >
            {{ errorMessage }}
          </p>

          <div
            v-if="loading"
            class="rounded-lg border border-dashed border-border p-6 text-center text-xs text-muted-foreground"
          >
            正在读取原始计时记录…
          </div>

          <div
            v-else-if="records.length === 0"
            class="rounded-lg border border-dashed border-border p-6 text-center"
          >
            <Timer class="mx-auto size-6 text-muted-foreground/60" />
            <p class="mt-2 text-xs font-medium">没有符合条件的已确认记录</p>
            <p class="mt-1 text-xs text-muted-foreground">
              暂停、待核对与临时片段不会进入正式统计。
            </p>
          </div>

          <div v-else class="space-y-2">
            <article
              v-for="record in records"
              :key="record.segmentId"
              class="rounded-lg border border-border p-3"
            >
              <div class="flex items-start justify-between gap-3">
                <div class="min-w-0">
                  <p class="truncate text-sm font-medium">{{ record.sessionTitle }}</p>
                  <p class="mt-1 text-xs text-muted-foreground">
                    {{ formatRecordRange(record.startedAt, record.endedAt) }}
                  </p>
                </div>
                <span class="shrink-0 font-mono text-xs tabular-nums text-primary">
                  {{ formatDuration(record.seconds) }}
                </span>
              </div>

              <div class="mt-2 flex flex-wrap items-center gap-1.5 text-xs">
                <span class="inline-flex items-center gap-1 rounded-full bg-muted px-2 py-0.5">
                  <span
                    class="size-2 rounded-full"
                    :style="{ backgroundColor: record.categoryColor ?? 'var(--primary)' }"
                  />
                  {{ record.categoryName ?? "未知分类" }}
                </span>
                <span
                  v-if="record.learningTopicName"
                  class="inline-flex items-center gap-1 rounded-full bg-muted px-2 py-0.5"
                >
                  <GraduationCap class="size-3" />
                  {{ record.learningTopicName }}
                </span>
                <span
                  v-if="record.projectName"
                  class="inline-flex items-center gap-1 rounded-full bg-muted px-2 py-0.5"
                >
                  <FolderKanban class="size-3" />
                  {{ record.projectName }}
                </span>
              </div>
            </article>
          </div>

          <p class="text-xs text-muted-foreground">
            显示的是与当前统计范围重叠的时间；数据库中的原始计时片段保持完整。
          </p>
        </div>
      </DialogContent>
    </DialogPortal>
  </DialogRoot>
</template>
