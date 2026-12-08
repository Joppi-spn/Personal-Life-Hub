<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { BellRing, BellOff, CalendarClock, Check, Pencil, X } from "lucide-vue-next";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { isPermissionGranted } from "@tauri-apps/plugin-notification";
import { Button } from "@/components/ui/button";
import { toAppError } from "@/lib/errors";
import { composeScheduledUtc, formatDateTime, parseScheduledLocal, toLocalDateKey } from "@/lib/task";
import {
  isTauriRuntime,
  reminderCancel,
  reminderCreate,
  reminderListForTask,
  reminderReschedule,
} from "@/services/ipc";
import type { Reminder, ReminderStatus, TaskStatus } from "@/types/ipc";

const props = withDefaults(
  defineProps<{
    taskId: string | null;
    taskStatus?: TaskStatus | null;
    disabled?: boolean;
  }>(),
  { taskStatus: null, disabled: false },
);

const emit = defineEmits<{ changed: [] }>();

const fieldClass =
  "flex h-9 w-full min-w-0 rounded-lg border border-input bg-card px-3 py-1 text-sm text-foreground outline-none transition-colors placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/25";

const reminders = ref<Reminder[]>([]);
const loading = ref(false);
const busy = ref(false);
const errorMessage = ref("");
const notice = ref("");

/** 新建提醒的默认值：当前时间之后 30 分钟。 */
function defaultLocalInput(): string {
  const target = new Date(Date.now() + 30 * 60_000);
  const date = toLocalDateKey(target);
  const time = `${String(target.getHours()).padStart(2, "0")}:${String(
    target.getMinutes(),
  ).padStart(2, "0")}`;
  return `${date}T${time}`;
}

const newValue = ref(defaultLocalInput());
const editingId = ref<string | null>(null);
const editingValue = ref("");
const cancelConfirmId = ref<string | null>(null);
const permissionGranted = ref<boolean | null>(null);

const canManage = computed(
  () =>
    Boolean(props.taskId) &&
    !props.disabled &&
    props.taskStatus !== "completed" &&
    props.taskStatus !== "cancelled",
);

const ordered = computed(() =>
  [...reminders.value].sort((left, right) => {
    const leftPending = left.status === "pending" ? 0 : 1;
    const rightPending = right.status === "pending" ? 0 : 1;
    if (leftPending !== rightPending) return leftPending - rightPending;
    return leftPending === 0
      ? left.remindAt.localeCompare(right.remindAt)
      : right.remindAt.localeCompare(left.remindAt);
  }),
);

const pendingCount = computed(
  () => reminders.value.filter((item) => item.status === "pending").length,
);

const statusLabels: Record<ReminderStatus, string> = {
  pending: "待触发",
  notified: "已提醒",
  cancelled: "已取消",
  missed: "已错过",
};

const statusClasses: Record<ReminderStatus, string> = {
  pending: "bg-primary/10 text-primary",
  notified: "bg-success/15 text-success",
  cancelled: "bg-muted text-muted-foreground",
  missed: "bg-warning/15 text-warning",
};

function nowLocalInput(): string {
  const now = new Date();
  const date = toLocalDateKey(now);
  const time = `${String(now.getHours()).padStart(2, "0")}:${String(
    now.getMinutes(),
  ).padStart(2, "0")}`;
  return `${date}T${time}`;
}

function localInputToIso(value: string): string | null {
  const [date, time] = value.split("T");
  if (!date || !time) return null;
  return composeScheduledUtc(date, time);
}

function isoToLocalInput(iso: string): string {
  const { date, time } = parseScheduledLocal(iso);
  return date ? `${date}T${time}` : "";
}

function validateFuture(value: string): string | null {
  const iso = localInputToIso(value);
  if (!iso) return "请选择提醒时间";
  if (new Date(iso).getTime() <= Date.now()) {
    return "提醒时间必须晚于当前时间";
  }
  return null;
}

async function loadReminders(): Promise<void> {
  if (!props.taskId || !isTauriRuntime()) {
    reminders.value = [];
    return;
  }

  loading.value = true;
  try {
    reminders.value = await reminderListForTask(props.taskId);
  } catch (error) {
    errorMessage.value = toAppError(error).message;
  } finally {
    loading.value = false;
  }
}

