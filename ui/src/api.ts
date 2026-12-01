// SPDX-License-Identifier: GPL-3.0-only
import type { AppState, DetectionMode, Layout } from "./types";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

const inTauri = () => typeof window !== "undefined" && !!window.__TAURI_INTERNALS__;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

const baseLayout: Layout = {
  name: "Seis mesas",
  monitors: "All",
  monitor_order: [],
  rows: 2,
  cols: 3,
  gap: 8,
  compact: false,
  on_occupied: "Swap",
  snap_radius: 150,
};

const rooms: AppState["rooms"] = [
  { id: "pokerstars_es", process: ["PokerStars.exe"], aspect: 1.333, min_size: { w: 800, h: 600 }, blocked: false, verified: false },
  { id: "winamax", process: ["Winamax.exe"], aspect: 1.6, min_size: { w: 780, h: 500 }, blocked: false, verified: false },
  { id: "888poker", process: ["888poker.exe"], aspect: 1.333, min_size: { w: 800, h: 600 }, blocked: false, verified: false },
  { id: "ggpoker", process: ["GGnet.exe", "GGPoker.exe"], aspect: 1.333, min_size: { w: 800, h: 600 }, blocked: true, verified: false },
];

/** Demo data for a plain browser (dev server, tests): two monitors, three tables. */
export function demoState(): AppState {
  return {
    layout: baseLayout,
    layouts: [baseLayout, { ...baseLayout, name: "Cuatro mesas", rows: 2, cols: 2 }],
    mode: "ManualAlt",
    paused: false,
    blocked: null,
    autostart: false,
    monitors: [
      { id: "\\\\.\\DISPLAY1", work_area: { x: 0, y: 0, w: 1920, h: 1040 }, dpi: 96 },
      { id: "\\\\.\\DISPLAY2", work_area: { x: 1920, y: 0, w: 1920, h: 1040 }, dpi: 96 },
    ],
    tables: 3,
    waiting: 0,
    table_list: [
      { id: 101, room: "pokerstars_es", slot: 1, monitor: "\\\\.\\DISPLAY1", locked: false, rebellious: false },
      { id: 102, room: "winamax", slot: 2, monitor: "\\\\.\\DISPLAY1", locked: true, rebellious: false },
      { id: 103, room: null, slot: 7, monitor: "\\\\.\\DISPLAY2", locked: false, rebellious: false },
    ],
    rooms,
    notices: [],
  };
}

let demo = demoState();

/** Reset demo data (tests). */
export function resetDemo() {
  demo = demoState();
}

const snapshot = () => Promise.resolve(structuredClone(demo));

/** In a plain browser the UI runs against in-memory demo data that mimics the engine. */
export const api = {
  getState: (): Promise<AppState> => (inTauri() ? call("get_state") : snapshot()),

  setLayout: (layout: Layout): Promise<AppState> => {
    if (inTauri()) return call("set_layout", { layout });
    const i = demo.layouts.findIndex((l) => l.name === layout.name);
    if (i >= 0) demo.layouts[i] = layout;
    else demo.layouts.push(layout);
    demo.layout = layout;
    return snapshot();
  },

  selectLayout: (name: string): Promise<AppState> => {
    if (inTauri()) return call("select_layout", { name });
    const l = demo.layouts.find((x) => x.name === name);
    if (l) demo.layout = l;
    return snapshot();
  },

  deleteLayout: (name: string): Promise<AppState> => {
    if (inTauri()) return call("delete_layout", { name });
    if (demo.layouts.length > 1) {
      demo.layouts = demo.layouts.filter((l) => l.name !== name);
      if (demo.layout.name === name) demo.layout = demo.layouts[0];
    }
    return snapshot();
  },

  setMode: (mode: DetectionMode): Promise<AppState> => {
    if (inTauri()) return call("set_mode", { mode });
    demo.mode = mode;
    return snapshot();
  },

  setPaused: (paused: boolean): Promise<AppState> => {
    if (inTauri()) return call("set_paused", { paused });
    demo.paused = paused;
    return snapshot();
  },

  setAutostart: (on: boolean): Promise<AppState> => {
    if (inTauri()) return call("set_autostart", { on });
    demo.autostart = on;
    return snapshot();
  },

  setLocked: (id: number, locked: boolean): Promise<AppState> => {
    if (inTauri()) return call("set_locked", { id, locked });
    demo.table_list = demo.table_list.map((t) => (t.id === id ? { ...t, locked } : t));
    return snapshot();
  },

  releaseTable: (id: number): Promise<AppState> => {
    if (inTauri()) return call("release_table", { id });
    demo.table_list = demo.table_list.filter((t) => t.id !== id);
    demo.tables = demo.table_list.length;
    return snapshot();
  },
};
