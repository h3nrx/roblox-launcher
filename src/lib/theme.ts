export const THEMES = [
  { id: "black", label: "Black", swatch: "#000000" },
  { id: "midnight", label: "Midnight", swatch: "#080a12" },
  { id: "graphite", label: "Graphite", swatch: "#141414" },
] as const;

export type ThemeId = (typeof THEMES)[number]["id"];

const KEY = "roblox-launcher.theme";

export function loadTheme(): ThemeId {
  const saved = localStorage.getItem(KEY);
  return THEMES.some((t) => t.id === saved) ? (saved as ThemeId) : "black";
}

export function applyTheme(id: ThemeId) {
  document.documentElement.dataset.theme = id;
  localStorage.setItem(KEY, id);
}

export const GROUP_COLORS = ["#7aa2ff", "#4ade80", "#f5b544", "#f472b6", "#a78bfa", "#22d3ee", "#fb923c"];

export function groupColor(color: string | null | undefined, index: number): string {
  return color ?? GROUP_COLORS[index % GROUP_COLORS.length];
}
