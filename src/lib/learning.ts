import type { LearningGoalStatus, LearningMilestoneStatus } from "@/types/ipc";

/** 学习档案展示层文案：目标与进度由用户维护，软件只负责记录与展示。 */

export const LEARNING_GOAL_STATUS_OPTIONS: { value: LearningGoalStatus; label: string }[] = [
  { value: "not_started", label: "未开始" },
  { value: "in_progress", label: "进行中" },
  { value: "completed", label: "已完成" },
  { value: "archived", label: "已归档" },
];

export const LEARNING_MILESTONE_STATUS_OPTIONS: {
  value: LearningMilestoneStatus;
  label: string;
}[] = [
  { value: "todo", label: "待办" },
  { value: "in_progress", label: "进行中" },
  { value: "completed", label: "已完成" },
];

export function goalStatusMeta(status: LearningGoalStatus): { label: string; className: string } {
  switch (status) {
    case "in_progress":
      return { label: "进行中", className: "bg-primary/10 text-primary" };
    case "completed":
      return { label: "已完成", className: "bg-success/15 text-success" };
    case "archived":
      return { label: "已归档", className: "bg-muted text-muted-foreground" };
    case "not_started":
    default:
      return { label: "未开始", className: "bg-muted text-muted-foreground" };
  }
}

export function milestoneStatusMeta(status: LearningMilestoneStatus): {
  label: string;
  className: string;
} {
  switch (status) {
    case "in_progress":
      return { label: "进行中", className: "bg-primary/10 text-primary" };
    case "completed":
      return { label: "已完成", className: "bg-success/15 text-success" };
    case "todo":
    default:
      return { label: "待办", className: "bg-muted text-muted-foreground" };
  }
}
