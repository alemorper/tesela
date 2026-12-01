// SPDX-License-Identifier: GPL-3.0-only
import { COPYRIGHT_HOLDER, COPYRIGHT_YEAR, LICENSE_NAME } from "../legal";

export function HelpView() {
  return (
    <section className="view" aria-labelledby="help-title">
      <header className="view-head">
        <h1 id="help-title">Cómo se usa</h1>
      </header>

      <div className="help">
        <ol className="steps">
          <li>
            <strong>Elige un layout.</strong> En Layouts decide cuántas mesas por monitor quieres y guárdalo.
          </li>
          <li>
            <strong>Abre tus mesas</strong> en la sala como siempre.
          </li>
          <li>
            <strong>Mantén Alt y arrastra</strong> la ventana de una mesa. Verás el contorno de los huecos.
          </li>
          <li>
            <strong>Suéltala cerca de un hueco.</strong> Se encaja y toma su tamaño. Si estaba ocupado, las mesas se
            intercambian o la otra se empuja, según el layout.
          </li>
          <li>
            <strong>Recoloca</strong> arrastrando sin Alt. Para dejar de gestionarla, pulsa Soltar en el panel.
          </li>
        </ol>

        <div className="never">
          <h2>Lo que Tesela nunca hace</h2>
          <ul>
            <li>Leer la pantalla, las cartas o las estadísticas de la mesa.</li>
            <li>Pulsar botones, apostar o escribir en la mesa por ti.</li>
            <li>Abrir mesas o elegir dónde sentarte.</li>
            <li>Leer historiales de manos o ficheros de la sala.</li>
            <li>Conectarse a Internet.</li>
            <li>Funcionar con GGPoker: si está abierto, Tesela se pausa.</li>
          </ul>
        </div>
      </div>

      <footer className="about" aria-labelledby="about-title">
        <h2 id="about-title">Acerca de Tesela</h2>
        <p>
          Tesela © {COPYRIGHT_YEAR} {COPYRIGHT_HOLDER}. Es software libre: puedes usarlo, estudiarlo, compartirlo y
          modificarlo bajo la licencia {LICENSE_NAME}.
        </p>
        <p>
          Se distribuye sin ninguna garantía. El texto completo de la licencia está en el fichero LICENSE junto al
          programa y en gnu.org/licenses/gpl-3.0.
        </p>
      </footer>
    </section>
  );
}
