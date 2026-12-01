// SPDX-License-Identifier: GPL-3.0-only
import { useCallback, useEffect, useState } from "react";
import { api } from "./api";
import { roomName } from "./rooms";
import type { AppState, TableInfo } from "./types";
import { HelpView } from "./views/HelpView";
import { LayoutsView } from "./views/LayoutsView";
import { PanelView } from "./views/PanelView";
import { RoomsView } from "./views/RoomsView";
import { SettingsView } from "./views/SettingsView";

type View = "panel" | "layouts" | "rooms" | "settings" | "help";

const NAV: { id: View; label: string }[] = [
  { id: "panel", label: "Panel" },
  { id: "layouts", label: "Layouts" },
  { id: "rooms", label: "Salas" },
  { id: "settings", label: "Ajustes" },
  { id: "help", label: "Cómo se usa" },
];

export function App() {
  const [state, setState] = useState<AppState | null>(null);
  const [view, setViewState] = useState<View>(() => {
    const h = window.location.hash.slice(1);
    return NAV.some((n) => n.id === h) ? (h as View) : "panel";
  });
  const setView = (v: View) => {
    setViewState(v);
    window.history.replaceState(null, "", `#${v}`);
  };

  const load = useCallback(async () => setState(await api.getState()), []);

  useEffect(() => {
    void load();
    const t = setInterval(() => void load(), 1500);
    return () => clearInterval(t);
  }, [load]);

  if (!state) return <p className="loading">Cargando Tesela…</p>;

  const apply = async (p: Promise<AppState>) => setState(await p);
  const status = state.blocked
    ? { label: `En pausa por ${roomName(state.blocked)}`, cls: "status alert" }
    : state.paused
      ? { label: "En pausa", cls: "status paused" }
      : { label: "Activo", cls: "status on" };

  return (
    <div className="shell">
      <aside className="rail">
        <div className="brand">
          <span className="mark" aria-hidden>
            <span />
            <span />
            <span />
            <span />
          </span>
          Tesela
        </div>
        <nav aria-label="Secciones">
          <ul>
            {NAV.map((n) => (
              <li key={n.id}>
                <button
                  type="button"
                  className={view === n.id ? "nav on" : "nav"}
                  aria-current={view === n.id ? "page" : undefined}
                  onClick={() => setView(n.id)}
                >
                  {n.label}
                  {n.id === "panel" && state.tables > 0 && <span className="count">{state.tables}</span>}
                </button>
              </li>
            ))}
          </ul>
        </nav>
        <button
          type="button"
          className={status.cls}
          onClick={() => apply(api.setPaused(!state.paused))}
          disabled={!!state.blocked}
          title={state.blocked ? "Cierra la sala bloqueada para reanudar" : state.paused ? "Reanudar" : "Pausar"}
        >
          <span className="dot" aria-hidden />
          {status.label}
        </button>
      </aside>

      <main className="stage">
        {state.notices.length > 0 && (
          <ul className="notices" role="status">
            {state.notices.map((n) => (
              <li key={n}>{n}</li>
            ))}
          </ul>
        )}

        {view === "panel" && (
          <PanelView
            state={state}
            onLock={(t: TableInfo) => apply(api.setLocked(t.id, !t.locked))}
            onRelease={(t: TableInfo) => apply(api.releaseTable(t.id))}
          />
        )}
        {view === "layouts" && (
          <LayoutsView
            state={state}
            onSave={(l) => apply(api.setLayout(l))}
            onSelect={(n) => apply(api.selectLayout(n))}
            onDelete={(n) => apply(api.deleteLayout(n))}
          />
        )}
        {view === "rooms" && <RoomsView state={state} />}
        {view === "settings" && (
          <SettingsView
            state={state}
            onMode={(m) => apply(api.setMode(m))}
            onAutostart={(on) => apply(api.setAutostart(on))}
            onPause={(p) => apply(api.setPaused(p))}
          />
        )}
        {view === "help" && <HelpView />}
      </main>
    </div>
  );
}
