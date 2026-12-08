// vue-echarts 的根节点是自定义元素 <x-vue-echarts>，其尺寸样式默认在运行时注入 <style>。
// 生产 CSP 为 style-src 'self'，运行时注入会被拦截并导致图表高度塌陷，
// 因此改为在构建期把官方样式打进应用样式包（同源样式，不需要放宽 CSP）。
import "vue-echarts/style.css";
import { use } from "echarts/core";
import { BarChart, LineChart, PieChart } from "echarts/charts";
import { GridComponent, LegendComponent, TitleComponent, TooltipComponent } from "echarts/components";
import { CanvasRenderer } from "echarts/renderers";
import VChart from "vue-echarts";

/**
 * ECharts 按需注册：只引入统计页需要的柱状图、折线图和环形图。
 * 模块级注册只执行一次，避免每个图表组件重复注册。
 */
use([
  CanvasRenderer,
  BarChart,
  LineChart,
  PieChart,
  GridComponent,
  TooltipComponent,
  LegendComponent,
  TitleComponent,
]);

export { VChart };
