// SPDX-License-Identifier: GPL-3.0-only
/** Human names for room profile ids. */
const NAMES: Record<string, string> = {
  pokerstars_es: "PokerStars.es",
  winamax: "Winamax",
  "888poker": "888poker",
  ggpoker: "GGPoker",
};

export function roomName(id: string | null): string {
  if (!id) return "Ventana manual";
  return NAMES[id] ?? id;
}

/** Closest common ratio for an aspect value, e.g. 1.333 -> "4:3". */
export function aspectLabel(a: number): string {
  const common: [number, string][] = [
    [4 / 3, "4:3"],
    [16 / 10, "16:10"],
    [16 / 9, "16:9"],
    [3 / 2, "3:2"],
  ];
  const [, label] = common.reduce((best, c) => (Math.abs(c[0] - a) < Math.abs(best[0] - a) ? c : best));
  return label;
}

const SUITS = ["♠", "♥", "♦", "♣"] as const;

/** Each monitor is a suit: spades for the first, hearts for the second, and so on. */
export function suitFor(monitorIndex: number): { suit: string; red: boolean } {
  const suit = SUITS[((monitorIndex % 4) + 4) % 4];
  return { suit, red: suit === "♥" || suit === "♦" };
}
