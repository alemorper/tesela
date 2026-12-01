// @vitest-environment jsdom
// SPDX-License-Identifier: GPL-3.0-only
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { resetDemo } from "./api";
import { App } from "./App";

beforeEach(() => {
  resetDemo();
  window.history.replaceState(null, "", "#");
});
afterEach(cleanup);

const open = async () => {
  const r = render(<App />);
  await screen.findByRole("heading", { name: "Seis mesas" });
  return r;
};

describe("Panel", () => {
  it("draws every slot as a card and marks occupied ones", async () => {
    const { container } = await open();
    // demo: 2 monitors, 2x3 grid -> 12 slots, 3 tables
    expect(screen.getAllByTestId("slot")).toHaveLength(12);
    expect(container.querySelectorAll(".card.dealt")).toHaveLength(3);
  });

  it("lists tables by room and never shows window titles", async () => {
    await open();
    expect(screen.getAllByText("PokerStars.es").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Ventana manual").length).toBeGreaterThan(0);
  });

  it("locks and releases a table", async () => {
    await open();
    const lockButtons = screen.getAllByRole("button", { name: "Bloquear" });
    fireEvent.click(lockButtons[0]);
    await waitFor(() => expect(screen.getAllByRole("button", { name: "Desbloquear" })).toHaveLength(2));
    fireEvent.click(screen.getAllByRole("button", { name: "Soltar" })[0]);
    await screen.findByText(/2 mesas en juego/);
  });
});

describe("Layouts", () => {
  it("edits the grid with clamping and saves a new layout", async () => {
    await open();
    fireEvent.click(screen.getByRole("button", { name: "Layouts" }));
    fireEvent.click(screen.getByRole("button", { name: "Nuevo layout" }));
    const cols = screen.getByLabelText("Columnas") as HTMLInputElement;
    fireEvent.change(cols, { target: { value: "999" } });
    expect(cols.value).toBe("31");
    fireEvent.change(screen.getByLabelText("Nombre"), { target: { value: "Ocho mesas" } });
    fireEvent.change(cols, { target: { value: "4" } });
    fireEvent.click(screen.getByRole("button", { name: "Crear y usar" }));
    const saved = await screen.findByRole("navigation", { name: "Layouts guardados" });
    expect(within(saved).getByText("Ocho mesas")).toBeTruthy();
    expect(within(saved).getByText("En uso")).toBeTruthy();
  });

  it("refuses duplicate names", async () => {
    await open();
    fireEvent.click(screen.getByRole("button", { name: "Layouts" }));
    fireEvent.change(screen.getByLabelText("Nombre"), { target: { value: "Cuatro mesas" } });
    expect(screen.getByText("Ya existe un layout con ese nombre.")).toBeTruthy();
    expect((screen.getByRole("button", { name: "Guardar y usar" }) as HTMLButtonElement).disabled).toBe(true);
  });
});

describe("Ajustes y salas", () => {
  it("defaults to manual Alt+drag detection", async () => {
    await open();
    fireEvent.click(screen.getByRole("button", { name: "Ajustes" }));
    expect((screen.getByRole("radio", { name: /Manual: Alt/ }) as HTMLInputElement).checked).toBe(true);
  });

  it("shows GGPoker as blocked", async () => {
    await open();
    fireEvent.click(screen.getByRole("button", { name: "Salas" }));
    expect(screen.getByText("Bloqueada")).toBeTruthy();
  });

  it("pauses from the status button", async () => {
    await open();
    fireEvent.click(screen.getByRole("button", { name: /Activo/ }));
    expect(await screen.findByRole("button", { name: /En pausa/ })).toBeTruthy();
  });
});

describe("Aviso legal", () => {
  it("shows copyright, licence and no-warranty notice in the help view", async () => {
    await open();
    fireEvent.click(screen.getByRole("button", { name: "Cómo se usa" }));
    const about = screen.getByRole("contentinfo", { name: "Acerca de Tesela" });
    expect(within(about).getByText(/GPL-3.0-only/)).toBeTruthy();
    expect(within(about).getByText(/sin ninguna garantía/)).toBeTruthy();
  });
});
