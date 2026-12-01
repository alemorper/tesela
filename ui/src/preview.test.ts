// SPDX-License-Identifier: GPL-3.0-only
import { describe, expect, it } from "vitest";
import { boundsOf, clampLayout, gridSlots, selectMonitors } from "./preview";
import type { Layout, MonitorView } from "./types";

const mon = (id: string, x: number): MonitorView => ({
  id,
  work_area: { x, y: 0, w: 1920, h: 1040 },
  dpi: 96,
});

const layout = (over: Partial<Layout> = {}): Layout => ({
  name: "L",
  monitors: "All",
  monitor_order: [],
  rows: 2,
  cols: 3,
  gap: 10,
  compact: false,
  on_occupied: "Swap",
  snap_radius: 150,
  ...over,
});

describe("gridSlots", () => {
  it("creates rows x cols slots without overlap, inside the area", () => {
    const area = { x: 0, y: 0, w: 1920, h: 1040 };
    const s = gridSlots(area, 2, 3, 10);
    expect(s).toHaveLength(6);
    for (const r of s) {
      expect(r.x + r.w).toBeLessThanOrEqual(area.w);
      expect(r.y + r.h).toBeLessThanOrEqual(area.h);
    }
    expect(s[1].x).toBeGreaterThanOrEqual(s[0].x + s[0].w);
  });

  it("returns nothing for an empty grid", () => {
    expect(gridSlots({ x: 0, y: 0, w: 100, h: 100 }, 0, 3, 0)).toEqual([]);
  });
});

describe("selectMonitors", () => {
  const all = [mon("a", 0), mon("b", 1920), mon("c", 3840)];
  it("supports All, Only, Exclude and explicit order", () => {
    expect(selectMonitors(layout(), all).map((m) => m.id)).toEqual(["a", "b", "c"]);
    expect(selectMonitors(layout({ monitors: { Only: "b" } }), all).map((m) => m.id)).toEqual(["b"]);
    expect(selectMonitors(layout({ monitors: { Exclude: ["a"] } }), all).map((m) => m.id)).toEqual(["b", "c"]);
    expect(selectMonitors(layout({ monitor_order: ["c"] }), all).map((m) => m.id)).toEqual(["c", "a", "b"]);
  });
});

describe("boundsOf / clampLayout", () => {
  it("covers all monitors", () => {
    expect(boundsOf([mon("a", 0), mon("b", 1920)])).toEqual({ x: 0, y: 0, w: 3840, h: 1040 });
  });

  it("clamps hostile values like the core", () => {
    const c = clampLayout(layout({ rows: 1e6, cols: 0, gap: -5, snap_radius: NaN }));
    expect([c.rows, c.cols, c.gap, c.snap_radius]).toEqual([31, 1, 0, 150]);
  });
});
