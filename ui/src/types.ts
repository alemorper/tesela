// SPDX-License-Identifier: GPL-3.0-only
// Mirrors the serde types sent by the Tauri app. Kept hand-written and small on purpose.

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export type MonitorSelection = "All" | { Only: string } | { Exclude: string[] };

export type OnOccupied = "Swap" | "Push";
export type DetectionMode = "Auto" | "ManualAlt";

export interface Layout {
  name: string;
  monitors: MonitorSelection;
  monitor_order: string[];
  rows: number;
  cols: number;
  gap: number;
  compact: boolean;
  on_occupied: OnOccupied;
  snap_radius: number;
}

export interface MonitorView {
  id: string;
  work_area: Rect;
  dpi: number;
}

export interface TableInfo {
  id: number;
  room: string | null;
  slot: number | null;
  monitor: string | null;
  locked: boolean;
  rebellious: boolean;
}

export interface RoomView {
  id: string;
  process: string[];
  aspect: number;
  min_size: { w: number; h: number };
  blocked: boolean;
  verified: boolean;
}

export interface AppState {
  layout: Layout;
  layouts: Layout[];
  mode: DetectionMode;
  paused: boolean;
  blocked: string | null;
  autostart: boolean;
  monitors: MonitorView[];
  tables: number;
  waiting: number;
  table_list: TableInfo[];
  rooms: RoomView[];
  notices: string[];
}
