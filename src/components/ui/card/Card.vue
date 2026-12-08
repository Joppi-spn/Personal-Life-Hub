<script setup lang="ts">
import type { HTMLAttributes } from "vue";
import { cn } from "@/lib/utils";

const props = defineProps<{ class?: HTMLAttributes["class"] }>();
</script>

<template>
  <div
    :class="
      cn(
        'flex flex-col gap-1.5 rounded-xl border border-border bg-card p-5 text-card-foreground shadow-[0_1px_2px_rgba(41,37,54,0.04)]',
        props.class,
      )
    "
  >
    <slot />
  </div>
</template>
