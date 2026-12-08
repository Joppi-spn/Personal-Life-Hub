<script setup lang="ts">
import { reactive, ref, watch } from "vue";
import {
  AlertTriangle,
  CheckCircle2,
  Clock3,
  Pause,
  Play,
  Square,
  Timer,
  Trash2,
  X,
} from "lucide-vue-next";
import { Button } from "@/components/ui/button";
import { toAppError } from "@/lib/errors";
import { formatElapsed, fromLocalDateTimeInput, timerStatusLabel, toLocalDateTimeInput } from "@/lib/timer";
import { formatTimestamp } from "@/lib/task";
import { useTimerStore } from "@/stores/timer";
import type { RecoveryResolution, TimerSessionDetail } from "@/types/ipc";

const timer = useTimerStore();

const pending = ref(false);
const localError = ref("");
const pauseFormOpen = ref(false);
const pauseReason = ref("");
const stopConfirmId = ref<string | null>(null);
const resumeConflictId = ref<string | null>(null);
const resumeConflictAction = ref<"pause" | "stop">("pause");
const reviewEnds = reactive<Record<string, string>>({});

function syncReviewDefaults() {
  for (const detail of timer.needsReviewSessions) {
    if (reviewEnds[detail.session.id]) continue;
    reviewEnds[detail.session.id] = toLocalDateTimeInput(
      detail.session.recoveryDetectedAt ?? detail.openSegment?.endedAt ?? null,
    );
  }
}

watch(() => timer.needsReviewSessions, syncReviewDefaults, { immediate: true });

function categoryName(id: string | null): string | null {
  if (!id) return null;
  return timer.categoriesById.get(id)?.name ?? null;
}

function topicName(id: string | null): string | null {
  if (!id) return null;
  return timer.topicsById.get(id)?.name ?? null;
}

function projectName(id: string | null): string | null {
  if (!id) return null;
  return timer.projectsById.get(id)?.name ?? null;
}

function phaseName(id: string | null): string | null {
  if (!id) return null;
  return timer.projectPhases.find((phase) => phase.id === id)?.name ?? null;
}

function dimensions(detail: TimerSessionDetail): string[] {
  const bits: string[] = [];
  const category = categoryName(detail.session.categoryId);
  if (category) bits.push(category);
  const topic = topicName(detail.session.learningTopicId);
  if (topic) bits.push(topic);
  const project = projectName(detail.session.projectId);
  if (project) bits.push(project);
  const phase = phaseName(detail.session.projectPhaseId);
  if (phase) bits.push(phase);
  return bits;
}

async function run(action: () => Promise<void>) {
  pending.value = true;
  localError.value = "";
  try {
    await action();
  } catch (error) {
    localError.value = toAppError(error).message;
  } finally {
    pending.value = false;
  }
}

function startPause() {
  pauseReason.value = "";
  pauseFormOpen.value = true;
  stopConfirmId.value = null;
}

async function confirmPause() {
  await run(async () => {
    await timer.pause(pauseReason.value.trim() ? pauseReason.value.trim() : null);
    pauseFormOpen.value = false;
    pauseReason.value = "";
  });
}

async function confirmStop(detail: TimerSessionDetail) {
  await run(async () => {
    await timer.stop(detail.session.id);
    stopConfirmId.value = null;
  });
}

function requestResume(detail: TimerSessionDetail) {
  localError.value = "";
  if (timer.activeSession && timer.activeSession.session.id !== detail.session.id) {
    resumeConflictId.value = detail.session.id;
    resumeConflictAction.value = "pause";
    return;
  }
  void run(() => timer.resume(detail.session.id));
}

async function confirmResumeConflict(detail: TimerSessionDetail) {
  await run(async () => {
    const active = timer.activeSession;
    if (active) {
      if (resumeConflictAction.value === "pause") {
        await timer.pause(null);
      } else {
        await timer.stop(active.session.id);
      }
    }
    await timer.resume(detail.session.id);
    resumeConflictId.value = null;
  });
}

