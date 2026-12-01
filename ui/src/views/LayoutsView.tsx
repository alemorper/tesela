// SPDX-License-Identifier: GPL-3.0-only
import { useEffect, useState } from "react";
import { TableMap } from "../components/TableMap";
import { clampLayout } from "../preview";
import type { AppState, Layout, MonitorSelection } from "../types";

interface Props {
  state: AppState;
  onSave: (l: Layout) => Promise<void>;
  onSelect: (name: string) => Promise<void>;
  onDelete: (name: string) => Promise<void>;
}

type Kind = "All" | "Only" | "Exclude";
const kindOf = (s: MonitorSelection): Kind => (s === "All" ? "All" : "Only" in s ? "Only" : "Exclude");

function uniqueName(base: string, taken: string[]): string {
  if (!taken.includes(base)) return base;
  let i = 2;
  while (taken.includes(`${base} ${i}`)) i++;
  return `${base} ${i}`;
}

export function LayoutsView({ state, onSave, onSelect, onDelete }: Props) {
  const [selected, setSelected] = useState(state.layout.name);
  const source = state.layouts.find((l) => l.name === selected) ?? state.layout;
  const [draft, setDraft] = useState<Layout>(source);
  const [isNew, setIsNew] = useState(false);
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    if (!isNew) setDraft(source);
    // Only re-sync when the selection changes, not on every poll.
  }, [selected]);

  const names = state.layouts.map((l) => l.name);
  const dirty = isNew || JSON.stringify(draft) !== JSON.stringify(source);
  const nameClash = draft.name !== source.name && names.includes(draft.name);
  const set = (patch: Partial<Layout>) => {
    setSaved(false);
    setDraft(clampLayout({ ...draft, ...patch }));
  };
  const kind = kindOf(draft.monitors);
  const firstId = state.monitors[0]?.id ?? "";

  const startNew = (from?: Layout) => {
    const base = from ?? { ...state.layout, rows: 2, cols: 2, compact: false };
    setIsNew(true);
    setSaved(false);
    setDraft({ ...base, name: uniqueName(from ? `${from.name} copia` : "Nuevo layout", names) });
  };

  const save = async () => {
    await onSave(draft);
    setIsNew(false);
    setSelected(draft.name);
    setSaved(true);
  };

  return (
    <section className="view" aria-labelledby="layouts-title">
      <header className="view-head">
        <h1 id="layouts-title">Layouts</h1>
        <p className="lede">Cada layout define cuántas mesas caben por monitor y cómo se comportan al soltarlas.</p>
      </header>

      <div className="layouts">
        <nav className="layout-list" aria-label="Layouts guardados">
          <ul>
            {state.layouts.map((l) => (
              <li key={l.name}>
                <button
                  type="button"
                  className={l.name === selected && !isNew ? "pick on" : "pick"}
                  aria-pressed={l.name === selected && !isNew}
                  onClick={() => {
                    setIsNew(false);
                    setSelected(l.name);
                  }}
                >
                  <span className="pick-name">{l.name}</span>
                  <span className="pick-sub">
                    {l.rows} × {l.cols}
                    {l.name === state.layout.name && <span className="in-use">En uso</span>}
                  </span>
                </button>
              </li>
            ))}
            {isNew && (
              <li>
                <span className="pick on draft">{draft.name}</span>
              </li>
            )}
          </ul>
          <div className="list-actions">
            <button type="button" onClick={() => startNew()}>
              Nuevo layout
            </button>
            <button type="button" onClick={() => startNew(source)}>
              Duplicar
            </button>
          </div>
        </nav>

        <div className="editor">
          <div className="felt small">
            <TableMap monitors={state.monitors} layout={draft} width={520} />
          </div>

          <div className="fields">
            <label className="field wide">
              <span>Nombre</span>
              <input type="text" maxLength={64} value={draft.name} onChange={(e) => set({ name: e.target.value })} />
            </label>
            {nameClash && <p className="field-error">Ya existe un layout con ese nombre.</p>}

            <fieldset>
              <legend>Rejilla por monitor</legend>
              <label className="field">
                <span>Filas</span>
                <input type="number" min={1} max={31} value={draft.rows} onChange={(e) => set({ rows: +e.target.value })} />
              </label>
              <label className="field">
                <span>Columnas</span>
                <input type="number" min={1} max={31} value={draft.cols} onChange={(e) => set({ cols: +e.target.value })} />
              </label>
              <label className="field">
                <span>Separación entre mesas (px)</span>
                <input type="number" min={0} max={200} value={draft.gap} onChange={(e) => set({ gap: +e.target.value })} />
              </label>
            </fieldset>

            <fieldset>
              <legend>Al soltar una mesa</legend>
              <label className="field">
                <span>Distancia de imán (px)</span>
                <input
                  type="number"
                  min={0}
                  value={draft.snap_radius}
                  onChange={(e) => set({ snap_radius: +e.target.value })}
                />
              </label>
              <label className="field">
                <span>Si el hueco está ocupado</span>
                <select
                  value={draft.on_occupied}
                  onChange={(e) => set({ on_occupied: e.target.value as Layout["on_occupied"] })}
                >
                  <option value="Swap">Intercambiar las mesas</option>
                  <option value="Push">Empujar la otra al siguiente hueco</option>
                </select>
              </label>
              <label className="check">
                <input type="checkbox" checked={draft.compact} onChange={(e) => set({ compact: e.target.checked })} />
                <span>Al cerrar una mesa, subir las siguientes para no dejar huecos</span>
              </label>
            </fieldset>

            <fieldset>
              <legend>Monitores</legend>
              <label className="field">
                <span>Usar</span>
                <select
                  value={kind}
                  onChange={(e) => {
                    const k = e.target.value as Kind;
                    set({ monitors: k === "All" ? "All" : k === "Only" ? { Only: firstId } : { Exclude: [] } });
                  }}
                >
                  <option value="All">Todos los monitores</option>
                  <option value="Only">Solo uno</option>
                  <option value="Exclude">Todos menos algunos</option>
                </select>
              </label>
              {kind !== "All" &&
                state.monitors.map((m, i) => {
                  const sel = draft.monitors;
                  const checked = sel !== "All" && ("Only" in sel ? sel.Only === m.id : sel.Exclude.includes(m.id));
                  return (
                    <label className="check" key={m.id}>
                      <input
                        type={kind === "Only" ? "radio" : "checkbox"}
                        name="monitor"
                        checked={checked}
                        onChange={(e) => {
                          if (kind === "Only") set({ monitors: { Only: m.id } });
                          else {
                            const cur = sel !== "All" && "Exclude" in sel ? sel.Exclude : [];
                            set({ monitors: { Exclude: e.target.checked ? [...cur, m.id] : cur.filter((x) => x !== m.id) } });
                          }
                        }}
                      />
                      <span>
                        {kind === "Exclude" ? "Excluir monitor" : "Monitor"} {i + 1} ({m.work_area.w} × {m.work_area.h})
                      </span>
                    </label>
                  );
                })}
            </fieldset>

            <div className="actions">
              <button type="button" className="primary" onClick={save} disabled={!draft.name.trim() || nameClash}>
                {isNew ? "Crear y usar" : "Guardar y usar"}
              </button>
              {!isNew && source.name !== state.layout.name && (
                <button type="button" onClick={() => onSelect(source.name)}>
                  Usar sin cambios
                </button>
              )}
              {dirty && (
                <button
                  type="button"
                  className="quiet"
                  onClick={() => {
                    setIsNew(false);
                    setDraft(source);
                  }}
                >
                  Descartar cambios
                </button>
              )}
              {!isNew && state.layouts.length > 1 && (
                <button type="button" className="danger" onClick={() => onDelete(source.name)}>
                  Eliminar
                </button>
              )}
              {saved && !dirty && <span className="saved" role="status">Guardado y en uso</span>}
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}
