import type { ProjectPhaseStatus, ProjectStatus } from "@/types/ipc";

/** 项目管理展示层文案：不复制后端规则，只负责标签与配色。 */

export const PROJECT_STATUS_OPTIONS: { value: ProjectStatus; label: string }[] = [
  { value: "active", label: "进行中" },
  { value: "completed", label: "已完成" },
  { value: "archived", label: "已归档" },
];

export const PHASE_STATUS_OPTIONS: { value: ProjectPhaseStatus; label: string }[] = [
  { value: "todo", label: "待办" },
  { value: "in_progress", label: "进行中" },
  { value: "completed", label: "已完成" },
  { value: "archived", label: "已归档" },
];

export function projectStatusMeta(status: ProjectStatus): { label: string; className: string } {
  switch (status) {
    case "completed":
      return { label: "已完成", className: "bg-success/15 text-success" };
    case "archived":
      return { label: "已归档", className: "bg-muted text-muted-foreground" };
    case "active":
    default:
      return { label: "进行中", className: "bg-primary/10 text-primary" };
  }
}

export function phaseStatusMeta(status: ProjectPhaseStatus): { label: string; className: string } {
  switch (status) {
    case "in_progress":
      return { label: "进行中", className: "bg-primary/10 text-primary" };
    case "completed":
      return { label: "已完成", className: "bg-success/15 text-success" };
    case "archived":
      return { label: "已归档", className: "bg-muted text-muted-foreground" };
    case "todo":
    default:
      return { label: "待办", className: "bg-muted text-muted-foreground" };
  }
}

/** 阶段完成情况只用于展示进度，不解释为精确工作量百分比。 */
export function phaseProgress(phases: { status: ProjectPhaseStatus }[]): {
  completed: number;
  total: number;
} {
  return {
    completed: phases.filter((phase) => phase.status === "completed").length,
    total: phases.length,
  };
}
