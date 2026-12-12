// ThorBro UI – color themes. Every color in css/*.css is a token on :root; a theme only sets a few
// base colors here and the rest (lines, soft fills, shadows, hover tints) is derived from them,
// so the whole app follows. No animation: the change is instant.
//
// - A theme is { bg, panel, ink, accent, hi, danger, on, shadow }: page, cards, text, the main
//   color (selection, OK), the one main action, errors, text on filled colors, shadow color.
// - "forest" is the look from css/tokens.css and sets nothing. "custom" uses five colors the user picks.
// - The choice lives in localStorage ("thorbro.theme", custom colors in "thorbro.theme.custom").
// - This file runs in <head> (applies the theme before the first paint); the pickers on the Start
//   page are wired when the page is ready (setupThemePicker).
"use strict";

const THEMES = {
  forest:   { name: "Forest" },
  midnight: { name: "Midnight", bg: "#12161f", panel: "#1b2130", ink: "#E3E8F5", accent: "#7FB0E8", hi: "#F2B66D", danger: "#FF9C9C", on: "#12161f", shadow: "#080a10" },
  dusk:     { name: "Dusk", bg: "#1c1826", panel: "#272235", ink: "#EADFF0", accent: "#B79CE8", hi: "#FF9E6B", danger: "#FF8FA3", on: "#1c1826", shadow: "#0f0c16" },
  aurora:   { name: "Aurora", bg: "#0f1a1c", panel: "#17272a", ink: "#DDF3EE", accent: "#5FD6B0", hi: "#A58CFF", danger: "#FF8E9E", on: "#0f1a1c", shadow: "#070e0f" },
  cherry:   { name: "Cherry", bg: "#1f1719", panel: "#2b2023", ink: "#F5E6E1", accent: "#E58F9B", hi: "#F0B04F", danger: "#FF8A7A", on: "#1f1719", shadow: "#0e0809" },
  paper:    { name: "Paper", bg: "#F3EFE3", panel: "#FFFDF6", ink: "#2a2d26", accent: "#55743b", hi: "#B05E0C", danger: "#B5412C", on: "#FFFFFF", shadow: "#cfc8b2" },
  contrast: { name: "High contrast", bg: "#000000", panel: "#111111", ink: "#FFFFFF", accent: "#7CE08A", hi: "#FFD23F", danger: "#FF7A70", on: "#000000", shadow: "#2a2a2a" },
  custom:   { name: "Custom colors" },
};
const CUSTOM_DEFAULT = { bg: "#1a1e1f", panel: "#252a2a", ink: "#EFE7D2", accent: "#8fa7a0", hi: "#FF9C84" };
const THEME_KEYS = ["--bg", "--panel", "--panel-2", "--panel-raised", "--ink", "--ink-rgb", "--ink-line", "--ink-soft", "--ink-rule", "--ink-divider", "--ink-faint", "--ink-tint", "--ink-tint-soft",
  "--mute", "--body", "--sage", "--sage-shadow", "--sage-soft", "--sage-light", "--sage-line", "--sage-fill", "--orange", "--orange-shadow", "--orange-soft",
  "--danger", "--danger-soft", "--on-color", "--shadow-color", "--backdrop"];