async function resolveReview(detail: TimerSessionDetail, resolution: RecoveryResolution) {
  const iso = fromLocalDateTimeInput(reviewEnds[detail.session.id] ?? "");
  if (!iso) {
    localError.value = "请填写修正后的实际结束时间";
    return;
  }
  await run(() =>
    timer.resolveRecovery({
      sessionId: detail.session.id,
      actualEndedAt: iso,
      resolution,
    }),
  );
}

function close() {
  pauseFormOpen.value = false;
  stopConfirmId.value = null;
  resumeConflictId.value = null;
  timer.closePanel();
}
</script>

<template>
  <aside class="w-[390px] rounded-xl border border-border bg-card shadow-2xl">
    <header class="flex items-center justify-between gap-2 border-b border-border px-4 py-3">
      <div class="flex items-center gap-2">
        <Timer class="size-4 text-primary" />
        <h2 class="text-sm font-semibold">全局计时器</h2>
      </div>
      <Button variant="ghost" size="icon" title="收起计时器" @click="close">
        <X />
      </Button>
    </header>

    <div class="max-h-[70vh] space-y-3 overflow-y-auto p-4">
      <p
        v-if="localError"
        class="rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
      >
        {{ localError }}
      </p>
      <p
        v-if="timer.actionError && timer.actionError !== localError"
        class="rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
      >
        {{ timer.actionError }}
      </p>

      <!-- 当前活动 -->
      <section v-if="timer.activeSession" class="rounded-lg border border-primary/30 bg-accent/30 p-3">
        <div class="flex items-start justify-between gap-2">
          <div class="min-w-0">
            <p class="truncate text-sm font-semibold">{{ timer.activeSession.session.title }}</p>
            <p class="mt-1 text-xs text-muted-foreground">
              <span class="mr-2 font-medium text-primary">
                {{ timerStatusLabel(timer.activeSession.session.status) }}
              </span>
              开始于 {{ formatTimestamp(timer.activeSession.session.startedAt) }}
            </p>
          </div>
          <span class="shrink-0 font-mono text-lg font-semibold tabular-nums text-primary">
            {{ formatElapsed(timer.activeElapsedSeconds) }}
          </span>
        </div>
        <div class="mt-2 flex flex-wrap gap-1">
          <span
            v-for="bit in dimensions(timer.activeSession)"
            :key="bit"
            class="rounded-full bg-card px-2 py-0.5 text-[11px] text-muted-foreground"
          >
            {{ bit }}
          </span>
        </div>

        <div v-if="pauseFormOpen" class="mt-3 space-y-2">
          <textarea
            v-model="pauseReason"
            rows="2"
            class="w-full resize-none rounded-lg border border-input bg-card px-3 py-2 text-sm outline-none focus-visible:border-ring"
            placeholder="暂停原因（可选），例如：休息、被临时打断"
          />
          <div class="flex justify-end gap-2">
            <Button variant="ghost" size="sm" :disabled="pending" @click="pauseFormOpen = false">
              取消
            </Button>
            <Button size="sm" :disabled="pending" @click="confirmPause">
              {{ pending ? "处理中…" : "确认暂停" }}
            </Button>
          </div>
        </div>

        <div v-else-if="stopConfirmId === timer.activeSession.session.id" class="mt-3 space-y-2">
          <p class="text-xs text-muted-foreground">
            结束后不再继续计时，历史记录会保留已确认的专注片段。
          </p>
          <div class="flex justify-end gap-2">
            <Button variant="ghost" size="sm" :disabled="pending" @click="stopConfirmId = null">
              取消
            </Button>
            <Button
              variant="destructive"
              size="sm"
              :disabled="pending"
              @click="confirmStop(timer.activeSession)"
            >
              {{ pending ? "结束中…" : "确认结束" }}
            </Button>
          </div>
        </div>

        <div v-else class="mt-3 flex flex-wrap gap-2">
          <Button size="sm" variant="outline" :disabled="pending" @click="startPause">
            <Pause />
            暂停
          </Button>
          <Button
            size="sm"
            variant="outline"
            class="text-destructive hover:bg-destructive/10 hover:text-destructive"
            :disabled="pending"
            @click="stopConfirmId = timer.activeSession.session.id"
          >
            <Square />
            结束
          </Button>
        </div>
      </section>

      <section v-else class="rounded-lg border border-dashed border-border p-4 text-center">
        <Clock3 class="mx-auto size-6 text-muted-foreground/60" />
        <p class="mt-2 text-sm font-medium">当前没有运行中的计时</p>
        <p class="mt-1 text-xs text-muted-foreground">
          开始独立活动，或从任务详情带入分类、项目与学习方向。
        </p>
        <Button size="sm" class="mt-3" @click="timer.openStart()">
          <Play />
          开始新活动
        </Button>
      </section>

      <!-- 暂停中的 Session -->
      <section v-if="timer.pausedSessions.length > 0" class="space-y-2">
        <h3 class="text-xs font-medium text-muted-foreground">
          暂停中（{{ timer.pausedSessions.length }}）
        </h3>
        <div
          v-for="detail in timer.pausedSessions"
          :key="detail.session.id"
          class="rounded-lg border border-border p-3"
        >
          <div class="flex items-start justify-between gap-2">
            <div class="min-w-0">
              <p class="truncate text-sm font-medium">{{ detail.session.title }}</p>
              <p class="mt-0.5 text-xs text-muted-foreground">
                已专注 {{ formatElapsed(detail.focusSeconds) }} · 开始于
                {{ formatTimestamp(detail.session.startedAt) }}
              </p>
            </div>
            <div class="flex shrink-0 gap-1">
              <Button size="icon" variant="ghost" title="恢复" :disabled="pending" @click="requestResume(detail)">
                <Play />
              </Button>
              <Button
                size="icon"
                variant="ghost"
                title="结束"
                class="text-destructive hover:bg-destructive/10 hover:text-destructive"
                :disabled="pending"
                @click="stopConfirmId = detail.session.id"
              >
                <Square />
              </Button>
            </div>
          </div>
          <div class="mt-1.5 flex flex-wrap gap-1">
            <span
              v-for="bit in dimensions(detail)"
              :key="bit"
              class="rounded-full bg-muted px-2 py-0.5 text-[11px] text-muted-foreground"
            >
              {{ bit }}
            </span>
          </div>

          <div
            v-if="resumeConflictId === detail.session.id && timer.activeSession"
            class="mt-2 rounded-lg border border-warning/40 bg-warning/10 p-2 text-xs"
          >
            <p class="font-medium">
              当前正在运行「{{ timer.activeSession.session.title }}」，恢复前请选择：
            </p>
            <div class="mt-2 flex flex-wrap gap-2">
              <Button
                size="sm"
                :variant="resumeConflictAction === 'pause' ? 'default' : 'outline'"
                :disabled="pending"
                @click="resumeConflictAction = 'pause'"
              >
                暂停当前并恢复
              </Button>
              <Button
                size="sm"
                :variant="resumeConflictAction === 'stop' ? 'default' : 'outline'"
                :disabled="pending"
                @click="resumeConflictAction = 'stop'"
              >
                结束当前并恢复
              </Button>
            </div>
            <div class="mt-2 flex justify-end gap-2">
              <Button variant="ghost" size="sm" :disabled="pending" @click="resumeConflictId = null">
                取消
              </Button>
              <Button size="sm" :disabled="pending" @click="confirmResumeConflict(detail)">
                {{ pending ? "处理中…" : "确认恢复" }}
              </Button>
            </div>
          </div>

          <div
            v-if="stopConfirmId === detail.session.id"
            class="mt-2 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-destructive/30 bg-destructive/10 px-2 py-1.5 text-xs"
          >
            <span>结束这条暂停记录？</span>
            <span class="flex gap-1">
              <Button variant="ghost" size="sm" :disabled="pending" @click="stopConfirmId = null">
                取消
              </Button>
              <Button
                variant="destructive"
                size="sm"
                :disabled="pending"
                @click="confirmStop(detail)"
              >
                确认结束
              </Button>
            </span>
          </div>
        </div>
      </section>

      <!-- 待核对记录 -->
      <section v-if="timer.needsReviewSessions.length > 0" class="space-y-2">
        <h3 class="flex items-center gap-1.5 text-xs font-medium text-warning">
          <AlertTriangle class="size-3.5" />
          待核对（{{ timer.needsReviewSessions.length }}）
        </h3>
        <div
          v-for="detail in timer.needsReviewSessions"
          :key="detail.session.id"
          class="rounded-lg border border-warning/40 bg-warning/5 p-3"
        >
          <p class="truncate text-sm font-medium">{{ detail.session.title }}</p>
          <p class="mt-0.5 text-xs text-muted-foreground">
            检测到异常退出：{{ formatTimestamp(detail.session.recoveryDetectedAt) }}。
            临时片段在核对前不计入正式统计。
          </p>
          <label class="mt-2 block text-xs text-muted-foreground">
            修正实际结束时间（本地时间）
            <input
              v-model="reviewEnds[detail.session.id]"
              type="datetime-local"
              class="mt-1 h-9 w-full rounded-lg border border-input bg-card px-2 text-sm outline-none focus-visible:border-ring"
            />
          </label>
          <div class="mt-2 flex flex-wrap justify-end gap-2">
            <Button
              size="sm"
              variant="ghost"
              class="text-destructive hover:bg-destructive/10 hover:text-destructive"
              :disabled="pending"
              @click="resolveReview(detail, 'discard')"
            >
              <Trash2 />
              放弃记录
            </Button>
            <Button size="sm" variant="outline" :disabled="pending" @click="resolveReview(detail, 'keep_paused')">
              保留并暂停
            </Button>
            <Button size="sm" :disabled="pending" @click="resolveReview(detail, 'finish')">
              核对后结束
            </Button>
          </div>
        </div>
      </section>

      <!-- 历史记录 -->
      <section class="space-y-2">
        <div class="flex items-center justify-between">
          <h3 class="text-xs font-medium text-muted-foreground">最近记录</h3>
          <span class="text-[11px] text-muted-foreground">只统计已确认 Focus</span>
        </div>
        <p
          v-if="timer.history.length === 0"
          class="rounded-lg border border-dashed border-border p-3 text-center text-xs text-muted-foreground"
        >
          还没有已结束的计时记录。
        </p>
        <div
          v-for="detail in timer.history"
          :key="detail.session.id"
          class="rounded-lg border border-border px-3 py-2"
        >
          <div class="flex items-center justify-between gap-2">
            <p class="min-w-0 truncate text-sm">{{ detail.session.title }}</p>
            <span
              class="shrink-0 text-xs"
              :class="detail.counted ? 'text-primary' : 'text-muted-foreground'"
            >
              {{ timerStatusLabel(detail.session.status) }}
            </span>
          </div>
          <p class="mt-0.5 flex flex-wrap items-center gap-x-3 text-xs text-muted-foreground">
            <span class="inline-flex items-center gap-1">
              <CheckCircle2 class="size-3" />
              已确认 {{ formatElapsed(detail.focusSeconds) }}
            </span>
            <span>{{ formatTimestamp(detail.session.startedAt) }}</span>
            <span v-if="!detail.counted">不计入统计</span>
          </p>
        </div>
      </section>
    </div>

    <footer class="border-t border-border p-3">
      <Button class="w-full" size="sm" :disabled="pending" @click="timer.openStart()">
        <Play />
        开始新活动
      </Button>
    </footer>
  </aside>
</template>
