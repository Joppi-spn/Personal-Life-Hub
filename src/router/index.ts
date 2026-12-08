import { createRouter, createWebHashHistory } from "vue-router";

const router = createRouter({
  // 桌面应用使用 hash 模式，避免打包后 file:// 协议下的路径问题
  history: createWebHashHistory(),
  routes: [
    {
      path: "/",
      name: "dashboard",
      component: () => import("@/views/DashboardView.vue"),
      meta: { title: "首页", description: "今日总览、时间轴、当前活动与近期提醒" },
    },
    {
      path: "/schedule",
      name: "schedule",
      component: () => import("@/views/ScheduleView.vue"),
      meta: { title: "日程与任务", description: "今日安排、Inbox 与全部任务" },
    },
    {
      path: "/projects",
      name: "projects",
      component: () => import("@/views/ProjectsView.vue"),
      meta: { title: "项目管理", description: "项目阶段、关联任务与投入时间" },
    },
    {
      path: "/learning",
      name: "learning",
      component: () => import("@/views/LearningView.vue"),
      meta: { title: "学习档案", description: "学习方向、阶段目标与学习投入" },
    },
    {
      path: "/statistics",
      name: "statistics",
      component: () => import("@/views/StatisticsView.vue"),
      meta: { title: "时间统计", description: "日、周、月投入趋势与分类分析" },
    },
    {
      path: "/settings",
      name: "settings",
      component: () => import("@/views/SettingsView.vue"),
      meta: { title: "设置", description: "分类、提醒、应用行为与外观" },
    },
    {
      path: "/:pathMatch(.*)*",
      redirect: "/",
    },
  ],
});

export default router;
