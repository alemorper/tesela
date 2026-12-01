// SPDX-License-Identifier: GPL-3.0-only
import { TableMap } from "../components/TableMap";
import { roomName, suitFor } from "../rooms";
import { selectMonitors } from "../preview";
import type { AppState, TableInfo } from "../types";

interface Props {
  state: AppState;
  onLock: (t: TableInfo) => void;
  onRelease: (t: TableInfo) => void;
}

export function PanelView({ state, onLock, onRelease }: Props) {
  const active = selectMonitors(state.layout, state.monitors);
  const capacity = active.length * state.layout.rows * state.layout.cols;
  const free = Math.max(0, capacity - state.tables);

  return (
    <section className="view" aria-labelledby="panel-title">
      <header className="view-head">
        <h1 id="panel-title">{state.layout.name}</h1>
        <p className="lede">
          {state.tables === 0
            ? "Ninguna mesa en juego todavía."
            : `${state.tables} ${state.tables === 1 ? "mesa" : "mesas"} en juego, ${free} ${free === 1 ? "hueco libre" : "huecos libres"}.`}
          {state.waiting > 0 && ` ${state.waiting} esperando hueco.`}
        </p>
      </header>

      <div className="felt">
        <TableMap monitors={state.monitors} layout={state.layout} tables={state.table_list} width={720} deal />
      </div>

      <div className="split">
        <div>
          <h2>Mesas en juego</h2>
          {state.table_list.length === 0 ? (
            <p className="empty">
              {state.mode === "ManualAlt"
                ? "Mantén Alt y arrastra la ventana de una mesa hasta un hueco. Se encaja y toma su tamaño."
                : "Abre una mesa en una sala con perfil y Tesela la colocará en el primer hueco libre."}
            </p>
          ) : (
            <ul className="rows">
              {state.table_list.map((t) => {
                const mi = active.findIndex((m) => m.id === t.monitor);
                const { suit, red } = suitFor(Math.max(0, mi));
                return (
                  <li key={t.id} className="row">
                    <span className={red ? "pip red" : "pip"} aria-label={t.slot ? `Hueco ${t.slot}` : "Sin hueco"}>
                      {t.slot ?? "–"}
                      {t.slot && <small>{suit}</small>}
                    </span>
                    <span className="row-main">
                      <strong>{roomName(t.room)}</strong>
                      <span className="row-sub">
                        {t.slot === null
                          ? "Esperando un hueco libre"
                          : t.rebellious
                            ? "La sala no acepta el tamaño; no se vuelve a mover hasta que la arrastres"
                            : t.locked
                              ? "Bloqueada en su hueco"
                              : `Monitor ${mi + 1}`}
                      </span>
                    </span>
                    <span className="row-actions">
                      <button type="button" onClick={() => onLock(t)} disabled={t.slot === null}>
                        {t.locked ? "Desbloquear" : "Bloquear"}
                      </button>
                      <button type="button" className="quiet" onClick={() => onRelease(t)}>
                        Soltar
                      </button>
                    </span>
                  </li>
                );
              })}
            </ul>
          )}
        </div>

        <aside className="facts" aria-label="Resumen">
          <dl>
            <div>
              <dt>Detección</dt>
              <dd>{state.mode === "ManualAlt" ? "Alt + arrastrar" : "Automática por sala"}</dd>
            </div>
            <div>
              <dt>Rejilla</dt>
              <dd>
                {state.layout.rows} × {state.layout.cols} por monitor
              </dd>
            </div>
            <div>
              <dt>Monitores en uso</dt>
              <dd>
                {active.length} de {state.monitors.length}
              </dd>
            </div>
            <div>
              <dt>Al soltar en un hueco ocupado</dt>
              <dd>{state.layout.on_occupied === "Swap" ? "Intercambiar" : "Empujar"}</dd>
            </div>
          </dl>
        </aside>
      </div>
    </section>
  );
}
