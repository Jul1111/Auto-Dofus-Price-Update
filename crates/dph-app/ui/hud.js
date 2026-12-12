// HUD : dernier prix posé, action en cours, pause. Réglages : HUD_SIZE, HUD_SHAPE, HUD_OPACITY,
// HUD_CONTENT (both | action | state | dot), HUD_AUTOHIDE, HUD_HISTORY, ACCENT.
"use strict";
const T = window.__TAURI__;
const invoke = (cmd, args) => T.core.invoke(cmd, args);
const listen = (ev, cb) => T.event.listen(ev, (e) => cb(e.payload));
const $ = (s) => document.querySelector(s);
const fmt = (n) => Number(n).toLocaleString("fr-FR").replace(/[  ]/g, " ");
const ACCENTS = { amber: "#FFD34D", blue: "#5CB8FF", green: "#5BE38F", pink: "#FF6B87", violet: "#B596FF" };
const NAMES = { sell: "Vente", optimize: "Meilleur lot", sell_all: "Tout vendre", relist: "Remise", relist_all: "Toute la liste", read_test: "Lecture", calibrate_auto: "Calibration" };
const KEYS = { ctrl: "Ctrl", alt: "Alt", shift: "Maj" };
const keyLabel = (c) => String(c || "").split("+").filter(Boolean).map((p) => KEYS[p] || (p.length === 1 ? p.toUpperCase() : p.replace(/^f(\d+)$/, "F$1"))).join("+");

let cfg = {}, paused = false, hideTimer = null, last = null;

function apply() {
  document.documentElement.style.setProperty("--op", String(cfg.HUD_OPACITY ?? 0.9));
  document.documentElement.style.setProperty("--accent-base", ACCENTS[cfg.ACCENT] || ACCENTS.amber);
  const ct = cfg.HUD_CONTENT || "both";
  $("#hud").className = ["hud", cfg.HUD_SHAPE || "card", cfg.HUD_SIZE || "normal", paused ? "paused" : "", ct === "dot" ? "dot-only" : ""].join(" ");
  render();
}

function render() {
  const ct = cfg.HUD_CONTENT || "both";
  const showText = ct !== "dot", showPrice = ct === "both" || ct === "action";
  $("#key").textContent = paused || !showText ? "" : keyLabel((cfg.HOTKEYS || {}).sell);
  if (!showText) { $("#l1").textContent = ""; $("#l2").textContent = ""; $("#hist").textContent = ""; return; }
  if (paused) { $("#l1").textContent = "Raccourcis ignorés"; $("#l2").textContent = "En pause"; $("#hist").textContent = ""; return; }
  if (!last) { $("#l1").textContent = "Prêt"; $("#l2").textContent = ""; $("#hist").textContent = ""; return; }
  $("#l1").textContent = ct === "action" ? last.label : `${last.label}${last.hint ? " · " + last.hint : ""}`;
  $("#l2").innerHTML = showPrice && last.price != null ? `${fmt(last.price)}<small>kamas</small>` : "";
  $("#hist").textContent = cfg.HUD_HISTORY && showPrice ? (last.prev || []).map(fmt).join("  ·  ") : "";
}

function setDot(cls) { $("#dot").className = "dot " + (cls || ""); }

function wake() {
  $("#hud").classList.remove("gone");
  clearTimeout(hideTimer);
  const s = Number(cfg.HUD_AUTOHIDE || 0);
  if (s > 0) hideTimer = setTimeout(() => $("#hud").classList.add("gone"), s * 1000);
}

// Nom de l'objet et prix précédents : dernières lignes de l'historique.
async function fromHistory(r, action) {
  let item = "", prev = [];
  try {
    const h = await invoke("history", { limit: 6 });
    const ci = h.header.indexOf("item"), cp = h.header.indexOf("new_price");
    if (h.rows.length && ci >= 0) item = h.rows[0][ci] || "";
    if (cp >= 0) prev = h.rows.slice(1).map((row) => Number(row[cp])).filter((n) => n > 0).slice(0, 2);
  } catch (e) { /* historique indisponible */ }
  const lot = r.lot ? ` ×${r.lot}` : "";
  last = { label: (item || NAMES[action] || "Prix") + lot, hint: "", price: r.new_price, prev };
  render();
}

listen("config", (c) => { cfg = c; apply(); });
listen("busy", (b) => {
  if (!b.busy) return;
  setDot("busy");
  if (!paused && (cfg.HUD_CONTENT || "both") !== "dot") $("#l1").textContent = (NAMES[b.action] || "En cours") + "…";
  wake();
});
listen("result", (p) => {
  const r = p.result || {};
  setDot((r.level === "ok" ? "" : r.level) + " pulse");
  if (r.new_price != null) fromHistory(r, p.action);
  else { last = { label: r.hint || NAMES[p.action] || "", hint: r.level === "ok" ? "" : r.message, price: null, prev: [] }; render(); }
  wake();
});
listen("status", (s) => {
  if (s.paused === paused) return;
  paused = !!s.paused;
  setDot(paused ? "warn" : "");
  apply(); wake();
});
// Le HUD peut démarrer avant le moteur : get_state est réessayé jusqu'à ce qu'il réponde.
(async function init() {
  for (let i = 0; i < 150; i++) {
    try {
      const s = await invoke("get_state");
      cfg = s.config || {}; paused = !!s.paused; if (paused) setDot("warn"); apply(); wake();
      return;
    } catch (e) { await new Promise((r) => setTimeout(r, 200)); }
  }
})();
