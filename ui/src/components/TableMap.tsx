// SPDX-License-Identifier: GPL-3.0-only
import { useEffect, useRef, useState } from "react";
import { boundsOf, gridSlots, selectMonitors } from "../preview";
import { roomName, suitFor } from "../rooms";
import type { Layout, MonitorView, TableInfo } from "../types";

interface Props {
  monitors: MonitorView[];
  layout: Layout;
  tables?: TableInfo[];
  width?: number;
  /** Animate cards being dealt the first time the map appears. */
  deal?: boolean;
}

function Lock() {
  return (
    <svg className="lock" viewBox="0 0 12 14" width="10" height="12" aria-label="bloqueada" role="img">
      <path d="M3 6V4a3 3 0 0 1 6 0v2" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <rect x="1" y="6" width="10" height="7.5" rx="1.5" fill="currentColor" />
    </svg>
  );
}

/** Fits the map to its container, up to `max` pixels wide. */
function useFitWidth(max: number) {
  const ref = useRef<HTMLDivElement>(null);
  const [w, setW] = useState(max);
  useEffect(() => {
    const el = ref.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(([e]) => setW(Math.max(240, Math.min(max, e.contentRect.width))));
    ro.observe(el);
    return () => ro.disconnect();
  }, [max]);
  return { ref, w };
}

/**
 * Scaled mock-up of the real monitors. Every slot is a playing card: the corner index is the
 * slot number in fill order and the suit identifies the monitor.
 */
export function TableMap({ monitors, layout, tables = [], width = 640, deal = false }: Props) {
  const fit = useFitWidth(width);
  width = fit.w;
  const bounds = boundsOf(monitors);
  const scale = width / bounds.w;
  const active = selectMonitors(layout, monitors);
  const bySlot = new Map(tables.filter((t) => t.slot !== null).map((t) => [t.slot as number, t]));

  let slotNumber = 0;
  // Slot numbers follow fill order, i.e. the order of active monitors.
  const numbering = new Map<string, number>();
  for (const m of active) {
    numbering.set(m.id, slotNumber);
    slotNumber += layout.rows * layout.cols;
  }

  return (
    <div className="map-fit" ref={fit.ref}>
      <div
        className="map"
        style={{ width, height: Math.max(80, bounds.h * scale) }}
        role="img"
        aria-label={`Mapa de ${monitors.length} monitores con ${slotNumber} huecos`}
      >
      {monitors.map((m, mi) => {
        const on = numbering.has(m.id);
        const { suit, red } = suitFor(active.findIndex((a) => a.id === m.id));
        const base = numbering.get(m.id) ?? 0;
        return (
          <div
            key={m.id}
            className={on ? "screen" : "screen off"}
            style={{
              left: (m.work_area.x - bounds.x) * scale,
              top: (m.work_area.y - bounds.y) * scale,
              width: m.work_area.w * scale,
              height: m.work_area.h * scale,
            }}
          >
            <span className="screen-name">
              {on ? <span className={red ? "suit red" : "suit"}>{suit}</span> : null} Monitor {mi + 1}
              {!on && " (excluido)"}
            </span>
            {on &&
              gridSlots({ x: 0, y: 0, w: m.work_area.w, h: m.work_area.h }, layout.rows, layout.cols, layout.gap).map(
                (s, i) => {
                  const n = base + i + 1;
                  const t = bySlot.get(n);
                  return (
                    <div
                      key={n}
                      className={t ? "card dealt" : "card empty"}
                      data-testid="slot"
                      style={{
                        left: s.x * scale,
                        top: s.y * scale,
                        width: s.w * scale,
                        height: s.h * scale,
                        animationDelay: deal ? `${(n - 1) * 45}ms` : undefined,
                      }}
                      data-deal={deal || undefined}
                    >
                      <span className={red ? "index red" : "index"}>
                        {n}
                        <small>{suit}</small>
                      </span>
                      {t && (
                        <span className="card-body">
                          {roomName(t.room)}
                          {t.locked && <Lock />}
                        </span>
                      )}
                      <span className={red ? "index flip red" : "index flip"} aria-hidden>
                        {n}
                        <small>{suit}</small>
                      </span>
                    </div>
                  );
                },
              )}
          </div>
        );
      })}
      </div>
    </div>
  );
}
