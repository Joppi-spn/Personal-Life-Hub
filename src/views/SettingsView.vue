<script setup lang="ts">
import { onMounted, ref } from "vue";
import { BellRing, CheckCircle2, Info, XCircle } from "lucide-vue-next";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Badge } from "@/components/ui/badge";
import {
  getAppInfo,
  isTauriRuntime,
  ping,
  sendTestNotification,
} from "@/services/ipc";
import type { AppInfo, PingResult } from "@/types/ipc";

const runtimeReady = isTauriRuntime();

const name = ref("T01");
const pingPending = ref(false);
const pingResult = ref<PingResult | null>(null);
const pingError = ref("");

const appInfo = ref<AppInfo | null>(null);
const appInfoError = ref("");

const notificationTitle = ref("Personal Life Hub");
const notificationBody = ref("来自 Personal Life Hub 的测试通知");
const notificationPending = ref(false);
const notificationMessage = ref("");
const notificationFailed = ref(false);

async function handlePing() {
  pingPending.value = true;
  pingError.value = "";
  pingResult.value = null;
  try {
    pingResult.value = await ping(name.value);
  } catch (error) {
    pingError.value = error instanceof Error ? error.message : String(error);
  } finally {
    pingPending.value = false;
  }
}

async function loadAppInfo() {
  appInfoError.value = "";
  try {
    appInfo.value = await getAppInfo();
  } catch (error) {
    appInfoError.value = error instanceof Error ? error.message : String(error);
  }
}

async function handleNotification() {
  notificationPending.value = true;
  notificationMessage.value = "";
  notificationFailed.value = false;
  try {
    await sendTestNotification(notificationTitle.value, notificationBody.value);
    notificationMessage.value = "通知已提交给 Windows，请查看系统通知区域。";
  } catch (error) {
    notificationFailed.value = true;
    notificationMessage.value = error instanceof Error ? error.message : String(error);
  } finally {
    notificationPending.value = false;
  }
}

function formatTimestamp(value: number): string {
  return new Date(value).toLocaleString("zh-CN");
}

onMounted(() => {
  if (runtimeReady) {
    void loadAppInfo();
  }
});
</script>

<template>
  <div class="mx-auto max-w-3xl space-y-4">
    <Card>
      <CardHeader class="flex-row items-center justify-between gap-3">
        <div class="space-y-1">
          <CardTitle>系统能力自检</CardTitle>
          <CardDescription>T01 阶段验证 Vue 与 Rust 通信、应用信息、Windows 通知。</CardDescription>
        </div>
        <Badge :variant="runtimeReady ? 'primary' : 'outline'">
          {{ runtimeReady ? "Tauri 运行环境" : "浏览器预览模式" }}
        </Badge>
      </CardHeader>

      <CardContent class="space-y-5">
        <section class="space-y-2">
          <h2 class="text-sm font-medium">Vue ↔ Rust 通信</h2>
          <div class="flex gap-2">
            <Input v-model="name" class="max-w-xs" placeholder="输入测试名称" />
            <Button :disabled="pingPending" @click="handlePing">
              {{ pingPending ? "调用中…" : "调用 app_ping" }}
            </Button>
          </div>
          <p v-if="pingError" class="flex items-center gap-1.5 text-xs text-destructive">
            <XCircle class="size-3.5" />
            {{ pingError }}
          </p>
          <div v-if="pingResult" class="rounded-lg bg-muted p-3 text-xs leading-relaxed">
            <p class="flex items-center gap-1.5 font-medium text-success">
              <CheckCircle2 class="size-3.5" />
              Rust 返回成功
            </p>
            <p class="mt-1">{{ pingResult.message }}</p>
            <p class="mt-1 text-muted-foreground">
              应用版本 {{ pingResult.appVersion }} · {{ formatTimestamp(pingResult.timestampMs) }}
            </p>
          </div>
        </section>

        <section class="space-y-2 border-t border-border pt-4">
          <div class="flex items-center justify-between">
            <h2 class="text-sm font-medium">应用信息</h2>
            <Button variant="ghost" size="sm" :disabled="!runtimeReady" @click="loadAppInfo">
              刷新
            </Button>
          </div>
          <p v-if="appInfoError" class="flex items-center gap-1.5 text-xs text-destructive">
            <XCircle class="size-3.5" />
            {{ appInfoError }}
          </p>
          <div v-else-if="appInfo" class="grid gap-1 text-xs text-muted-foreground sm:grid-cols-2">
            <p>名称：{{ appInfo.name }} · 个人生活管理</p>
            <p>版本：{{ appInfo.version }}</p>
            <p>平台：{{ appInfo.platform }}</p>
            <p>Tauri：{{ appInfo.tauriVersion }}</p>
          </div>
          <p v-else class="text-xs text-muted-foreground">尚未获取应用信息</p>
        </section>

        <section class="space-y-2 border-t border-border pt-4">
          <h2 class="text-sm font-medium">Windows 通知测试</h2>
          <div class="grid gap-2">
            <Input v-model="notificationTitle" placeholder="通知标题" />
            <Input v-model="notificationBody" placeholder="通知内容" />
            <Button class="w-fit" :disabled="notificationPending" @click="handleNotification">
              <BellRing />
              {{ notificationPending ? "发送中…" : "发送测试通知" }}
            </Button>
          </div>
          <p
            v-if="notificationMessage"
            class="text-xs"
            :class="notificationFailed ? 'text-destructive' : 'text-success'"
          >
            {{ notificationMessage }}
          </p>
        </section>

        <section class="flex gap-2 rounded-lg bg-muted p-3 text-xs text-muted-foreground">
          <Info class="mt-0.5 size-3.5 shrink-0" />
          <p>
            点击窗口右上角关闭按钮会隐藏到系统托盘，程序继续运行；需要完全退出时请使用托盘右键菜单中的“退出程序”。
            提醒在驻留托盘期间继续调度，完全退出后不保证送达；重启时退出期间已过期的提醒会标记为已错过，不会集中补弹。
          </p>
        </section>
      </CardContent>
    </Card>
  </div>
</template>
