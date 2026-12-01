// SPDX-License-Identifier: GPL-3.0-only
import type { AppState, DetectionMode } from "../types";

interface Props {
  state: AppState;
  onMode: (m: DetectionMode) => void;
  onAutostart: (on: boolean) => void;
  onPause: (p: boolean) => void;
}

export function SettingsView({ state, onMode, onAutostart, onPause }: Props) {
  return (
    <section className="view" aria-labelledby="settings-title">
      <header className="view-head">
        <h1 id="settings-title">Ajustes</h1>
      </header>

      <div className="settings">
        <fieldset className="choice">
          <legend>Cómo reconoce Tesela las mesas</legend>
          <label className={state.mode === "ManualAlt" ? "option on" : "option"}>
            <input type="radio" name="mode" checked={state.mode === "ManualAlt"} onChange={() => onMode("ManualAlt")} />
            <span>
              <strong>Manual: Alt + arrastrar</strong>
              <span className="option-sub">
                Solo gestiona las ventanas que arrastras con Alt pulsado. Funciona con cualquier sala y no depende de
                perfiles.
              </span>
            </span>
          </label>
          <label className={state.mode === "Auto" ? "option on" : "option"}>
            <input type="radio" name="mode" checked={state.mode === "Auto"} onChange={() => onMode("Auto")} />
            <span>
              <strong>Automática por sala</strong>
              <span className="option-sub">
                Coloca sola cada mesa nueva de las salas con perfil. No consulta ninguna tecla.
              </span>
            </span>
          </label>
        </fieldset>

        <div className="toggles">
          <label className="switch">
            <input type="checkbox" checked={state.autostart} onChange={(e) => onAutostart(e.target.checked)} />
            <span>
              <strong>Iniciar con Windows</strong>
              <span className="option-sub">Tesela arranca en la bandeja al iniciar sesión.</span>
            </span>
          </label>
          <label className="switch">
            <input type="checkbox" checked={state.paused} onChange={(e) => onPause(e.target.checked)} />
            <span>
              <strong>Pausar la gestión</strong>
              <span className="option-sub">Las mesas se quedan donde están hasta que reanudes.</span>
            </span>
          </label>
        </div>

        <p className="footnote">
          La configuración se guarda en %APPDATA%\Tesela\config.json. Tesela no se conecta a Internet.
        </p>
      </div>
    </section>
  );
}
