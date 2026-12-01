// SPDX-License-Identifier: GPL-3.0-only
import { aspectLabel, roomName } from "../rooms";
import type { AppState } from "../types";

export function RoomsView({ state }: { state: AppState }) {
  const count = (id: string) => state.table_list.filter((t) => t.room === id).length;
  return (
    <section className="view" aria-labelledby="rooms-title">
      <header className="view-head">
        <h1 id="rooms-title">Salas</h1>
        <p className="lede">
          Los perfiles dicen cómo reconocer cada sala, su proporción y su tamaño mínimo. Tesela solo lee el nombre del
          programa y de la ventana; nunca el contenido de la mesa.
        </p>
      </header>
      <ul className="rooms">
        {state.rooms.map((r) => (
          <li key={r.id} className={r.blocked ? "room blocked" : "room"}>
            <div className="room-head">
              <h2>{roomName(r.id)}</h2>
              <span className={r.blocked ? "tag alert" : r.verified ? "tag ok" : "tag"}>
                {r.blocked ? "Bloqueada" : r.verified ? "Perfil verificado" : "Perfil sin verificar"}
              </span>
            </div>
            {r.blocked ? (
              <p className="room-note">
                Tesela se pausa mientras esta sala está abierta y no toca ninguna de sus ventanas. Cierra Tesela antes de
                abrirla.
              </p>
            ) : (
              <dl className="room-facts">
                <div>
                  <dt>Programa</dt>
                  <dd>{r.process.join(", ")}</dd>
                </div>
                <div>
                  <dt>Proporción</dt>
                  <dd>{aspectLabel(r.aspect)}</dd>
                </div>
                <div>
                  <dt>Tamaño mínimo</dt>
                  <dd>
                    {r.min_size.w} × {r.min_size.h}
                  </dd>
                </div>
                <div>
                  <dt>Mesas ahora</dt>
                  <dd>{count(r.id)}</dd>
                </div>
              </dl>
            )}
          </li>
        ))}
      </ul>
      <p className="footnote">
        Los perfiles sin verificar se completarán con datos reales de cada sala. Mientras tanto, el modo Alt + arrastrar
        funciona con cualquier ventana.
      </p>
    </section>
  );
}
