// SPDX-License-Identifier: GPL-3.0-only
import type { Layout, MonitorSelection, MonitorView, Rect } from "./types";

/** Monitors the layout applies to, in fill order (mirrors tesela-core `select_monitors`). */
export function selectMonitors(layout: Layout, all: MonitorView[]): MonitorView[] {
  const sel: MonitorSelection = layout.monitors;
  const filtered = all.filter((m) => {
    if (sel === "All") return true;
    if ("Only" in sel) return m.id === sel.Only;
    return !sel.Exclude.includes(m.id);
  });
  const rank = (id: string) => {
    const i = layout.monitor_order.indexOf(id);
    return i < 0 ? Number.MAX_SAFE_INTEGER : i;
  };
  return [...filtered].sort((a, b) => rank(a.id) - rank(b.id));
}

/** Slot rectangles for one monitor (mirrors tesela-core `manual_grid`). */
export function gridSlots(area: Rect, rows: number, cols: number, gap: number): Rect[] {
  if (rows < 1 || cols < 1) return [];
  const w = Math.floor((area.w - gap * (cols - 1)) / cols);
  const h = Math.floor((area.h - gap * (rows - 1)) / rows);
  const out: Rect[] = [];
  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < cols; c++) {
      out.push({ x: area.x + c * (w + gap), y: area.y + r * (h + gap), w, h });
    }
  }
  return out;
}

export interface Bounds {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** Bounding box of all monitors, used to scale the mock-up. */
export function boundsOf(monitors: MonitorView[]): Bounds {
  if (monitors.length === 0) return { x: 0, y: 0, w: 1, h: 1 };
  const x0 = Math.min(...monitors.map((m) => m.work_area.x));
  const y0 = Math.min(...monitors.map((m) => m.work_area.y));
  const x1 = Math.max(...monitors.map((m) => m.work_area.x + m.work_area.w));
  const y1 = Math.max(...monitors.map((m) => m.work_area.y + m.work_area.h));
  return { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
}

/** Clamp untrusted numeric input the same way the core does (`Layout::sanitize`). */
export function clampLayout(l: Layout): Layout {
  const clamp = (n: number, lo: number, hi: number) =>
    Number.isFinite(n) ? Math.min(hi, Math.max(lo, Math.round(n))) : lo;
  return {
    ...l,
    rows: clamp(l.rows, 1, 31),
    cols: clamp(l.cols, 1, 31),
    gap: clamp(l.gap, 0, 200),
    snap_radius: Number.isFinite(l.snap_radius) && l.snap_radius >= 0 ? l.snap_radius : 150,
  };
}
