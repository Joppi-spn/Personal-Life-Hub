<script setup lang="ts">
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";

defineProps<{
  title: string;
  description: string;
  task: string;
  scope: string[];
}>();
</script>

<template>
  <Card class="mx-auto max-w-3xl">
    <CardHeader class="flex-row items-start justify-between gap-4">
      <div class="space-y-1">
        <CardTitle>{{ title }}</CardTitle>
        <CardDescription>{{ description }}</CardDescription>
      </div>
      <Badge variant="primary" class="shrink-0">{{ task }}</Badge>
    </CardHeader>
    <CardContent class="space-y-3">
      <p class="text-sm text-muted-foreground">
        当前为该模块的基础占位页，未接入业务数据，也不使用模拟数据冒充真实结果。
      </p>
      <ul class="space-y-1.5 text-sm">
        <li v-for="item in scope" :key="item" class="flex gap-2">
          <span class="mt-1.5 size-1.5 shrink-0 rounded-full bg-primary/60" />
          <span>{{ item }}</span>
        </li>
      </ul>
    </CardContent>
  </Card>
</template>