const hexToRgb = (hex) => { const n = parseInt(hex.slice(1), 16); return [n >> 16, (n >> 8) & 255, n & 255]; };
const rgbToHex = (rgb) => "#" + rgb.map((v) => Math.round(Math.max(0, Math.min(255, v))).toString(16).padStart(2, "0")).join("");
/** Mix of two hex colors, `t` = share of `b` (0..1). */
const mixHex = (a, b, t) => { const x = hexToRgb(a), y = hexToRgb(b); return rgbToHex(x.map((v, i) => v + (y[i] - v) * t)); };
const alpha = (hex, a) => `rgba(${hexToRgb(hex).join(", ")}, ${a})`;
const luma = (hex) => { const [r, g, b] = hexToRgb(hex); return (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255; };

/** All tokens of a theme from its base colors. */
function themeTokens(t) {
  const dark = luma(t.bg) < 0.5;
  const toward = dark ? "#ffffff" : "#000000";
  return {
    "--bg": t.bg, "--panel": t.panel,
    "--panel-2": mixHex(t.panel, toward, 0.06), "--panel-raised": mixHex(t.panel, toward, 0.035),
    "--ink": t.ink, "--ink-rgb": hexToRgb(t.ink).join(", "),
    "--ink-line": alpha(t.ink, 0.78), "--ink-soft": alpha(t.ink, 0.7), "--ink-rule": alpha(t.ink, 0.5), "--ink-divider": alpha(t.ink, 0.3),
    "--ink-faint": alpha(t.ink, 0.16), "--ink-tint": alpha(t.ink, 0.12), "--ink-tint-soft": alpha(t.ink, 0.06),
    "--mute": mixHex(t.ink, t.bg, 0.25), "--body": mixHex(t.ink, t.bg, 0.15),
    "--sage": t.accent, "--sage-shadow": mixHex(t.accent, t.shadow, 0.55), "--sage-soft": alpha(t.accent, 0.16),
    "--sage-light": mixHex(t.accent, "#ffffff", 0.3), "--sage-line": alpha(t.accent, 0.7), "--sage-fill": alpha(t.accent, 0.35),
    "--orange": t.hi, "--orange-shadow": mixHex(t.hi, t.shadow, 0.6), "--orange-soft": alpha(t.hi, 0.14),
    "--danger": t.danger, "--danger-soft": alpha(t.danger, 0.14),
    "--on-color": t.on, "--shadow-color": t.shadow, "--backdrop": alpha(t.shadow, 0.72),
    "color-scheme": dark ? "dark" : "light",
  };
}

const THEME_STORE = {
  id() { try { return localStorage.getItem("thorbro.theme") || "forest"; } catch (_) { return "forest"; } },
  custom() { try { return { ...CUSTOM_DEFAULT, ...JSON.parse(localStorage.getItem("thorbro.theme.custom") || "{}") }; } catch (_) { return { ...CUSTOM_DEFAULT }; } },
};

/** Applies a theme to the page (and remembers it when `save`). Unknown ids fall back to Forest. */
function applyTheme(id, { save = false } = {}) {
  if (!THEMES[id]) id = "forest";
  const root = document.documentElement;
  for (const key of THEME_KEYS) root.style.removeProperty(key);
  root.style.removeProperty("color-scheme");
  const base = id === "custom" ? { ...THEMES.custom, ...THEME_STORE.custom(), danger: "#FF9C84", on: luma(THEME_STORE.custom().accent) > 0.45 ? "#161616" : "#ffffff", shadow: mixHex(THEME_STORE.custom().bg, "#000000", 0.5) } : THEMES[id];
  if (base.bg) for (const [key, value] of Object.entries(themeTokens(base))) root.style.setProperty(key, value);
  root.dataset.theme = id;
  if (save) { try { localStorage.setItem("thorbro.theme", id); } catch (_) { /* private mode: not remembered */ } }
}

applyTheme(THEME_STORE.id());

const CUSTOM_FIELDS = [["bg", "Background"], ["panel", "Cards"], ["ink", "Text"], ["accent", "Accent"], ["hi", "Main action"]];

/** Wires the theme select and the five color pickers on the Start page. */
function setupThemePicker() {
  const select = document.querySelector("#theme-select");
  const box = document.querySelector("#theme-custom");
  if (!select || !box) return;
  select.replaceChildren(...Object.entries(THEMES).map(([id, theme]) => new Option(theme.name, id)));
  select.value = THEME_STORE.id();
  const custom = THEME_STORE.custom();
  box.replaceChildren(...CUSTOM_FIELDS.map(([key, label]) => {
    const wrap = document.createElement("label");
    wrap.className = "color-field";
    const input = document.createElement("input");
    input.type = "color";
    input.value = custom[key];
    input.oninput = () => {
      const next = { ...THEME_STORE.custom(), [key]: input.value };
      try { localStorage.setItem("thorbro.theme.custom", JSON.stringify(next)); } catch (_) { /* not remembered */ }
      applyTheme("custom", { save: true });
    };
    wrap.append(input, document.createTextNode(label));
    return wrap;
  }));
  const sync = () => box.classList.toggle("hidden", select.value !== "custom");
  select.onchange = () => { applyTheme(select.value, { save: true }); sync(); };
  sync();
}
document.addEventListener("DOMContentLoaded", setupThemePicker);