watch(
  () => props.taskId,
  () => {
    errorMessage.value = "";
    notice.value = "";
    editingId.value = null;
    cancelConfirmId.value = null;
    newValue.value = defaultLocalInput();
    void loadReminders();
  },
  { immediate: true },
);

// Windows 通知权限关闭时，提醒仍会记录，但可能看不到横幅；提前给出说明。
async function checkPermission(): Promise<void> {
  if (!isTauriRuntime()) return;
  try {
    permissionGranted.value = await isPermissionGranted();
  } catch {
    // 权限查询失败不阻塞提醒管理，真实发送失败会由后台事件提示。
    permissionGranted.value = null;
  }
}

void checkPermission();

// 提醒在后台触发或从其他入口改期后，打开中的详情也能及时看到最新状态。
let unlistenReminders: UnlistenFn[] = [];

onMounted(async () => {
  try {
    unlistenReminders = [
      await listen("reminder-fired", () => {
        void loadReminders();
      }),
      await listen("reminders-changed", () => {
        void loadReminders();
      }),
    ];
  } catch {
    // 事件不可用时仍可在下次打开面板时读取最新提醒。
  }
});

onBeforeUnmount(() => {
  unlistenReminders.forEach((unlisten) => unlisten());
  unlistenReminders = [];
});

async function handleCreate(): Promise<void> {
  if (!props.taskId) return;

  const message = validateFuture(newValue.value);
  if (message) {
    errorMessage.value = message;
    return;
  }

  const iso = localInputToIso(newValue.value);
  if (!iso) return;

  busy.value = true;
  errorMessage.value = "";
  notice.value = "";
  try {
    await reminderCreate({ taskId: props.taskId, remindAt: iso });
    notice.value = "提醒已添加，应用驻留托盘期间会按时通知。";
    newValue.value = defaultLocalInput();
    emit("changed");
    await loadReminders();
  } catch (error) {
    errorMessage.value = toAppError(error).message;
  } finally {
    busy.value = false;
  }
}

function startEdit(reminder: Reminder): void {
  editingId.value = reminder.id;
  editingValue.value = isoToLocalInput(reminder.remindAt);
  cancelConfirmId.value = null;
  errorMessage.value = "";
  notice.value = "";
}

async function submitEdit(reminder: Reminder): Promise<void> {
  const message = validateFuture(editingValue.value);
  if (message) {
    errorMessage.value = message;
    return;
  }

  const iso = localInputToIso(editingValue.value);
  if (!iso) return;

  busy.value = true;
  errorMessage.value = "";
  notice.value = "";
  try {
    await reminderReschedule(reminder.id, iso);
    notice.value = "提醒时间已更新，旧时间不会再触发。";
    editingId.value = null;
    emit("changed");
    await loadReminders();
  } catch (error) {
    errorMessage.value = toAppError(error).message;
  } finally {
    busy.value = false;
  }
}

async function confirmCancel(reminder: Reminder): Promise<void> {
  busy.value = true;
  errorMessage.value = "";
  notice.value = "";
  try {
    await reminderCancel(reminder.id);
    notice.value = "提醒已取消。";
    cancelConfirmId.value = null;
    emit("changed");
    await loadReminders();
  } catch (error) {
    errorMessage.value = toAppError(error).message;
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <section class="space-y-3 border-t border-border pt-4">
    <div class="flex items-center justify-between gap-2">
      <h3 class="flex items-center gap-1.5 text-sm font-medium">
        <BellRing class="size-4 text-primary" />
        提醒
        <span v-if="pendingCount > 0" class="text-xs font-normal text-muted-foreground">
          （{{ pendingCount }} 条待触发）
        </span>
      </h3>
    </div>

    <p
      v-if="!taskId"
      class="rounded-lg border border-dashed border-border px-3 py-2 text-xs text-muted-foreground"
    >
      保存任务后即可设置提醒。
    </p>

    <template v-else>
      <p
        v-if="permissionGranted === false"
        class="flex items-start gap-2 rounded-lg border border-warning/40 bg-warning/10 px-3 py-2 text-xs leading-relaxed text-warning"
      >
        <BellOff class="mt-0.5 size-3.5 shrink-0" />
        系统通知权限未开启：提醒仍会记录，但可能看不到 Windows 横幅。请在系统设置中允许通知。
      </p>

      <p
        v-if="!canManage"
        class="rounded-lg border border-border bg-muted/40 px-3 py-2 text-xs text-muted-foreground"
      >
        已完成或已取消的任务不再新增提醒；已有待触发提醒会随任务状态一起取消。
      </p>

      <div v-if="loading" class="text-xs text-muted-foreground">正在读取提醒…</div>

      <div v-else-if="ordered.length === 0" class="rounded-lg border border-dashed border-border px-3 py-2 text-xs text-muted-foreground">
        还没有提醒。设置后应用会驻留托盘，到期时发送 Windows 通知。
      </div>

      <ul v-else class="space-y-1.5">
        <li
          v-for="reminder in ordered"
          :key="reminder.id"
          class="rounded-lg border border-border px-3 py-2"
        >
          <div class="flex flex-wrap items-center justify-between gap-2">
            <span class="flex min-w-0 items-center gap-2 text-xs">
              <CalendarClock class="size-3.5 shrink-0 text-muted-foreground" />
              <span class="font-medium">{{ formatDateTime(reminder.remindAt) }}</span>
              <span
                class="rounded-full px-2 py-0.5 text-[11px]"
                :class="statusClasses[reminder.status]"
              >
                {{ statusLabels[reminder.status] }}
              </span>
            </span>

            <span v-if="reminder.status === 'pending' && canManage" class="flex items-center gap-1.5">
              <Button
                variant="ghost"
                size="sm"
                :disabled="busy || editingId === reminder.id"
                @click="startEdit(reminder)"
              >
                <Pencil />
                改期
              </Button>
              <Button
                v-if="cancelConfirmId !== reminder.id"
                variant="ghost"
                size="sm"
                class="text-destructive hover:bg-destructive/10 hover:text-destructive"
                :disabled="busy"
                @click="cancelConfirmId = reminder.id"
              >
                <X />
                取消
              </Button>
            </span>
          </div>

          <div
            v-if="cancelConfirmId === reminder.id"
            class="mt-2 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-destructive/30 bg-destructive/10 px-2 py-1.5 text-xs"
          >
            <span>取消后不再弹出这条提醒，确定取消吗？</span>
            <span class="flex gap-1.5">
              <Button variant="ghost" size="sm" :disabled="busy" @click="cancelConfirmId = null">
                保留
              </Button>
              <Button variant="destructive" size="sm" :disabled="busy" @click="confirmCancel(reminder)">
                确认取消
              </Button>
            </span>
          </div>

          <div
            v-if="editingId === reminder.id"
            class="mt-2 flex flex-wrap items-center gap-2 rounded-lg border border-border bg-muted/40 px-2 py-1.5"
          >
            <input
              v-model="editingValue"
              type="datetime-local"
              :class="fieldClass"
              class="max-w-[220px]"
              :disabled="busy"
            />
            <Button size="sm" :disabled="busy" @click="submitEdit(reminder)">
              <Check />
              保存新时间
            </Button>
            <Button variant="ghost" size="sm" :disabled="busy" @click="editingId = null">
              放弃
            </Button>
          </div>
        </li>
      </ul>

      <div v-if="canManage" class="space-y-2 rounded-xl border border-border bg-muted/40 p-3">
        <label :for="`reminder-new-${taskId}`" class="text-xs font-medium text-muted-foreground">
          添加提醒时间
        </label>
        <div class="flex flex-wrap items-center gap-2">
          <input
            :id="`reminder-new-${taskId}`"
            v-model="newValue"
            type="datetime-local"
            :class="fieldClass"
            class="max-w-[220px]"
            :min="nowLocalInput()"
            :disabled="busy"
          />
          <Button size="sm" :disabled="busy" @click="handleCreate">
            <BellRing />
            {{ busy ? "处理中…" : "添加提醒" }}
          </Button>
        </div>
        <p class="text-xs text-muted-foreground">
          提醒按绝对时间保存，修改截止日期不会自动改期。点击窗口 X 隐藏到托盘后仍会继续调度；完全退出后不保证送达。
        </p>
      </div>

      <p v-if="notice" class="text-xs text-success">{{ notice }}</p>
      <p v-if="errorMessage" class="text-xs text-destructive">{{ errorMessage }}</p>
    </template>
  </section>
</template>
