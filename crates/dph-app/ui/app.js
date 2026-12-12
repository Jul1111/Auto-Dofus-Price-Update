// Dofus Price Helper : fenêtre principale (interface hybride OLED + Translucide).
// Données : commandes Tauri (get_state, set_config, stats, history…) et événements du moteur
// (status, busy, result, reading, calibration, log, loop, config, glass, nav).
"use strict";
(function () {
const T = window.__TAURI__;
const invoke = (cmd, args) => T.core.invoke(cmd, args);
const listen = (ev, cb) => T.event.listen(ev, (e) => cb(e.payload));
const win = T.window.getCurrentWindow();

/* ------------------------------------------------------------------ utilitaires */
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const esc = (s) => String(s == null ? "" : s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
const fmt = (n) => (n == null || n === "" || isNaN(n) ? "—" : Number(n).toLocaleString("fr-FR", { maximumFractionDigits: 2 }).replace(/[  ]/g, " "));
const norm = (s) => String(s || "").normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
const KEYNAMES = { ctrl: "Ctrl", alt: "Alt", shift: "Maj", "page up": "Page préc.", "page down": "Page suiv.", insert: "Inser", home: "Début", pause: "Pause", "scroll lock": "Arrêt défil", space: "Espace", delete: "Suppr", end: "Fin" };
const keyLabel = (combo) => String(combo || "").split("+").filter(Boolean).map((p) => KEYNAMES[p] || (p.length === 1 ? p.toUpperCase() : p.replace(/^f(\d+)$/, "F$1")));
const kbdSeq = (combo, cls) => {
  const parts = keyLabel(combo);
  return parts.length ? `<span class="keys${cls ? " " + cls : ""}">${parts.map((p) => `<kbd>${esc(p)}</kbd>`).join("")}</span>` : `<span class="keys${cls ? " " + cls : ""}"><kbd>—</kbd></span>`;
};

/* ------------------------------------------------------------------ icônes (style Lucide) */
const ICONS = {
  download: '<path d="M12 3v12"/><path d="m7 10 5 5 5-5"/><path d="M5 21h14"/>',
  home: '<path d="M3 10.5 12 3l9 7.5"/><path d="M5 9.5V21h14V9.5"/><path d="M9.5 21v-6h5v6"/>',
  list: '<path d="M9 6h12M9 12h12M9 18h12"/><path d="M4 6h.01M4 12h.01M4 18h.01"/>',
  clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
  crosshair: '<circle cx="12" cy="12" r="9"/><path d="M22 12h-4M6 12H2M12 6V2M12 22v-4"/>',
  keyboard: '<rect x="2" y="5" width="20" height="14" rx="2"/><path d="M6 9h.01M10 9h.01M14 9h.01M18 9h.01M6 13h.01M18 13h.01M10 13h4M7 16h10"/>',
  activity: '<path d="M22 12h-4l-3 9L9 3l-3 9H2"/>',
  coins: '<circle cx="8" cy="8" r="6"/><path d="M18.09 10.37A6 6 0 1 1 10.34 18"/><path d="M7 6h1v4"/><path d="m16.71 13.88.7.71-2.82 2.82"/>',
  cursor: '<path d="M4 4l7.07 17 2.51-7.39L21 11.07z"/><path d="m13.5 13.5 5 5"/>',
  palette: '<circle cx="13.5" cy="6.5" r="1"/><circle cx="17.5" cy="10.5" r="1"/><circle cx="8.5" cy="7.5" r="1"/><circle cx="6.5" cy="12.5" r="1"/><path d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.93 0 1.65-.75 1.65-1.69 0-.44-.18-.84-.44-1.13-.29-.29-.44-.65-.44-1.13a1.64 1.64 0 0 1 1.67-1.67h2c3.05 0 5.56-2.5 5.56-5.55C21.97 6.01 17.46 2 12 2z"/>',
  settings: '<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/>',
  scan: '<path d="M3 7V5a2 2 0 0 1 2-2h2M17 3h2a2 2 0 0 1 2 2v2M21 17v2a2 2 0 0 1-2 2h-2M7 21H5a2 2 0 0 1-2-2v-2"/><path d="M7 12h10"/>',
  eye: '<path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z"/><circle cx="12" cy="12" r="3"/>',
  pause: '<rect x="6" y="4" width="4" height="16" rx="1"/><rect x="14" y="4" width="4" height="16" rx="1"/>',
  play: '<path d="M7 4.5v15l12-7.5z"/>',
  stop: '<rect x="5" y="5" width="14" height="14" rx="2"/>',
  layers: '<path d="m12 2 10 5-10 5L2 7z"/><path d="m2 17 10 5 10-5"/><path d="m2 12 10 5 10-5"/>',
  check: '<path d="M20 6 9 17l-5-5"/>',
  checkc: '<circle cx="12" cy="12" r="9"/><path d="m8.5 12 2.5 2.5 4.5-5"/>',
  alert: '<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"/><path d="M12 9v4M12 17h.01"/>',
  x: '<path d="M18 6 6 18M6 6l12 12"/>',
  updown: '<path d="m7 15 5 5 5-5M7 9l5-5 5 5"/>',
  chevr: '<path d="m9 18 6-6-6-6"/>',
  chevd: '<path d="m6 9 6 6 6-6"/>',
  copy: '<rect x="8" y="8" width="14" height="14" rx="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>',
  folder: '<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>',
  refresh: '<path d="M3 12a9 9 0 0 1 15-6.7L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-15 6.7L3 16"/><path d="M8 16H3v5"/>',
  shield: '<path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/><path d="m9 12 2 2 4-4"/>',
  monitor: '<rect x="2" y="3" width="20" height="14" rx="2"/><path d="M8 21h8M12 17v4"/>',
  store: '<path d="M3 9 4.5 4h15L21 9"/><path d="M3 9h18v1.5a3 3 0 0 1-6 0 3 3 0 0 1-6 0 3 3 0 0 1-6 0z"/><path d="M5 13.5V21h14v-7.5"/>',
  ban: '<circle cx="12" cy="12" r="9"/><path d="m5.6 5.6 12.8 12.8"/>',
  tdown: '<path d="m22 17-8.5-8.5-5 5L2 7"/><path d="M16 17h6v-6"/>',
  tag: '<path d="M12.6 2.6A2 2 0 0 0 11.2 2H4a2 2 0 0 0-2 2v7.2a2 2 0 0 0 .6 1.4l8.7 8.7a2.4 2.4 0 0 0 3.4 0l6.6-6.6a2.4 2.4 0 0 0 0-3.4z"/><circle cx="7.5" cy="7.5" r="1.5"/>',
  zap: '<path d="M13 2 3 14h9l-1 8 10-12h-9z"/>',
  rotate: '<path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5"/>',
  file: '<path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><path d="M14 2v6h6M8 13h8M8 17h6"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 16v-4M12 8h.01"/>',
  target: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="5"/><circle cx="12" cy="12" r="1"/>',
  user: '<circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/>',
  sliders: '<path d="M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M1 14h6M9 8h6M17 16h6"/>',
  enter: '<path d="M20 4v7a4 4 0 0 1-4 4H4"/><path d="m9 10-5 5 5 5"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  edit: '<path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z"/>',
  trash: '<path d="M3 6h18M8 6V4h8v2M19 6l-1 14H6L5 6"/>',
  coin: '<circle cx="12" cy="12" r="10"/><circle cx="12" cy="12" r="6.5"/><path d="M10 9v6M10 12l3-3M10 12l3 3"/>',
};
const ic = (n, cls) => `<svg class="ic${cls ? " " + cls : ""}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICONS[n] || ""}</svg>`;

/* ------------------------------------------------------------------ navigation */
const NAV = [
  { section: "Général", items: [
    { id: "accueil", label: "Accueil", icon: "home" },
    { id: "ventes", label: "Ventes en cours", icon: "list" },
    { id: "historique", label: "Historique", icon: "clock" } ] },
  { section: "Outils", items: [
    { id: "calibration", label: "Calibration", icon: "crosshair" },
    { id: "raccourcis", label: "Raccourcis", icon: "keyboard" },
    { id: "diagnostic", label: "Diagnostic", icon: "activity" } ] },
  { section: "Réglages", items: [
    { id: "prix", label: "Prix et garde-fous", icon: "coins" },
    { id: "saisie", label: "Saisie et vente", icon: "cursor" },
    { id: "apparence", label: "Apparence et HUD", icon: "palette" },
    { id: "application", label: "Application", icon: "settings" } ] },
];
const PAGES = {}, ORDER = [];
NAV.forEach((sec) => sec.items.forEach((it) => { PAGES[it.id] = Object.assign({ section: sec.section }, it); ORDER.push(it.id); }));
const DESC = {
  prix: "Comment le prix proposé est calculé, et les limites qui évitent de vendre à perte.",
  saisie: "Comment le prix est saisi dans le jeu, et quand la vente part.",
  apparence: "Rendu de la fenêtre et HUD affiché par-dessus le jeu.",
  application: "Détection du jeu, comportement de la fenêtre et lecture des chiffres.",
  calibration: "Indique à l'outil où se trouvent les éléments de l'HDV sur votre écran.",
  raccourcis: "Touches globales. Elles agissent quand Dofus est au premier plan.",
  ventes: "Mettre à jour les ventes déjà en ligne (HDV, onglet Vente, « Mes ventes »).",
  historique: "Tout ce que l'outil a posé, remis ou refusé (fichier d'historique).",
  diagnostic: "Journal de la session et informations utiles en cas de souci.",
};

/* ------------------------------------------------------------------ réglages (clés du fichier de config) */
const HK_LABELS = {
  sell: "Vendre ou mettre à jour", sell_all: "Tout vendre au même prix", optimize: "Lot au meilleur prix",
  relist: "Remettre sous le moins cher", relist_all: "Mettre à jour toute la liste",
  pause: "Arrêter le parcours en cours", hud: "Afficher ou masquer le HUD", toggle_window: "Afficher ou masquer la fenêtre",
  cheatsheet: "Ouvrir la page des raccourcis", show_zones: "Ouvrir la calibration", quit: "Quitter l'outil",
  calibrate_auto: "Calibration automatique", calibrate_anchor: "Repère : titre « Hôtel de vente » (×2)",
  calibrate_table: "Tableau des prix (×2)", calibrate_qty: "Menu « Quantité » (×2)", calibrate_field: "Champ « Prix du lot »",
  calibrate_button: "Bouton « Mettre en vente »", calibrate_avg: "Prix moyen (×2)", calibrate_count: "Compteur de lots (×2)",
  calibrate_mine: "Prix actuel, secours (×2)", calibrate_modify: "Bouton « Modifier »", calibrate_rows: "Lignes de « Mes ventes » (×2)",
  calibrate_name: "Nom de l'objet (×2)",
};
const HK_GROUPS = [
  ["Vendre", ["sell", "sell_all", "optimize", "relist", "relist_all"]],
  ["Divers", ["pause", "hud", "toggle_window", "cheatsheet", "show_zones", "quit"]],
  ["Calibration", ["calibrate_auto", "calibrate_anchor", "calibrate_table", "calibrate_qty", "calibrate_field", "calibrate_button",
    "calibrate_avg", "calibrate_count", "calibrate_mine", "calibrate_modify", "calibrate_rows", "calibrate_name"]],
];
const opts = (pairs) => pairs.map(([v, l]) => ({ v, l }));
const SETTINGS = [
  // Prix et garde-fous
  { key: "UNDERCUT_VALUE", page: "prix", group: "Calcul du prix", label: "Écart sous le moins cher", help: "De combien passer sous le prix le plus bas du tableau.", type: "number", unit: () => (cfg.UNDERCUT_MODE === "percent" ? "%" : "kamas"), step: 1, keywords: "undercut baisse" },
  { key: "UNDERCUT_MODE", page: "prix", group: "Calcul du prix", label: "Type d'écart", help: "En kamas ou en pourcentage.", type: "seg", options: opts([["fixed", "Kamas"], ["percent", "Pourcentage"]]) },
  { key: "ROUNDING", page: "prix", group: "Calcul du prix", label: "Arrondi", help: "Arrondit le prix proposé.", type: "select", options: opts([["none", "Aucun"], ["down_10", "Dizaine inférieure"], ["down_100", "Centaine inférieure"], ["end_9", "Finit par 9"]]) },
  { key: "MIN_PRICE", page: "prix", group: "Calcul du prix", label: "Prix minimum", help: "Jamais en dessous.", type: "number", unit: "kamas", step: 1 },
  { key: "TIE_TOLERANCE", page: "prix", group: "Calcul du prix", label: "Tolérance d'égalité", help: "Écart sous lequel deux prix sont considérés comme égaux.", type: "slider", min: 0, max: 5, step: 0.5, scale: 100, unit: "%" },
  { key: "FLOOR_RATIO", page: "prix", group: "Garde-fous", label: "Prix plancher", help: "Part du prix moyen sous laquelle on ne descend pas.", type: "slider", min: 30, max: 100, step: 5, scale: 100, unit: "% du moyen", keywords: "plancher moyen" },
  { key: "FLOOR_MODE", page: "prix", group: "Garde-fous", label: "Si le prix passe sous le plancher", help: "Ce que fait l'outil face à un prix cassé.", type: "select", options: opts([["floor", "Poser au plancher"], ["keep", "Garder mon prix"], ["stop", "S'arrêter (suspect)"]]) },
  { key: "MIN_CONFIDENCE", page: "prix", group: "Garde-fous", label: "Confiance minimale de lecture", help: "En dessous, la lecture est refusée.", type: "slider", min: 0, max: 100, step: 5, unit: "%", keywords: "ocr lecture fiabilite" },
  { key: "MAX_RATIO", page: "prix", group: "Garde-fous", label: "Écart maximal entre lots", help: "Au-delà, un prix est jugé suspect.", type: "number", unit: "×", step: 0.5 },
  { key: "OWN_PRICE_TTL", page: "prix", group: "Garde-fous", label: "Mémoire de mes prix", help: "Durée pendant laquelle un prix posé est reconnu comme le mien.", type: "number", unit: "min", step: 1, scale: 1 / 60 },
  // Saisie et vente
  { key: "AUTO_PASTE", page: "saisie", group: "Saisie du prix", label: "Coller le prix automatiquement", help: "Sinon, le prix est seulement copié (à coller avec Ctrl+V).", type: "toggle" },
  { key: "CLICK_FIELD", page: "saisie", group: "Saisie du prix", label: "Cliquer sur « Prix du lot » avant de coller", help: "Utile si le champ perd le focus.", type: "toggle" },
  { key: "INPUT_METHOD", page: "saisie", group: "Saisie du prix", label: "Méthode de saisie", help: "Coller est plus rapide ; taper passe par le clavier.", type: "seg", options: opts([["paste", "Coller"], ["type", "Taper"]]) },
  { key: "CLEAR_METHOD", page: "saisie", group: "Saisie du prix", label: "Effacer l'ancien prix avec", type: "seg", options: opts([["backspace", "Retour arrière"], ["ctrl_a", "Tout sélectionner"]]) },
  { key: "RESTORE_CLIPBOARD", page: "saisie", group: "Saisie du prix", label: "Restaurer le presse-papiers", help: "Remet ce que vous aviez copié avant.", type: "toggle" },
  { key: "SMART_F1", page: "saisie", group: "Validation", label: "F1 intelligent", help: "Vend un objet ou met à jour la vente sélectionnée, selon l'écran.", type: "toggle" },
  { key: "AUTO_VALIDATE", page: "saisie", group: "Validation", label: "Mettre en vente automatiquement (Entrée)", help: "La vente part sans vérification manuelle du prix.", type: "toggle", risky: true },
  { key: "VERIFY_BEFORE_ENTER", page: "saisie", group: "Validation", label: "Relire « Prix du lot » avant de valider", help: "Bloque la vente si le champ ne contient pas le bon prix.", type: "toggle" },
  { key: "SELL_ALL_MAX", page: "saisie", group: "Tout vendre (F2)", label: "Lots au maximum par passage", type: "number", unit: "lots", step: 1 },
  { key: "SELL_ALL_DELAY", page: "saisie", group: "Tout vendre (F2)", label: "Pause entre deux lots", type: "number", unit: "s", step: 0.1 },
  { key: "VERIFY_COUNT", page: "saisie", group: "Tout vendre (F2)", label: "Vérifier la quantité restante", help: "S'arrête quand il n'y a plus rien à vendre.", type: "toggle" },
  { key: "RELIST_AUTO", page: "saisie", group: "Mettre à jour toute la liste (Ctrl+F3)", label: "Activer « Toute la liste »", help: "L'outil clique et fait défiler seul. Mode le plus risqué vis-à-vis des CGU d'Ankama.", type: "toggle", risky: true },
  { key: "RELIST_MAX", page: "saisie", group: "Mettre à jour toute la liste (Ctrl+F3)", label: "Ventes au maximum par passage", type: "number", unit: "ventes", step: 1 },
  { key: "RELIST_DELAY", page: "saisie", group: "Mettre à jour toute la liste (Ctrl+F3)", label: "Pause entre deux ventes", type: "number", unit: "s", step: 0.1 },
  { key: "RELIST_CONFIRM_ENTER", page: "saisie", group: "Mettre à jour toute la liste (Ctrl+F3)", label: "Valider la confirmation avec Entrée", type: "toggle" },
  { key: "RELIST_SUMMARY", page: "saisie", group: "Mettre à jour toute la liste (Ctrl+F3)", label: "Résumé à la fin du parcours", type: "toggle" },
  // Apparence et HUD
  { key: "UI_STYLE", page: "apparence", group: "Apparence", label: "Rendu de la fenêtre", help: "OLED : noir pur, le plus lisible et le plus léger. Translucide : verre fin et lumière d'ambiance prise sur ce qu'il y a derrière la fenêtre.", type: "seg", options: opts([["classic", "OLED"], ["glass", "Translucide"]]), keywords: "oled noir transparence verre translucide mica acrylic fond" },
  { key: "THEME", page: "apparence", group: "Apparence", label: "Couleurs de la fenêtre", help: "Automatique : en mode Translucide, la fenêtre passe en clair quand ce qu'il y a derrière est clair. En mode OLED, elle reste toujours sombre.", type: "seg", options: opts([["dark", "Toujours sombre"], ["auto", "Automatique"]]), keywords: "theme clair sombre adaptatif" },
  { key: "ACCENT", page: "apparence", group: "Apparence", label: "Couleur d'accent", type: "color" },
  { key: "UI_SCALE", page: "apparence", group: "Apparence", label: "Taille de l'interface", type: "slider", min: 80, max: 150, step: 10, scale: 100, unit: "%", keywords: "zoom" },
  { key: "ANIMATIONS", page: "apparence", group: "Apparence", label: "Animations", type: "toggle" },
  { key: "HUD", page: "apparence", group: "HUD par-dessus le jeu", label: "Afficher le HUD", help: "Petit panneau qui montre le dernier prix. Les clics le traversent.", type: "toggle", keywords: "overlay incrustation" },
  { key: "HUD_SIZE", page: "apparence", group: "HUD par-dessus le jeu", label: "Taille du HUD", type: "seg", options: opts([["small", "Petit"], ["normal", "Normal"], ["large", "Grand"]]) },
  { key: "HUD_SHAPE", page: "apparence", group: "HUD par-dessus le jeu", label: "Forme du HUD", type: "seg", options: opts([["card", "Carte"], ["pill", "Pilule"], ["minimal", "Minimal"]]) },
  { key: "HUD_CONTENT", page: "apparence", group: "HUD par-dessus le jeu", label: "Contenu du HUD", type: "select", options: opts([["both", "État et prix"], ["action", "Prix seulement"], ["state", "État seulement"], ["dot", "Point coloré seulement"]]) },
  { key: "HUD_OPACITY", page: "apparence", group: "HUD par-dessus le jeu", label: "Opacité du HUD", type: "slider", min: 30, max: 100, step: 5, scale: 100, unit: "%" },
  { key: "HUD_AUTOHIDE", page: "apparence", group: "HUD par-dessus le jeu", label: "Masquer le HUD après", type: "select", num: true, options: opts([[0, "Jamais"], [10, "10 s"], [30, "30 s"], [60, "1 min"]]) },
  { key: "HUD_HISTORY", page: "apparence", group: "HUD par-dessus le jeu", label: "Derniers prix dans le HUD", help: "Ajoute les deux prix précédents sous le dernier.", type: "toggle" },
  // Application
  { key: "REQUIRE_FOCUS", page: "application", group: "Jeu", label: "N'agir que si Dofus est au premier plan", help: "Les raccourcis sont ignorés ailleurs.", type: "toggle" },
  { key: "WINDOW_PROCESS", page: "application", group: "Jeu", label: "Processus du jeu", type: "text", placeholder: "dofus" },
  { key: "WINDOW_TITLE", page: "application", group: "Jeu", label: "Titre de la fenêtre du jeu contient", type: "text", placeholder: " - Release" },
  { key: "ALWAYS_ON_TOP", page: "application", group: "Fenêtre", label: "Toujours au premier plan", type: "toggle" },
  { key: "TRAY", page: "application", group: "Fenêtre", label: "Icône dans la zone de notification", type: "toggle" },
  { key: "TRAY_MINIMIZE", page: "application", group: "Fenêtre", label: "Fermer = réduire dans la zone de notification", type: "toggle" },
  { key: "FAST_DIGITS", page: "application", group: "Lecture des prix", label: "Lecture rapide des chiffres", help: "Modèles appris, Tesseract en secours.", type: "toggle", keywords: "ocr tesseract" },
  { key: "CHECK_UPDATES", page: "application", group: "Mises à jour", label: "Vérifier les mises à jour au démarrage", help: "Une nouvelle version est annoncée ; rien ne s'installe sans votre accord.", type: "toggle", keywords: "version maj update nouvelle" },
  // Calibration
  { key: "AUTO_RECALIBRATE", page: "calibration", group: "Calibration automatique", label: "Recaler si la fenêtre du jeu bouge", type: "toggle" },
  { key: "AUTO_PROFILE", page: "calibration", group: "Profils", label: "Choisir le profil selon le personnage", help: "D'après le titre de la fenêtre du jeu.", type: "toggle" },
];
HK_GROUPS.forEach(([group, names]) => names.forEach((n) => SETTINGS.push({ key: "HOTKEYS." + n, hk: n, page: "raccourcis", group, label: HK_LABELS[n], type: "hotkey" })));
const SET = {}; SETTINGS.forEach((s) => (SET[s.key] = s));
const PRIX_DEFAULTS = { UNDERCUT_MODE: "fixed", UNDERCUT_VALUE: 1, MIN_PRICE: 1, ROUNDING: "none", TIE_TOLERANCE: 0.01, FLOOR_RATIO: 0.7, FLOOR_MODE: "floor", MIN_CONFIDENCE: 60, MAX_RATIO: 5, OWN_PRICE_TTL: 1800 };
const ACCENTS = { amber: ["#FFD34D", "or"], blue: ["#5CB8FF", "bleu"], green: ["#5BE38F", "vert"], pink: ["#FF6B87", "rose"], violet: ["#B596FF", "violet"] };
const PROFILE_COLORS = ["#E0A526", "#4FA3E0", "#7BC47F", "#D9667A", "#9B7BE0", "#4FC1B0"];
const ZONES = [
  ["anchor", "Repère de l'HDV", "calibrate_anchor"], ["table", "Tableau des prix", "calibrate_table"], ["qty", "Quantité", "calibrate_qty"],
  ["avg", "Prix moyen", "calibrate_avg"], ["price_field", "Champ « Prix du lot »", "calibrate_field"], ["sell_button", "Bouton « Mettre en vente »", "calibrate_button"],
  ["count", "Compteur de lots", "calibrate_count"], ["mine", "Prix actuel (secours)", "calibrate_mine"], ["modify_button", "Bouton « Modifier »", "calibrate_modify"],
  ["rows", "Lignes de « Mes ventes »", "calibrate_rows"], ["name", "Nom de l'objet", "calibrate_name"],
];
const ACTION_NAMES = { sell: "Vendre", optimize: "Meilleur lot", sell_all: "Tout vendre", relist: "Remettre une vente", relist_all: "Toute la liste", read_test: "Lecture de l'écran", calibrate_auto: "Calibration automatique" };
const QUICK = [
  ["sell", "Vendre ou mettre à jour", "Pose le prix sur l'objet ou la vente sélectionnée."],
  ["sell_all", "Tout vendre au même prix", "Répète la mise en vente tant que c'est sûr."],
  ["relist", "Remettre sous le moins cher", "Sur la vente sélectionnée."],
  ["optimize", "Lot au meilleur prix", "Choisit ×1, ×10 ou ×100 selon le prix unitaire."],
  ["relist_all", "Mettre à jour toute la liste", "Clique et fait défiler seul."],
];

/* ------------------------------------------------------------------ état */
let cfg = {}, snapshot = {};
const S = {
  page: "accueil", status: null, busy: false, busyAction: null, read: null, readAt: 0, sel: 0, results: [],
  prev: { lowest: 3390, avg: 3600, proposed: null }, histFilter: "all", logFilter: "all", capture: null, calib: null,
  history: { header: [], rows: [] }, stats: null, session: [], log: [], lastRun: null, glass: "none",
  tone: "dark", profileMenu: false, profileForm: null, confirmDelete: false, loop: null,
  upd: null, updState: null, updMsg: "", updProgress: null,
};
const app = $("#app"), main = $("#main"), content = $("#content");

const getVal = (key) => {
  if (key.startsWith("HOTKEYS.")) return (cfg.HOTKEYS || {})[key.slice(8)] || "";
  return cfg[key];
};
const shown = (s) => {
  const v = getVal(s.key);
  return s.scale ? +(Number(v) * s.scale).toFixed(4) : v;
};
const unitOf = (s) => (typeof s.unit === "function" ? s.unit() : s.unit || "");

/* ------------------------------------------------------------------ enregistrement */
let saveTimer = null, pending = {};
function save(patch, delay) {
  Object.assign(pending, patch);
  clearTimeout(saveTimer);
  const flush = async () => {
    const p = pending; pending = {};
    try { cfg = await invoke("set_config", { patch: p }); afterConfig(); }
    catch (e) { toast(String(e), "error"); }
  };
  if (delay) saveTimer = setTimeout(flush, delay); else flush();
}
function setFromUi(s, raw) {
  let v = raw;
  if (s.type === "number" || s.type === "slider") { v = Number(raw); if (isNaN(v)) return; if (s.scale) v = v / s.scale; }
  if (s.num) v = Number(raw);
  cfg[s.key] = v;
  return v;
}

/* ------------------------------------------------------------------ données dérivées */
function calibratedCount() {
  const c = snapshot.calibrated || {};
  return ZONES.filter(([k]) => c[k]).length;
}
const zoneOk = (k) => !!(snapshot.calibrated || {})[k];
function profileColor(name) {
  const set = (cfg.PROFILE_COLORS || {})[name];
  if (set) return set;
  const i = Math.max(0, (snapshot.profiles || []).indexOf(name));
  return PROFILE_COLORS[i % PROFILE_COLORS.length];
}
function historyCols() {
  const h = S.history.header || [];
  const col = (n) => h.indexOf(n);
  return { ts: col("ts"), dt: col("datetime"), action: col("action"), lot: col("lot"), read: col("read_price"), conf: col("confidence"), price: col("new_price"), status: col("status"), item: col("item") };
}
const STATUS_NOTES = { suspect: "Prix jugé suspect (garde-fou)", no_price: "Aucun prix lu", relist_suspect: "Lecture douteuse", not_validated: "Prix saisi, vente non validée", unconfirmed: "Confirmation non vue", floor_keep: "Sous le plancher : prix gardé", at_floor: "Déjà au plancher", cheapest: "Déjà le moins cher", forced: "Forcé" };
function historyItems() {
  const c = historyCols();
  return (S.history.rows || []).map((r) => {
    const g = (i) => (i >= 0 ? r[i] ?? "" : "");
    const action = g(c.action), status = g(c.status);
    let kind = null;
    if (action === "sell") kind = "sell";
    else if (action === "copy") kind = "copy";
    else if (action === "relist") kind = ["not_validated", "unconfirmed"].includes(status) ? "pending" : "relist";
    else if (action === "read" && ["suspect", "no_price", "relist_suspect"].includes(status)) kind = "refused";
    if (!kind) return null;
    const dt = g(c.dt), time = (dt.match(/(\d{2}:\d{2})(:\d{2})?/) || [])[1] || "";
    const day = (dt.match(/^(\d{4})-(\d{2})-(\d{2})/) || []);
    const num = (v) => (v === "" || v == null ? null : Math.round(Number(v)));
    return { kind, time, day: day.length ? `${day[3]}/${day[2]}` : "", item: g(c.item) || "Objet", lot: num(g(c.lot)), price: num(g(c.price)), from: num(g(c.read)), status, note: STATUS_NOTES[status] || "" };
  }).filter(Boolean);
}
const KINDS = { sell: ["ok", "tag", "Vente posée"], copy: ["ok", "copy", "Prix copié"], relist: ["info", "rotate", "Remise"], pending: ["warn", "alert", "Non validée"], refused: ["err", "ban", "Refusée"] };
function lastPrice() {
  const h = historyItems().find((a) => a.price != null && a.kind !== "refused");
  return h ? { item: h.item, lot: h.lot, price: h.price, under: h.from, time: h.time } : null;
}

/* ------------------------------------------------------------------ habillage : barre latérale */
function renderNav() {
  const bad = ZONES.length - calibratedCount();
  $("#nav").innerHTML = NAV.map((sec) => `
    <div class="nav-sec" role="group" aria-labelledby="ns-${norm(sec.section)}">
      <div class="nav-title" id="ns-${norm(sec.section)}">${esc(sec.section)}</div>
      ${sec.items.map((it, i) => `<button class="nav-item" data-nav="${it.id}" title="${esc(it.label)}" ${S.page === it.id ? 'aria-current="page"' : ""}>${ic(it.icon)}<span>${esc(it.label)}</span>${it.id === "calibration" && bad ? `<span class="nav-badge" title="${bad} zone(s) non calibrée(s)">${ic("alert")}${bad}<span class="sr"> zone(s) non calibrée(s)</span></span>` : ""}</button>`).join("")}
    </div>`).join("");
}
function renderToggles() {
  const paused = !!snapshot.paused;
  $("#toggles").innerHTML = `
    <button class="trow" role="switch" aria-checked="${!!cfg.HUD}" data-act="toggle-hud" aria-label="HUD par-dessus le jeu" title="HUD par-dessus le jeu">
      <span class="trow-ic">${ic("layers")}</span>
      <span class="trow-txt"><span class="trow-name">HUD</span><span class="trow-key">${esc(keyLabel((cfg.HOTKEYS || {}).hud).join("+") || "—")}</span></span>
      <span class="track"></span>
    </button>
    <button class="trow pause" role="switch" aria-checked="${paused}" data-act="toggle-pause" aria-label="Pause des raccourcis" title="Pause : F1 à F4 ignorés">
      <span class="trow-ic">${ic("pause")}</span>
      <span class="trow-txt"><span class="trow-name">Pause</span><span class="trow-key">${paused ? "F1 à F4 ignorés" : "Raccourcis actifs"}</span></span>
      <span class="track"></span>
    </button>`;
}
function renderProfile() {
  const name = cfg.PROFILE || "Principal", profiles = snapshot.profiles || [name];
  const done = calibratedCount(), open = S.profileMenu, f = S.profileForm;
  const form = f ? `<div class="pnew"><input id="pfName" type="text" maxlength="30" placeholder="${f === "new" ? "Nom du nouveau profil" : "Nouveau nom"}" aria-label="${f === "new" ? "Nom du nouveau profil" : "Nouveau nom du profil"}" value="${f === "rename" ? esc(name) : ""}"><button class="btn sm primary" data-act="profile-save">${f === "new" ? "Créer" : "Renommer"}</button></div>` : "";
  $("#profile").innerHTML = `
    <div class="pmenu" id="pmenu" role="menu" aria-label="Profils" ${open ? "" : "hidden"}>
      <div class="pm-title">Profils</div>
      ${profiles.map((q) => `<button class="pm-item" role="menuitemradio" aria-checked="${q === name}" data-profile="${esc(q)}" style="--pc:${profileColor(q)}">
        <span class="pm-dot">${esc(q.trim().charAt(0).toUpperCase())}</span><span class="pm-txt">${esc(q)}</span>${q === name ? ic("check", "check") : ""}</button>`).join("")}
      <div class="pm-sep" role="separator"></div>
      <button class="pm-item" role="menuitem" data-act="profile-new">${ic("plus")}<span class="pm-txt">Nouveau profil…</span></button>
      <button class="pm-item" role="menuitem" data-act="profile-rename">${ic("edit")}<span class="pm-txt">Renommer « ${esc(name)} »…</span></button>
      ${profiles.length > 1 ? `<button class="pm-item" role="menuitem" data-act="profile-delete">${ic("trash")}<span class="pm-txt">${S.confirmDelete ? `Confirmer la suppression de « ${esc(name)} »` : `Supprimer « ${esc(name)} »`}</span></button>` : ""}
      ${form}
    </div>
    <button class="pcard" id="pcard" aria-haspopup="menu" aria-expanded="${open}" aria-controls="pmenu" style="--pc:${profileColor(name)}" title="Profil actif : ${esc(name)}">
      <span class="avatar" aria-hidden="true">${esc(name.trim().charAt(0).toUpperCase())}</span>
      <span class="pname">${esc(name)}${cfg.AUTO_PROFILE ? ` <span class="pchar">auto</span>` : ""}</span>
      ${ic("updown")}
      <span class="pdetail">${ic(done === ZONES.length ? "checkc" : "crosshair")}${done} / ${ZONES.length} zones calibrées</span>
    </button>`;
  if (f) { const i = $("#pfName"); if (i) { i.focus(); i.select(); } }
}

/* ------------------------------------------------------------------ habillage : barre du haut */
function gamePills() {
  if (snapshot.paused) return `<span class="pill warn">${ic("pause")}<span class="ptxt">En pause</span></span>`;
  const s = S.status;
  if (!s) return `<span class="pill"><span class="dot"></span><span class="ptxt">Recherche du jeu…</span></span>`;
  const game = !s.watched ? ["", "Jeu non surveillé"] : s.found ? (s.focus ? ["ok", "Jeu détecté"] : ["warn", "Jeu en arrière-plan"]) : ["err", "Jeu introuvable"];
  const hdv = s.panel ? ["ok", s.panel === "relist" ? "HDV : mes ventes" : "HDV ouvert"] : ["", "HDV fermé"];
  return [game, hdv].map(([c, t]) => `<span class="pill ${c}"><span class="dot"></span><span class="ptxt">${t}</span></span>`).join("");
}
function renderTop() {
  const pg = PAGES[S.page];
  $("#crumbs").innerHTML = `<span>${esc(pg.section)}</span>${ic("chevr")}<b>${esc(pg.label)}</b>`;
  const loopRunning = S.busy && ["sell_all", "relist_all"].includes(S.busyAction);
  $("#status").innerHTML = gamePills() + (loopRunning ? `<button class="btn sm warn stopbtn" data-act="stop">${ic("stop")}Arrêter</button>` : "");
  $("#readBtn").innerHTML = S.read === "loading" ? `<span class="spin" aria-hidden="true"></span>Lecture…` : `${ic("scan")}Lire l'écran`;
  $("#readBtn").setAttribute("aria-busy", S.read === "loading");
  main.classList.toggle("is-paused", !!snapshot.paused);
  $("#tbHint").innerHTML = snapshot.paused ? `<span class="pill warn" style="height:22px">${ic("pause")}Raccourcis en pause</span>` : S.busy ? `<span class="pill" style="height:22px"><span class="spin" aria-hidden="true"></span>${esc(ACTION_NAMES[S.busyAction] || "En cours")}…</span>` : S.upd && S.updState !== "downloading" ? `<button class="pill ok uppill" data-act="update-open" title="Voir la mise à jour (page Application)">${ic("download")}${esc(S.upd.tag)} disponible</button>` : "";
}
function renderChrome() { renderNav(); renderToggles(); renderTop(); }

/* ------------------------------------------------------------------ mise à jour de l'outil */
function updateCard() {
  const u = S.upd, st = S.updState, installed = snapshot.install_kind === "installer";
  const mo = (b) => (b / 1048576).toFixed(1).replace(".", ",") + " Mo";
  let body, actions = "";
  if (st === "downloading") {
    const p = S.updProgress, pc = p && p.total ? Math.round((p.done * 100) / p.total) : 0;
    body = `<p class="up-l">${pc >= 100 ? "Installation de" : "Téléchargement de"} <b>${esc(u.tag)}</b>… <span class="mono">${pc} %</span></p><div class="upbar" role="progressbar" aria-valuenow="${pc}" aria-valuemin="0" aria-valuemax="100" aria-label="Téléchargement de la mise à jour"><i style="width:${pc}%"></i></div>`;
  } else if (u) {
    body = `<p class="up-l"><b>${esc(u.tag)}</b> est disponible (vous avez la v${esc(snapshot.version)})${u.size ? ` · ${mo(u.size)}` : ""}.</p>${u.notes ? `<pre class="upnotes">${esc(u.notes)}</pre>` : ""}`;
    actions = u.installable
      ? `<button class="btn primary" data-act="update-install">${ic("download")}Mettre à jour</button>`
      : `<span class="note" style="margin:0">${ic("info")}<span>Cette version ne s'installe pas en un clic : téléchargez-la depuis sa page.</span></span>`;
    actions += `<button class="btn ghost" data-act="update-page" data-val="${esc(u.page_url)}">${ic("file")}Notes de version</button>`;
  } else {
    body = `<p class="up-l">${st === "checking" ? "Vérification…" : esc(S.updMsg || `Version actuelle : v${snapshot.version}.`)}</p>`;
    actions = `<button class="btn" data-act="update-check" ${st === "checking" ? 'disabled aria-busy="true"' : ""}>${st === "checking" ? '<span class="spin" aria-hidden="true"></span>' : ic("refresh")}Vérifier maintenant</button>`;
  }
  const err = st === "error" && S.updMsg ? `<div class="banner err" role="alert">${ic("alert")}<span>${esc(S.updMsg)}</span></div>` : "";
  return `<section class="card tile upcard" aria-labelledby="h-upd">
    <div class="tile-h"><h2 id="h-upd">${ic("download")}Mise à jour de l'outil</h2><span class="chip mono">v${esc(snapshot.version)} · ${installed ? "installée" : "portable"}</span></div>
    ${err}${body}${actions ? `<div class="upact">${actions}</div>` : ""}
    <p class="note">${ic("shield")}<span>Le fichier est vérifié (taille et empreinte SHA-256) avant l'installation. Vos réglages, votre calibration et votre historique sont conservés. ${installed ? "L'installeur ferme l'outil, installe la nouvelle version puis la relance." : "Les fichiers de l'outil sont remplacés, puis il redémarre."}</span></p>
  </section>`;
}
function onUpdate(m) {
  if (m.state === "available") { S.upd = m.release; S.updState = null; S.updMsg = ""; toast(`${m.release.tag} est disponible`, "ok"); }
  else { S.upd = null; S.updState = m.state === "error" ? "error" : "none"; S.updMsg = m.message || ""; }
  renderTop(); if (S.page === "application") renderPage(true);
}

/* ------------------------------------------------------------------ HUD (aperçu) */
function hudHTML(o) {
  o = o || {};
  const lp = lastPrice(), paused = !!snapshot.paused;
  const shape = cfg.HUD_SHAPE || "card", size = { small: "petit", normal: "normal", large: "grand" }[cfg.HUD_SIZE] || "normal", ct = cfg.HUD_CONTENT || "both";
  const showState = ct !== "action", showPrice = ct === "both" || ct === "action";
  let body;
  if (paused) body = `<div class="hud-l1">Raccourcis ignorés</div><div class="hud-l2">${ic("pause")}En pause</div>`;
  else if (ct === "dot") body = "";
  else {
    const l1 = lp && showPrice ? `${esc(lp.item)}${lp.lot ? " ×" + lp.lot : ""}` : "Prêt";
    body = `<div class="hud-l1">${l1}</div>${showPrice && lp ? `<div class="hud-l2"><span class="mono">${fmt(lp.price)}</span>kamas</div>` : ""}`;
  }
  const label = paused ? "HUD : en pause" : lp ? `HUD : ${lp.item}, ${fmt(lp.price)} kamas` : "HUD : prêt";
  const hk = keyLabel((cfg.HOTKEYS || {}).sell).join("+");
  return `<div class="hud f-${shape} s-${o.fixed ? "normal" : size} ${paused ? "is-paused" : ""}" role="img" aria-label="${esc(label)}" style="--hud-op:${cfg.HUD_OPACITY ?? 0.9};${o.zoom ? "zoom:" + o.zoom : ""}">
    ${showState || paused || ct === "dot" ? '<span class="hud-dot"></span>' : ""}<div class="hud-body">${body}</div>${paused || ct === "dot" || !hk ? "" : `<kbd class="hud-k k-accent">${esc(hk)}</kbd>`}
  </div>`;
}

/* ------------------------------------------------------------------ blocs dynamiques */
const DYN = {
  state() {
    const s = S.status || {}, paused = !!snapshot.paused, done = calibratedCount();
    const rows = [
      { i: "monitor", k: "Jeu", v: !S.status ? "Recherche…" : !s.watched ? "Non surveillé" : s.found ? (s.focus ? "Dofus au premier plan" : "Dofus en arrière-plan") : "Fenêtre introuvable", ok: !!(s.found || !s.watched) },
      { i: "store", k: "HDV", v: s.panel ? (s.panel === "relist" ? "Ouvert, mes ventes" : "Ouvert, onglet Vente") : "Fermé", ok: !!s.panel },
      { i: "crosshair", k: "Calibration", v: done === ZONES.length ? "Toutes les zones" : `<button class="v" data-nav="calibration">${done} / ${ZONES.length} zones</button>`, ok: done === ZONES.length, raw: done !== ZONES.length },
      { i: paused ? "pause" : "zap", k: "Raccourcis", v: paused ? "En pause : F1 à F4 ignorés" : "Actifs", ok: !paused },
    ];
    const ready = !paused && s.found && s.panel;
    return `<div class="tile-h"><h2>${ic("activity")}État</h2>${paused ? `<span class="pill warn">${ic("pause")}En pause</span>` : ready ? `<span class="pill ok"><span class="dot"></span>Prêt</span>` : `<span class="pill"><span class="dot"></span>En attente</span>`}</div>
      <div class="srows">${rows.map((r) => `<div class="srow ${r.ok ? "" : "is-warn"}">${ic(r.i)}<span class="k">${r.k}</span>${r.raw ? r.v : `<span class="v">${r.v}</span>`}${ic(r.ok ? "checkc" : "alert", "st " + (r.ok ? "ok" : "warn"))}<span class="sr">${r.ok ? "OK" : "À vérifier"}</span></div>`).join("")}</div>`;
  },
  "hud-home"() {
    const hk = keyLabel((cfg.HOTKEYS || {}).hud).join("+");
    return `<div class="tile-h"><h2>${ic("layers")}Aperçu du HUD</h2></div>
      ${cfg.HUD ? `<div class="scene">${hudHTML({ zoom: 0.76, fixed: true })}<span class="scene-cap">Par-dessus le jeu${hk ? ` · <span class="mono">${esc(hk)}</span>` : ""}</span></div>`
        : `<div class="scene off"><div><p>HUD masqué</p><button class="btn sm" data-act="toggle-hud">${ic("eye")}Afficher</button></div></div>`}`;
  },
  "hud-app"() {
    return cfg.HUD ? `<div class="scene aside-scene">${hudHTML({ zoom: Math.min(1, 236 / ({ small: 220, normal: 260, large: 300 }[cfg.HUD_SIZE] || 260)) })}<span class="scene-cap">Aperçu en direct</span></div>`
      : `<div class="scene off aside-scene"><div><p>HUD masqué</p><button class="btn sm" data-act="toggle-hud">${ic("eye")}Afficher</button></div></div>`;
  },
  actions() {
    const paused = !!snapshot.paused;
    return `<div class="tile-h"><h2>${ic("keyboard")}Actions rapides</h2>${paused ? `<span class="tag warn">${ic("pause")}Ignorées : pause</span>` : `<span class="chip">Touches globales</span>`}</div>
      <ul class="actions ${paused ? "is-paused-list" : ""}">${QUICK.map(([id, label, help]) => {
        const off = id === "relist_all" && !cfg.RELIST_AUTO;
        const h = id === "relist_all" ? (off ? "Désactivé : clique et fait défiler seul (CGU)." : "Actif : clique et fait défiler seul.") : help;
        return `<li class="action ${off ? "is-disabled" : ""}">${kbdSeq((cfg.HOTKEYS || {})[id])}<div><div class="a-label">${esc(label)}</div><div class="a-help">${esc(h)}</div></div>${id === "relist_all" ? `<button class="tag warn" style="border:0" data-goto="RELIST_AUTO" aria-label="Risque CGU, ouvrir le réglage">${ic("alert")}Risque CGU</button>` : ""}</li>`;
      }).join("")}</ul>`;
  },
  flow() {
    const steps = [
      ["scan", "Lit le tableau des prix", `Refus sous ${fmt(cfg.MIN_CONFIDENCE)} % de confiance`],
      ["coins", "Calcule le prix", `Écart −${fmt(cfg.UNDERCUT_VALUE)}${cfg.UNDERCUT_MODE === "percent" ? " %" : " kamas"} · plancher ${fmt(Math.round((cfg.FLOOR_RATIO || 0) * 100))} %`],
      cfg.CLICK_FIELD ? ["cursor", "Clique sur « Prix du lot »", ""] : null,
      ["x", "Efface l'ancien prix", cfg.CLEAR_METHOD === "ctrl_a" ? "Tout sélectionner" : "Retour arrière"],
      cfg.AUTO_PASTE ? [cfg.INPUT_METHOD === "paste" ? "copy" : "keyboard", cfg.INPUT_METHOD === "paste" ? "Colle le prix" : "Tape le prix", cfg.RESTORE_CLIPBOARD ? "Presse-papiers restauré" : ""] : ["copy", "Copie le prix", "Vous collez avec Ctrl+V"],
      cfg.VERIFY_BEFORE_ENTER ? ["eye", "Relit « Prix du lot »", "Bloque si le prix ne correspond pas"] : null,
      cfg.AUTO_VALIDATE ? ["zap", "Met en vente (Entrée)", "Automatique · risqué", "warn"] : ["user", "Vous validez la vente", "Manuel, plus sûr", "last"],
    ].filter(Boolean);
    return `<ol class="flow">${steps.map((s) => `<li class="${s[3] || ""}"><span class="fi">${ic(s[0])}</span><span><b>${s[1]}</b>${s[2] ? `<small>${esc(s[2])}</small>` : ""}</span></li>`).join("")}</ol>`;
  },
  "preview-out"() {
    const r = previewResult();
    const ecart = cfg.UNDERCUT_MODE === "percent" ? `−${fmt(cfg.UNDERCUT_VALUE)} %` : `−${fmt(cfg.UNDERCUT_VALUE)} kamas`;
    const rd = (SET.ROUNDING.options.find((o) => o.v === cfg.ROUNDING) || {}).l || "Aucun";
    const fm = (SET.FLOOR_MODE.options.find((o) => o.v === cfg.FLOOR_MODE) || {}).l || "";
    return `<div class="pv-out ${r.price == null ? "stop" : ""}" aria-live="polite">
        <div class="lbl">Prix proposé</div>
        <div class="big">${r.price == null ? `<span class="mono">${r.stopped ? "Vente arrêtée (suspect)" : "—"}</span>` : `<span class="mono">${fmt(r.price)}</span><small>kamas</small>`}</div>
      </div>
      <ul class="pv-lines">
        <li><span>Écart</span><span>${ecart}</span></li>
        <li><span>Arrondi</span><span>${esc(rd)}</span></li>
        <li class="${r.belowFloor ? "warn" : "ok"}"><span>Plancher (${fmt(Math.round((cfg.FLOOR_RATIO || 0) * 100))} %)</span><span>${fmt(r.floor)} · ${r.belowFloor ? "sous le plancher" : "OK"}</span></li>
        <li><span>Prix minimum</span><span>${fmt(cfg.MIN_PRICE)} kamas</span></li>
        ${r.belowFloor ? `<li class="warn"><span>Action</span><span>${esc(fm)}</span></li>` : ""}
      </ul>`;
  },
};
function previewResult() {
  const avg = +S.prev.avg || 0, base = S.prev.proposed;
  const floor = Math.round(avg * (cfg.FLOOR_RATIO || 0));
  let price = base, belowFloor = false, stopped = false;
  if (price != null && avg > 0 && price < floor) {
    belowFloor = true;
    if (cfg.FLOOR_MODE === "floor") price = floor;
    else if (cfg.FLOOR_MODE === "stop") { price = null; stopped = true; }
  }
  return { price, floor, belowFloor, stopped };
}
async function updatePreview() {
  const v = +S.prev.lowest || 0;
  try { S.prev.proposed = v > 0 ? await invoke("preview_price", { price: Math.round(v) }) : null; } catch (e) { S.prev.proposed = null; }
  const el = $('[data-dyn="preview-out"]'); if (el) el.innerHTML = DYN["preview-out"]();
}
function refreshDynamic() {
  $$("[data-dyn]").forEach((el) => { const f = DYN[el.dataset.dyn]; if (f) el.innerHTML = f(); });
}

/* ------------------------------------------------------------------ contrôles des réglages */
function valueText(s) {
  const v = shown(s);
  switch (s.type) {
    case "toggle": return v ? "Activé" : "Désactivé";
    case "number": case "slider": return `${fmt(v)} ${unitOf(s)}`.trim();
    case "seg": case "select": return ((s.options.find((o) => o.v === getVal(s.key)) || {}).l) || String(v ?? "");
    case "color": return (ACCENTS[v] || ACCENTS.amber)[1];
    case "hotkey": return keyLabel(v).join("+");
    default: return String(v ?? "");
  }
}
function ctl(s) {
  const v = shown(s), L = esc(s.label), id = esc(s.key);
  switch (s.type) {
    case "toggle": return `<button class="sw" role="switch" aria-checked="${!!v}" data-set="${id}" aria-label="${L}"><span class="track"></span></button>`;
    case "seg": return `<div class="seg" role="radiogroup" aria-label="${L}">${s.options.map((o) => `<button role="radio" aria-checked="${o.v === getVal(s.key)}" data-seg="${id}" data-val="${esc(o.v)}">${esc(o.l)}</button>`).join("")}</div>`;
    case "select": return `<div class="selwrap"><select data-sel="${id}" aria-label="${L}">${s.options.map((o) => `<option value="${esc(o.v)}" ${String(o.v) === String(getVal(s.key)) ? "selected" : ""}>${esc(o.l)}</option>`).join("")}</select>${ic("chevd")}</div>`;
    case "number": return `<div class="num"><input type="number" value="${v ?? ""}" step="${s.step || 1}" min="0" data-num="${id}" aria-label="${L} (${esc(unitOf(s))})"><span class="unit">${esc(unitOf(s))}</span></div>`;
    case "slider": { const pc = ((v - s.min) / (s.max - s.min)) * 100;
      return `<div class="rng"><input type="range" min="${s.min}" max="${s.max}" step="${s.step}" value="${v}" data-rng="${id}" aria-label="${L}" style="--p:${pc}%"><output class="mono" id="out-${id}">${fmt(v)} ${esc(unitOf(s))}</output></div>`; }
    case "text": return `<input class="txt" type="text" value="${esc(v)}" data-txt="${id}" aria-label="${L}" placeholder="${esc(s.placeholder || "")}">`;
    case "color": return `<div class="swatches" role="radiogroup" aria-label="${L}">${Object.entries(ACCENTS).map(([k, [hex, nm]]) => `<button class="swatch" role="radio" aria-checked="${k === (ACCENTS[v] ? v : "amber")}" data-color="${k}" style="--c:${hex}" aria-label="Accent ${nm}">${ic("check")}</button>`).join("")}</div>`;
    case "hotkey": return S.capture === s.hk
      ? `<span class="hk-wait" role="status">${ic("keyboard")}Appuyez sur la combinaison… <kbd>Échap</kbd></span>`
      : `${kbdSeq(v)}<button class="btn sm" data-hk="${esc(s.hk)}" aria-label="Changer la touche : ${L}">Changer</button>`;
  }
  return "";
}
function rowHTML(s) {
  const relistOff = s.hk === "relist_all" && !cfg.RELIST_AUTO;
  return `<div class="set-row ${s.risky ? "risky" : ""}" id="set-${esc(s.key)}">
    <div class="set-txt"><div class="set-label">${esc(s.label)}${s.risky ? `<span class="tag warn">${ic("alert")}Risqué</span>` : ""}${relistOff ? `<span class="tag warn">${ic("ban")}Désactivé (CGU)</span>` : ""}</div>${s.help ? `<div class="set-help">${esc(s.help)}</div>` : ""}</div>
    <div class="set-ctl">${ctl(s)}</div>
  </div>`;
}
function groupsHTML(page) {
  const list = SETTINGS.filter((s) => s.page === page);
  const groups = [...new Set(list.map((s) => s.group))];
  return groups.map((g) => `<section class="card group"><h2 class="group-h">${esc(g)}</h2><div>${list.filter((s) => s.group === g).map(rowHTML).join("")}</div></section>`).join("");
}
function head(id, right) { return `<div class="phead"><div><h1>${esc(PAGES[id].label)}</h1><p>${esc(DESC[id] || "")}</p></div>${right || ""}</div>`; }
function tessBanner() {
  const t = snapshot.tesseract || {};
  if (t.ok && !t.warn) return "";
  return `<div class="banner ${t.ok ? "" : "err"}" role="alert">${ic("alert")}<span>${esc(t.warn || "Tesseract introuvable : la lecture de secours ne marchera pas.")}</span></div>`;
}

/* ------------------------------------------------------------------ pages */
const PAGE = {
  accueil() {
    const lp = lastPrice(), st = S.stats || {}, acts = historyItems().slice(0, 7);
    const kamas = st.kamas == null ? "—" : st.kamas >= 1e6 ? (st.kamas / 1e6).toFixed(1).replace(".", ",") + " M" : fmt(st.kamas);
    const tiles = [["tag", fmt(st.sold ?? 0), "Prix posés aujourd'hui"], ["rotate", fmt(st.relisted ?? 0), "Ventes remises aujourd'hui"], ["coins", kamas, "Kamas mis en vente aujourd'hui"], ["eye", st.fast_pct == null ? "—" : st.fast_pct + " %", "Lectures rapides"]];
    return tessBanner() + `<div class="bento">
      <section class="card tile t-price" aria-labelledby="h-lp">
        <svg class="coin-deco" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1" aria-hidden="true">${ICONS.coin}</svg>
        <div class="tile-h"><h2 id="h-lp">${ic("tag")}Dernier prix posé</h2>${lp && lp.time ? `<span class="chip mono">${ic("clock")}${esc(lp.time)}</span>` : ""}</div>
        ${lp ? `<div class="lp-item"><span>${esc(lp.item)}</span>${lp.lot ? `<span class="lot">×${lp.lot}</span>` : ""}</div>
        <div class="lp-price"><span class="lp-num mono">${fmt(lp.price)}</span><span class="cur">kamas</span></div>
        ${lp.under != null && lp.under > lp.price ? `<div class="lp-sub">${ic("tdown")}<span><span class="mono">${fmt(lp.under - lp.price)}</span> kamas sous le moins cher (<span class="mono">${fmt(lp.under)}</span>)</span></div>` : lp.message ? `<div class="lp-sub">${esc(lp.message)}</div>` : ""}
        <div class="lp-actions"><button class="btn sm" data-act="copy" data-val="${lp.price}">${ic("copy")}Copier le prix</button><button class="btn sm ghost" data-nav="historique">Historique ${ic("chevr")}</button></div>`
        : `<p class="empty">Aucun prix posé pour l'instant. Ouvrez l'HDV, sélectionnez un objet et appuyez sur ${kbdSeq((cfg.HOTKEYS || {}).sell)}.</p>`}
      </section>
      <section class="card tile t-state" data-dyn="state"></section>
      <section class="card tile t-hud" data-dyn="hud-home"></section>
      ${tiles.map(([i, v, l]) => `<section class="card tile t-stat"><span class="stat-ic">${ic(i)}</span><div class="stat-txt"><span class="stat-v mono">${esc(v)}</span><span class="stat-l">${esc(l)}</span></div></section>`).join("")}
      <section class="card tile t-actions" data-dyn="actions"></section>
      <section class="card tile t-activity">
        <div class="tile-h"><h2>${ic("clock")}Activité récente</h2><button class="link" data-nav="historique">Tout voir ${ic("chevr")}</button></div>
        ${acts.length ? `<ul class="acts">${acts.map((a) => { const k = KINDS[a.kind]; return `<li class="act">
          <span class="t mono">${esc(a.time)}</span>
          <span class="kind ${k[0]}">${ic(k[1])}${k[2]}</span>
          <span class="it"><span>${esc(a.item)}${a.lot ? ` <span class="lot">×${a.lot}</span>` : ""}</span>${a.kind === "refused" || a.kind === "pending" ? `<span class="note">${esc(a.note)}</span>` : ""}</span>
          <span class="pr">${a.price != null && a.kind !== "refused" ? `<b>${fmt(a.price)}</b>${a.from != null ? `<small>‹ ${fmt(a.from)}</small>` : ""}` : `<span class="none">Non posé</span>`}</span>
        </li>`; }).join("")}</ul>` : `<p class="empty">Rien pour l'instant : l'historique se remplit à chaque prix posé.</p>`}
      </section>
    </div>`;
  },
  prix() {
    return head("prix", `<button class="btn sm ghost" data-act="reset-prix">${ic("rotate")}Valeurs par défaut</button>`) + `<div class="settings with-aside"><div class="groups">${groupsHTML("prix")}</div>
      <aside class="aside"><section class="card preview">
        <div class="tile-h"><h2>${ic("eye")}Aperçu du calcul</h2><span class="tag ok">En direct</span></div>
        <label class="fld">Moins cher dans le tableau<div class="num lg"><input type="number" min="0" value="${S.prev.lowest}" data-prev="lowest"><span class="unit">kamas</span></div></label>
        <label class="fld">Prix moyen du lot (HDV)<div class="num"><input type="number" min="0" value="${S.prev.avg}" data-prev="avg"><span class="unit">kamas</span></div></label>
        <div class="pv-arrow">${ic("chevd")}</div>
        <div data-dyn="preview-out"></div>
        <p class="note">${ic("info")}Même calcul que le moteur, avec les réglages à gauche.</p>
      </section></aside></div>`;
  },
  saisie() {
    return head("saisie") + `<div class="settings with-aside"><div class="groups">${groupsHTML("saisie")}</div>
      <aside class="aside"><section class="card preview">
        <div class="tile-h"><h2>${ic("zap")}Quand vous appuyez sur ${kbdSeq((cfg.HOTKEYS || {}).sell)}</h2></div>
        <div data-dyn="flow"></div>
      </section></aside></div>`;
  },
  apparence() {
    return head("apparence") + `<div class="settings with-aside"><div class="groups">${groupsHTML("apparence")}</div>
      <aside class="aside"><section class="card preview">
        <div class="tile-h"><h2>${ic("layers")}Aperçu du HUD</h2>${kbdSeq((cfg.HOTKEYS || {}).hud)}</div>
        <div data-dyn="hud-app"></div>
        <p class="note">${ic("info")}Le HUD reste par-dessus le jeu ; les clics le traversent.</p>
      </section>
      ${app.dataset.mode === "cinema" ? `<section class="card preview" style="margin-top:14px">
        <div class="tile-h"><h2>${ic("monitor")}Derrière la fenêtre</h2></div>
        <p class="note" style="margin:0">${ic("info")}<span>${S.scene ? `Luminosité mesurée : <b class="mono">${Math.round(S.scene.lum * 100)} %</b> · fenêtre en ton ${S.tone === "light" ? "clair" : "sombre"}.` : "Rien à mesurer (fenêtre en plein écran ou cachée)."}${S.glass === "none" ? " Windows refuse l'effet verre : fond opaque." : ""}</span></p>
      </section>` : ""}</aside></div>`;
  },
  application() { return head("application") + updateCard() + `<div class="groups narrow">${groupsHTML("application")}</div>`; },
  calibration() {
    const done = calibratedCount(), bad = ZONES.length - done, running = S.calib === "running", res = S.calibResult;
    const Z = { anchor: [16, 16, 70, 14], name: [156, 38, 170, 16], avg: [156, 60, 104, 14], count: [268, 60, 84, 14], table: [156, 80, 246, 72], qty: [156, 160, 64, 22], price_field: [226, 160, 104, 22], sell_button: [336, 160, 66, 22], mine: [18, 38, 128, 150], rows: [24, 60, 116, 104], modify_button: [18, 196, 128, 22] };
    const zoneSvg = ZONES.map(([k], i) => { const r = Z[k]; return `<g class="z ${zoneOk(k) ? "" : "bad"}" data-zone="${k}"><rect x="${r[0]}" y="${r[1]}" width="${r[2]}" height="${r[3]}" rx="3"/><circle cx="${r[0] + r[2] - 1}" cy="${r[1] + 1}" r="6.5"/><text x="${r[0] + r[2] - 1}" y="${r[1] + 1.5}">${i + 1}</text></g>`; }).join("");
    return head("calibration", `<span class="pill ${bad ? "warn" : "ok"}">${ic(bad ? "alert" : "checkc")}${bad ? `${bad} zone(s) non calibrée(s)` : "Toutes les zones OK"}</span>`) + `
      <div class="cal-grid">
        <section class="card cal-auto">
          <div class="tile-h"><h2>${ic("target")}Calibration automatique</h2><span class="chip">Profil « ${esc(cfg.PROFILE || "Principal")} »</span></div>
          <ol class="steps">
            <li><span class="n">1</span>HDV ouvert</li>
            <li><span class="n">2</span>Onglet Vente</li>
            <li><span class="n">3</span>Un objet sélectionné</li>
          </ol>
          <div class="cal-cta">
            <button class="btn primary" data-act="calibrate" ${running ? 'disabled aria-busy="true"' : ""}>${running ? '<span class="spin" aria-hidden="true"></span>Calibration…' : `${ic("crosshair")}Calibrer automatiquement`}</button>
            ${kbdSeq((cfg.HOTKEYS || {}).calibrate_auto)}
            <small>Rien n'est cliqué : l'outil lit seulement l'écran.</small>
          </div>
          ${res ? `<div class="banner ${res.ok ? "" : "err"}" style="${res.ok ? "border-color:color-mix(in srgb,var(--ok) 40%,transparent);background:var(--ok-soft)" : ""}">${ic(res.ok ? "checkc" : "alert")}<span><b>${esc(res.message)}</b>${res.missing && res.missing.length ? `<br>Manquantes : ${esc(res.missing.join(", "))}` : ""}${res.scale ? `<br><small>Échelle ${Math.round(res.scale * 100)} % · score ${Math.round((res.score || 0) * 100)} %</small>` : ""}</span></div>` : ""}
          <svg class="schema" viewBox="0 0 420 230" role="img" aria-label="Schéma de l'HDV avec les zones calibrées">
            <rect class="frame" x="8" y="8" width="404" height="214" rx="8"/>
            <rect class="ghost" x="156" y="188" width="246" height="26" rx="4" opacity=".5"/>
            ${zoneSvg}
          </svg>
        </section>
        <section class="card group">
          <h2 class="group-h">${ic("crosshair")}Zones <small style="margin-left:auto;text-transform:none;letter-spacing:0">${done} / ${ZONES.length} OK</small></h2>
          <ul class="zones">${ZONES.map(([k, label, hk], i) => `<li class="zone ${zoneOk(k) ? "" : "bad"}" data-zone="${k}">
            <span class="zn">${i + 1}</span><span>${esc(label)}</span>
            ${zoneOk(k) ? `<span class="tag ok">${ic("check")}OK</span>` : `<span class="tag warn">${ic("alert")}À faire</span>`}
            ${kbdSeq((cfg.HOTKEYS || {})[hk])}
          </li>`).join("")}</ul>
          <p class="note" style="margin:10px 14px 14px">${ic("info")}Calibration manuelle : placez la souris sur l'élément dans le jeu, puis appuyez sur sa touche (×2 = coin opposé).</p>
        </section>
      </div>
      <div class="groups">${groupsHTML("calibration")}</div>`;
  },
  raccourcis() {
    return head("raccourcis", `<button class="btn sm ghost" data-act="reset-hk">${ic("rotate")}Rétablir par défaut</button>`) + `<div class="hk-note" style="max-width:880px">${ic("info")}<span>Cliquez sur « Changer », puis appuyez sur la nouvelle combinaison. <kbd>Échap</kbd> annule. Pendant ce temps, les raccourcis globaux sont suspendus.</span></div><div class="groups narrow">${groupsHTML("raccourcis")}</div>`;
  },
  ventes() {
    const relistOn = !!cfg.RELIST_AUTO, paused = !!snapshot.paused, run = S.lastRun;
    const rows = run ? run.changes || [] : [];
    const sm = run && run.summary;
    const relists = historyItems().filter((a) => a.kind === "relist" || a.kind === "pending").slice(0, 12);
    return head("ventes") + `<div class="two">
      <section class="card big-act">
        <div class="tile-h" style="margin:0">${kbdSeq((cfg.HOTKEYS || {}).relist, "lg")}<span class="pill ${paused ? "warn" : "ok"}">${paused ? ic("pause") + "En pause" : '<span class="dot"></span>Prêt'}</span></div>
        <h2>Remettre sous le moins cher</h2>
        <p>Sélectionnez une vente dans « Mes ventes », puis appuyez sur la touche. Le prix est recalculé et saisi.</p>
        <div class="row"><button class="btn sm" data-nav="prix">${ic("coins")}Réglages du prix</button></div>
      </section>
      <section class="card big-act ${relistOn ? "" : "disabled"}">
        <div class="tile-h" style="margin:0">${kbdSeq((cfg.HOTKEYS || {}).relist_all, "lg")}<span class="tag ${relistOn ? "ok" : "warn"}">${ic(relistOn ? "check" : "ban")}${relistOn ? "Activé" : "Désactivé"}</span></div>
        <h2>Mettre à jour toute la liste</h2>
        <div class="warnbox">${ic("alert")}<div><b>Risque CGU.</b> <span>L'outil clique et fait défiler seul. Mode le plus risqué vis-à-vis des CGU d'Ankama.</span></div></div>
        <div class="row"><button class="btn sm ${relistOn ? "" : "warn"}" data-goto="RELIST_AUTO">${ic("sliders")}${relistOn ? "Ouvrir le réglage" : "Activer dans « Saisie et vente »"}</button>${relistOn ? `<button class="btn sm primary" data-run="relist_all" ${S.busy ? "disabled" : ""}>${ic("play")}Lancer maintenant</button>` : ""}<span class="note" style="margin:0">Au plus ${fmt(cfg.RELIST_MAX)} ventes · pause ${fmt(cfg.RELIST_DELAY)} s</span></div>
      </section>
    </div>
    ${run ? `<section class="card group">
      <h2 class="group-h">${ic("rotate")}Dernier parcours <small style="margin-left:auto;text-transform:none;letter-spacing:0">${sm ? `${sm.seen} vue(s) · ${sm.changed} modifiée(s) · ${sm.same} déjà bien placée(s) · ${sm.bad} à revoir · ${Math.round(sm.seconds)} s` : esc(run.at)}</small></h2>
      ${rows.length ? `<table class="tbl"><thead><tr><th>Ligne</th><th class="r">Lot</th><th class="r">Avant</th><th class="r">Après</th><th>Résultat</th></tr></thead>
      <tbody>${rows.map((c) => `<tr><td class="mono">${c.row}</td><td class="r mono">${c.lot ? "×" + c.lot : "?"}</td><td class="r mono">${fmt(c.old)}</td><td class="r mono ${c.modified ? "gold" : ""}">${c.modified ? fmt(c.new) : "—"}</td><td>${c.modified ? `<span class="tag info">${ic("rotate")}Remise</span>` : `<span class="tag warn">${ic("alert")}${esc(c.note || "Non modifiée")}</span>`}</td></tr>`).join("")}</tbody></table>` : `<p class="empty" style="padding:0 16px 16px">${esc(run.message || "Aucune vente modifiée.")}</p>`}
    </section>` : ""}
    <section class="card group">
      <h2 class="group-h">${ic("clock")}Dernières remises (historique)</h2>
      ${relists.length ? `<table class="tbl"><thead><tr><th>Heure</th><th>Objet</th><th class="r">Lot</th><th class="r">Moins cher</th><th class="r">Nouveau prix</th><th>Résultat</th></tr></thead>
      <tbody>${relists.map((a) => `<tr><td class="mono">${esc(a.time)}</td><td>${esc(a.item)}</td><td class="r mono">${a.lot ? "×" + a.lot : ""}</td><td class="r mono">${fmt(a.from)}</td><td class="r mono gold">${fmt(a.price)}</td><td><span class="tag ${KINDS[a.kind][0]}">${ic(KINDS[a.kind][1])}${KINDS[a.kind][2]}</span></td></tr>`).join("")}</tbody></table>` : `<p class="empty" style="padding:0 16px 16px">Aucune remise enregistrée.</p>`}
    </section>`;
  },
  historique() {
    const all = historyItems();
    const counts = { all: all.length }; all.forEach((a) => (counts[a.kind] = (counts[a.kind] || 0) + 1));
    const f = S.histFilter, rows = all.filter((a) => f === "all" || a.kind === f || (f === "sell" && a.kind === "copy"));
    const options = [["all", "Tout"], ["sell", "Ventes"], ["relist", "Remises"], ["refused", "Refusées"]];
    return head("historique", `<button class="btn sm" data-act="folder">${ic("folder")}Ouvrir le dossier (CSV)</button>`) + `
      <div class="filters"><div class="seg" role="radiogroup" aria-label="Filtrer l'historique">${options.map((o) => `<button role="radio" aria-checked="${f === o[0]}" data-hist="${o[0]}">${o[1]} <span class="mono" style="color:var(--text-3)">${o[0] === "sell" ? (counts.sell || 0) + (counts.copy || 0) : counts[o[0]] || 0}</span></button>`).join("")}</div></div>
      <section class="card group">${rows.length ? `<table class="tbl"><thead><tr><th>Date</th><th>Type</th><th>Objet</th><th class="r">Lot</th><th class="r">Moins cher</th><th class="r">Prix posé</th><th>Détail</th></tr></thead>
      <tbody>${rows.map((a) => `<tr><td class="mono">${esc(a.day)} ${esc(a.time)}</td><td><span class="tag ${KINDS[a.kind][0]}">${ic(KINDS[a.kind][1])}${KINDS[a.kind][2]}</span></td><td>${esc(a.item)}</td><td class="r mono">${a.lot ? "×" + a.lot : ""}</td><td class="r mono">${a.from != null ? fmt(a.from) : "—"}</td><td class="r mono ${a.price != null && a.kind !== "refused" ? "gold" : ""}">${a.price != null && a.kind !== "refused" ? fmt(a.price) : "—"}</td><td style="color:var(--text-3);font-size:12.5px">${a.note ? esc(a.note) : a.price != null && a.from != null && a.from > a.price ? `−${fmt(a.from - a.price)} kamas` : ""}</td></tr>`).join("")}</tbody></table>` : `<p class="empty" style="padding:16px">Aucune ligne pour ce filtre.</p>`}</section>`;
  },
  diagnostic() {
    const lines = S.log.filter((l) => S.logFilter === "all" || l.level === S.logFilter || (S.logFilter === "info" && l.level === "cal"));
    const options = [["all", "Tout"], ["info", "Info"], ["ok", "OK"], ["warn", "Alertes"], ["error", "Erreurs"]];
    const t = snapshot.tesseract || {};
    return head("diagnostic") + tessBanner() + `<div class="diag-grid">
      <section class="card tile" style="padding:16px">
        <div class="tile-h"><h2>${ic("info")}Session</h2></div>
        <dl class="kv">
          <dt>Version</dt><dd>${esc(snapshot.version || "")}</dd>
          <dt>Profil</dt><dd>${esc(cfg.PROFILE || "")}</dd>
          <dt>Zones calibrées</dt><dd>${calibratedCount()} / ${ZONES.length}</dd>
          <dt>Tesseract</dt><dd>${t.ok ? "Trouvé" : "Introuvable"}</dd>
          <dt>Effet verre</dt><dd>${esc({ mica: "Mica", acrylic: "Acrylic", none: "Aucun (opaque)" }[S.glass] || S.glass)}</dd>
          <dt>Réglages</dt><dd style="word-break:break-all">${esc(snapshot.config_path || "")}</dd>
        </dl>
        <div style="display:flex;flex-direction:column;gap:8px;margin-top:14px">
          <button class="btn" data-act="folder">${ic("folder")}Ouvrir le dossier des données</button>
          <button class="btn ghost" data-act="copylog">${ic("copy")}Copier le journal</button>
          <button class="btn ghost" data-act="clearlog">${ic("trash")}Vider le journal</button>
        </div>
      </section>
      <section class="card">
        <div class="tile-h" style="padding:12px 14px 0;margin-bottom:12px"><h2>${ic("file")}Journal de la session</h2><div class="seg" role="radiogroup" aria-label="Filtrer le journal">${options.map((o) => `<button role="radio" aria-checked="${S.logFilter === o[0]}" data-log="${o[0]}">${o[1]}</button>`).join("")}</div></div>
        <div class="log" role="log">${lines.length ? lines.slice().reverse().map((l) => `<div><span class="tm">${esc(l.at)}</span><span class="lv ${LV[l.level] || "INFO"}">${LV[l.level] || "INFO"}</span><span class="ms">${esc(l.text)}</span></div>`).join("") : `<p class="empty" style="padding:8px 14px">Rien pour l'instant.</p>`}</div>
      </section>
    </div>`;
  },
};
const LV = { info: "INFO", cal: "INFO", ok: "OK", warn: "WARN", error: "ERR" };

/* ------------------------------------------------------------------ rendu */
function renderPage(keepScroll) {
  const top = content.scrollTop;
  content.innerHTML = PAGE[S.page]();
  refreshDynamic();
  if (S.page === "prix") updatePreview();
  content.scrollTop = keepScroll ? top : 0;
}
function go(page, o) {
  o = o || {};
  if (!PAGES[page]) page = "accueil";
  if (S.capture) cancelCapture();
  S.page = page;
  if (page === "historique" || page === "accueil" || page === "ventes") loadHistory();
  renderChrome(); renderPage();
  if (o.setting) flashSetting(o.setting);
}
function flashSetting(key) {
  const el = document.getElementById("set-" + key);
  if (!el) return;
  content.style.scrollBehavior = "auto";
  el.scrollIntoView({ block: "center" });
  content.style.scrollBehavior = "";
  el.classList.add("flash");
  const f = el.querySelector("button,input,select"); if (f) f.focus({ preventScroll: true });
  setTimeout(() => el.classList.remove("flash"), 1500);
}
function afterConfig() {
  applyLook();
  renderChrome(); renderProfile();
  // Ne pas reconstruire la page pendant une saisie (perte du curseur).
  const a = document.activeElement;
  if (a && content.contains(a) && (a.matches('input[type="number"],input[type="text"],input[type="range"]'))) { refreshDynamic(); return; }
  renderPage(true);
}

/* ------------------------------------------------------------------ apparence */
function applyLook() {
  const mode = cfg.UI_STYLE === "glass" ? "cinema" : "oled";
  app.dataset.mode = mode;
  $$("[data-mode-set]").forEach((b) => b.setAttribute("aria-checked", b.dataset.modeSet === mode));
  document.documentElement.style.setProperty("--accent-base", (ACCENTS[cfg.ACCENT] || ACCENTS.amber)[0]);
  app.classList.toggle("no-anim", cfg.ANIMATIONS === false);
  app.classList.toggle("no-os-glass", S.glass === "none");
  if (mode !== "cinema" || cfg.THEME !== "auto") setTone("dark");
  else if (S.scene) setTone(toneFor(S.scene.lum));
  const scale = Number(cfg.UI_SCALE) || 1;
  if (scale !== S.zoom) { S.zoom = scale; try { T.webview.getCurrentWebview().setZoom(scale); } catch (e) { /* zoom indisponible */ } }
  scheduleBackdrop();
}
function setTone(t) { if (S.tone === t) return; S.tone = t; app.dataset.tone = t; }
// Hystérésis : pas de clignotement quand le fond passe près du seuil.
function toneFor(lum) { return S.tone === "light" ? (lum < 0.26 ? "dark" : "light") : (lum > 0.36 ? "light" : "dark"); }
let backdropTimer = null;
function scheduleBackdrop() {
  clearTimeout(backdropTimer);
  if (app.dataset.mode !== "cinema") return;
  backdropTimer = setTimeout(sampleBackdrop, 300);
}
async function sampleBackdrop() {
  clearTimeout(backdropTimer);
  if (app.dataset.mode !== "cinema") return;
  if (document.visibilityState === "visible") {
    try {
      const s = await invoke("backdrop_sample");
      if (s) {
        const changed = !S.scene || Math.abs(S.scene.lum - s.lum) > 0.02;
        S.scene = s;
        if (changed && S.page === "apparence" && !content.contains(document.activeElement)) setTimeout(() => renderPage(true), 0);
        app.style.setProperty("--scene-r", s.r); app.style.setProperty("--scene-g", s.g); app.style.setProperty("--scene-b", s.b);
        app.style.setProperty("--scene-lum", s.lum.toFixed(3));
        if (cfg.THEME === "auto") setTone(toneFor(s.lum));
      }
    } catch (e) { /* mesure impossible : on garde la dernière */ }
  }
  backdropTimer = setTimeout(sampleBackdrop, 2000);
}

/* ------------------------------------------------------------------ lire l'écran */
function drawerHTML() {
  const head = `<div class="dr-h"><h2 id="drTitle">${ic("scan")}Lecture de l'écran</h2><span class="tag info">Test</span><button class="iconbtn x" data-act="close-read" aria-label="Fermer le panneau">${ic("x")}</button></div>`;
  if (S.read === "loading") return head + `<div class="dr-b"><div class="rd-load" role="status" aria-live="polite">
      <div class="capture"><i style="top:18px;width:46%"></i><i style="top:44px"></i><i style="top:68px"></i><i style="top:92px"></i><i style="top:116px;width:60%"></i><span class="scanline"></span></div>
      <div style="font-size:13px;color:var(--text-2);display:flex;align-items:center;gap:8px"><span class="spin" aria-hidden="true"></span>Capture et lecture du tableau des prix…</div>
      <div class="skel"></div><div class="skel"></div><div class="skel"></div>
    </div></div>`;
  if (S.read === "error") return head + `<div class="dr-b"><div class="banner err" role="alert">${ic("alert")}<span>${esc(S.readError || "Lecture impossible.")}</span></div>
      <p class="note">${ic("info")}Vérifiez que l'HDV est ouvert et que la calibration est faite.</p><div class="row" style="margin-top:12px"><button class="btn sm" data-nav="calibration">${ic("crosshair")}Calibration</button></div></div>
    <div class="dr-f"><button class="btn" data-act="read">${ic("refresh")}Relire</button></div>`;
  const p = S.readData || { rows: [] };
  const rows = p.rows.filter((r) => r.value != null);
  const confs = rows.map((r) => r.confidence).filter((c) => c >= 0);
  const conf = confs.length ? Math.round(Math.min(...confs)) : null;
  let best = null;
  rows.forEach((r) => { if (r.new != null && (!best || r.new / r.lot > best.new / best.lot)) best = r; });
  return head + `<div class="dr-b">
      <div class="untouched">${ic("shield")}Rien n'a été touché dans le jeu<small>lu en ${S.readMs} ms · ${esc(p.engine || "")}</small></div>
      <div class="rd-obj">
        <div class="lbl">Tableau des prix</div>
        <div class="name">${p.selected ? `Quantité sélectionnée : ×${esc(p.selected)}` : "Quantité non lue"}</div>
        ${conf != null ? `<div class="meter"><span>Confiance</span><span class="bar"><i style="width:${conf}%"></i></span><b>${conf} %</b></div>` : ""}
        <div class="rd-avg"><span>Prix moyen (HDV)</span><span>${p.avg ? `<b>${fmt(p.avg)}</b> kamas / unité` : "non lu"}</span></div>
        ${p.listed ? `<div class="rd-avg"><span>Lots en vente</span><span><b>${p.listed[0]}</b> / ${p.listed[1]}</span></div>` : ""}
        ${p.mine != null ? `<div class="rd-avg"><span>Mon prix actuel</span><span><b>${fmt(p.mine)}</b> kamas</span></div>` : ""}
      </div>
      ${rows.length ? `<table class="lots">
        <thead><tr><th>Lot</th><th>Moins cher</th><th></th><th>Proposé</th><th>Unité</th></tr></thead>
        <tbody>${rows.map((r) => `<tr class="${best && r.lot === best.lot ? "best" : ""}"><td><span class="lot">×${r.lot}</span>${best && r.lot === best.lot ? '<span class="best-tag">Meilleur lot</span>' : ""}</td><td>${fmt(r.value)}</td><td class="arrow">→</td><td class="prop">${fmt(r.new)}${r.floor ? `<br><small>plancher ${fmt(r.floor)}</small>` : ""}</td><td>${r.new != null ? fmt(r.new / r.lot) : "—"}</td></tr>`).join("")}</tbody>
      </table>` : `<div class="banner" role="alert">${ic("alert")}<span>Aucun prix lu : la calibration du tableau est à vérifier.</span></div>`}
      ${best ? `<div class="rd-tip">${kbdSeq((cfg.HOTKEYS || {}).optimize)}<span>posera <b>×${best.lot}</b> à <b class="mono" style="color:var(--kamas)">${fmt(best.new)}</b> kamas (meilleur prix unitaire).</span></div>` : ""}
    </div>
    <div class="dr-f"><button class="btn" data-act="read">${ic("refresh")}Relire</button>${best ? `<button class="btn primary" style="margin-left:auto" data-act="copy" data-val="${best.new}">${ic("copy")}Copier ${fmt(best.new)}</button>` : ""}</div>`;
}
let readTimeout = null;
function openRead() {
  S.read = "loading"; S.readAt = performance.now();
  main.classList.add("reading");
  $("#drawer").innerHTML = drawerHTML(); renderTop();
  invoke("run_action", { action: "read_test" });
  clearTimeout(readTimeout);
  readTimeout = setTimeout(() => { if (S.read === "loading") { S.read = "error"; S.readError = "Pas de réponse du moteur (une autre action est peut-être en cours)."; showReadState(); } }, 12000);
}
function showReadState() { if (!main.classList.contains("reading")) return; $("#drawer").innerHTML = drawerHTML(); renderTop(); const b = $("#drawer .x"); if (b) b.focus({ preventScroll: true }); }
function closeRead() {
  if (!main.classList.contains("reading")) return false;
  clearTimeout(readTimeout); S.read = null; main.classList.remove("reading"); renderTop(); $("#readBtn").focus({ preventScroll: true }); return true;
}

/* ------------------------------------------------------------------ recherche (Ctrl+F) */
function buildIndex() {
  const idx = [];
  ORDER.forEach((id) => { const p = PAGES[id]; idx.push({ kind: "page", id, page: id, label: p.label, hay: norm(p.label + " " + p.section + " " + (DESC[id] || "")), ln: norm(p.label) }); });
  SETTINGS.forEach((s) => { const p = PAGES[s.page]; idx.push({ kind: "set", id: s.key, page: s.page, s, label: s.label, hay: norm([s.label, s.help, s.group, s.keywords, p.label, s.type === "hotkey" ? keyLabel(getVal(s.key)).join(" ") : ""].join(" ")), ln: norm(s.label) }); });
  return idx;
}
const SUGGEST = ["FLOOR_RATIO", "UNDERCUT_VALUE", "AUTO_PASTE", "HUD", "UI_STYLE", "HOTKEYS.sell"];
function search(q) {
  const idx = buildIndex();
  const toks = norm(q).trim().split(/\s+/).filter(Boolean);
  if (!toks.length) return SUGGEST.map((id) => idx.find((e) => e.id === id && e.kind === "set")).filter(Boolean).map((e) => Object.assign({ score: 0 }, e));
  return idx.map((e) => {
    if (!toks.every((t) => e.hay.includes(t))) return null;
    let score = 1; toks.forEach((t) => { if (e.ln.startsWith(t)) score += 4; else if (e.ln.includes(t)) score += 2; });
    if (e.kind === "page") score += 1;
    return Object.assign({ score }, e);
  }).filter(Boolean).sort((a, b) => b.score - a.score);
}
function hl(label, q) {
  const toks = norm(q).trim().split(/\s+/).filter(Boolean);
  if (!toks.length) return esc(label);
  const chars = [...label], n = chars.map((c) => norm(c));
  if (n.some((x) => x.length !== 1)) return esc(label);
  const ns = n.join(""), mark = new Array(chars.length).fill(false);
  toks.forEach((t) => { let i = ns.indexOf(t); while (i > -1) { for (let j = i; j < i + t.length; j++) mark[j] = true; i = ns.indexOf(t, i + t.length); } });
  let out = "", open = false;
  chars.forEach((c, i) => { if (mark[i] && !open) { out += "<mark>"; open = true; } if (!mark[i] && open) { out += "</mark>"; open = false; } out += esc(c); });
  return out + (open ? "</mark>" : "");
}
function renderResults() {
  const q = $("#q").value, res = search(q), groups = [];
  if (!q.trim()) groups.push({ title: "Réglages fréquents", icon: "zap", items: res });
  else {
    const pages = res.filter((r) => r.kind === "page");
    if (pages.length) groups.push({ title: "Pages", icon: "list", items: pages });
    ORDER.forEach((pid) => { const it = res.filter((r) => r.kind === "set" && r.page === pid); if (it.length) groups.push({ title: `${PAGES[pid].section} › ${PAGES[pid].label}`, icon: PAGES[pid].icon, items: it }); });
  }
  S.results = groups.flatMap((g) => g.items);
  if (S.sel >= S.results.length) S.sel = 0;
  let k = 0;
  $("#results").innerHTML = S.results.length ? groups.map((g) => `<div role="group" aria-label="${esc(g.title)}"><div class="cg-h">${ic(g.icon)}${esc(g.title)}<small>${g.items.length}</small></div>${g.items.map((r) => {
    const i = k++, sel = i === S.sel;
    const right = r.kind === "set" ? (r.s.type === "hotkey" ? kbdSeq(getVal(r.id)) : `<span class="ci-v ${r.s.type === "toggle" && getVal(r.id) ? "on" : ""}">${esc(valueText(r.s))}</span>`) : `<span class="ci-v">Page</span>`;
    const sub = r.kind === "set" ? `${esc(r.s.group)}${r.s.help ? " · " + esc(r.s.help) : ""}` : esc(DESC[r.id] || PAGES[r.id].section);
    return `<button class="ci" role="option" id="opt-${i}" aria-selected="${sel}" data-res="${i}" tabindex="-1">
      <span style="min-width:0"><span class="ci-l ${r.kind === "page" ? "ci-page" : ""}">${r.kind === "page" ? ic(PAGES[r.id].icon) : ""}${hl(r.label, q)}${r.s && r.s.risky ? ` <span class="tag warn">${ic("alert")}Risqué</span>` : ""}</span><span class="ci-s" style="display:block">${sub}</span></span>
      <span style="display:flex;align-items:center;gap:10px"><span class="ci-go">${ic("enter")}</span>${right}</span>
    </button>`; }).join("")}</div>`).join("")
    : `<div class="cmdk-empty">Aucun réglage ne correspond à « ${esc(q)} ».<br><span style="color:var(--text-3);font-size:12.5px">Essayez « plancher », « HUD », « coller » ou une touche comme « F3 ».</span></div>`;
  $("#q").setAttribute("aria-activedescendant", S.results.length ? "opt-" + S.sel : "");
  $("#cnt").textContent = q.trim() ? `${S.results.length} résultat${S.results.length > 1 ? "s" : ""}` : "Suggestions";
}
function openSearch(q) {
  closeRead(); closeProfileMenu();
  app.classList.add("searching");
  const inp = $("#q"); inp.value = q || ""; S.sel = 0; renderResults();
  inp.focus({ preventScroll: true }); inp.setSelectionRange(inp.value.length, inp.value.length);
}
function closeSearch() { if (!app.classList.contains("searching")) return false; app.classList.remove("searching"); $("#searchBtn").focus({ preventScroll: true }); return true; }
function choose(i) {
  const r = S.results[i]; if (!r) return;
  app.classList.remove("searching");
  if (r.kind === "page") go(r.id); else go(r.page, { setting: r.id });
}
function moveSel(d) {
  if (!S.results.length) return;
  S.sel = (S.sel + d + S.results.length) % S.results.length;
  $$("#results .ci").forEach((b) => b.setAttribute("aria-selected", +b.dataset.res === S.sel));
  const el = $("#opt-" + S.sel); if (el) el.scrollIntoView({ block: "nearest" });
  $("#q").setAttribute("aria-activedescendant", "opt-" + S.sel);
}

/* ------------------------------------------------------------------ profils */
function closeProfileMenu(focusCard) {
  if (!S.profileMenu) return false;
  S.profileMenu = false; S.profileForm = null; S.confirmDelete = false; renderProfile();
  if (focusCard) $("#pcard").focus();
  return true;
}
async function profileOp(op, name, newName) {
  try {
    snapshot = await invoke("profile", { op, name, newName: newName ?? null });
    cfg = snapshot.config;
    S.profileMenu = false; S.profileForm = null; S.confirmDelete = false;
    afterConfig();
    toast(op === "switch" ? `Profil « ${name} » chargé` : op === "new" ? `Profil « ${name} » créé` : op === "rename" ? `Profil renommé en « ${newName} »` : `Profil « ${name} » supprimé`, "ok");
  } catch (e) { toast(String(e), "error"); }
}

/* ------------------------------------------------------------------ raccourcis : capture */
function comboFromEvent(e) {
  const mods = [];
  if (e.ctrlKey) mods.push("ctrl");
  if (e.altKey) mods.push("alt");
  if (e.shiftKey) mods.push("shift");
  if (["Control", "Alt", "Shift", "Meta", "AltGraph"].includes(e.key)) return null;
  let k;
  if (e.key === "Escape" && !mods.length) return "esc";
  if (/^F\d{1,2}$/.test(e.key)) k = e.key.toLowerCase();
  else if (/^Key[A-Z]$/.test(e.code) && e.key.length === 1 && /\p{L}/u.test(e.key)) k = e.key.toLowerCase();
  else if (/^Digit\d$/.test(e.code)) k = e.code.slice(5);
  else if (/^Numpad\d$/.test(e.code)) k = e.code.slice(6);
  else {
    const named = { Insert: "insert", Home: "home", PageUp: "page up", PageDown: "page down", Pause: "pause", ScrollLock: "scroll lock",
      Delete: "delete", End: "end", Enter: "enter", Backspace: "backspace", Tab: "tab", " ": "space", ArrowLeft: "left",
      ArrowRight: "right", ArrowUp: "up", ArrowDown: "down", NumpadMultiply: "*" };
    k = named[e.key] || named[e.code] || (e.key.length === 1 ? e.key.toLowerCase() : null);
  }
  return k ? [...mods, k].join("+") : null;
}
async function startCapture(name) {
  if (S.capture) return;
  S.capture = name; renderPage(true);
  try { await invoke("hotkey_capture", { name, combo: null }); } catch (e) { /* ignoré */ }
}
function cancelCapture() {
  const name = S.capture; S.capture = null;
  invoke("hotkey_capture", { name, combo: "esc" }).catch(() => {});
}
// Fenêtre quittée pendant le choix d'une touche (retour au jeu) : on abandonne, sinon les
// raccourcis globaux resteraient suspendus.
window.addEventListener("blur", () => {
  if (!S.capture) return;
  cancelCapture();
  renderPage(true);
});
async function finishCapture(combo) {
  const name = S.capture; S.capture = null;
  try {
    const res = await invoke("hotkey_capture", { name, combo });
    if (res) { cfg = res; toast(`« ${HK_LABELS[name]} » : ${keyLabel(combo).join("+")}`, "ok"); }
  } catch (err) { toast(String(err), "error"); }
  afterConfig();
  const b = $(`[data-hk="${name}"]`); if (b) b.focus({ preventScroll: true });
}

/* ------------------------------------------------------------------ toast */
let toastT;
function toast(msg, level) {
  const t = $("#toast");
  t.className = "toast " + (level || "");
  t.innerHTML = ic(level === "error" || level === "warn" ? "alert" : "checkc") + esc(msg);
  t.classList.add("on"); clearTimeout(toastT);
  toastT = setTimeout(() => t.classList.remove("on"), level === "error" ? 4200 : 2200);
}
async function copyText(text, label) {
  try { await navigator.clipboard.writeText(String(text)); toast(label || "Copié", "ok"); }
  catch (e) { toast("Copie impossible : " + e, "error"); }
}

/* ------------------------------------------------------------------ données */
async function loadHistory() {
  try { S.history = await invoke("history", { limit: 300 }); } catch (e) { return; }
  if (["accueil", "historique", "ventes"].includes(S.page) && !content.contains(document.activeElement)) renderPage(true);
}
async function refreshStats() {
  try { S.stats = await invoke("stats"); } catch (e) { return; }
  if (S.page === "accueil") renderPage(true);
}
function addLog(line) { S.log.push(line); if (S.log.length > 500) S.log.shift(); if (S.page === "diagnostic") renderPage(true); }

/* ------------------------------------------------------------------ événements de la page */
document.addEventListener("click", (e) => {
  const t = e.target.closest("button, [data-act], [data-res]");
  if (S.profileMenu && !e.target.closest("#profile")) closeProfileMenu();
  if (!t) return;
  const d = t.dataset;
  if (d.modeSet) { save({ UI_STYLE: d.modeSet === "cinema" ? "glass" : "classic" }); return; }
  if (d.nav) { go(d.nav); return; }
  if (d.goto) { const s = SET[d.goto]; if (s) go(s.page, { setting: s.key }); return; }
  if (d.res != null) { choose(+d.res); return; }
  if (d.run) { invoke("run_action", { action: d.run }); return; }
  if (t.id === "searchBtn") { openSearch(""); return; }
  if (t.id === "pcard") { S.profileMenu = !S.profileMenu; S.profileForm = null; S.confirmDelete = false; renderProfile(); if (S.profileMenu) { const f = $('#pmenu .pm-item[aria-checked="true"]'); if (f) f.focus({ preventScroll: true }); } return; }
  if (t.id === "wcMin") { win.minimize(); return; }
  if (t.id === "wcMax") { win.toggleMaximize(); return; }
  if (t.id === "wcClose") { win.close(); return; }
  if (d.profile) { if (d.profile !== cfg.PROFILE) profileOp("switch", d.profile); else closeProfileMenu(true); return; }
  if (d.set) { const s = SET[d.set]; save({ [s.key]: !getVal(s.key) }); return; }
  if (d.seg) { save({ [d.seg]: d.val }); return; }
  if (d.color) { save({ ACCENT: d.color }); return; }
  if (d.hk) { startCapture(d.hk); return; }
  if (d.hist) { S.histFilter = d.hist; renderPage(true); return; }
  if (d.log) { S.logFilter = d.log; renderPage(true); return; }
  switch (d.act) {
    case "read": openRead(); break;
    case "close-read": closeRead(); break;
    case "close-search": closeSearch(); break;
    case "toggle-hud": invoke("toggle_hud").catch((err) => toast(String(err), "error")); break;
    case "toggle-pause": { const v = !snapshot.paused; snapshot.paused = v; invoke("set_paused", { paused: v }); renderChrome(); refreshDynamic(); toast(v ? "Pause : F1 à F4 ignorés" : "Raccourcis actifs", v ? "warn" : "ok"); break; }
    case "stop": invoke("stop"); break;
    case "copy": copyText(d.val, `Copié : ${fmt(d.val)} kamas`); break;
    case "profile-new": S.profileForm = "new"; S.confirmDelete = false; renderProfile(); break;
    case "profile-rename": S.profileForm = "rename"; S.confirmDelete = false; renderProfile(); break;
    case "profile-delete": if (S.confirmDelete) profileOp("delete", cfg.PROFILE); else { S.confirmDelete = true; renderProfile(); } break;
    case "profile-save": { const n = ($("#pfName").value || "").trim(); if (!n) return; if (S.profileForm === "new") profileOp("new", n); else profileOp("rename", cfg.PROFILE, n); break; }
    case "calibrate": S.calib = "running"; S.calibResult = null; renderPage(true); invoke("run_action", { action: "calibrate_auto" }); break;
    case "folder": invoke("open_data_dir"); break;
    case "copylog": copyText(S.log.map((l) => `${l.at} ${LV[l.level] || "INFO"} ${l.text}`).join("\n"), "Journal copié"); break;
    case "clearlog": S.log = []; renderPage(true); break;
    case "reset-prix": save(PRIX_DEFAULTS); toast("Valeurs par défaut rétablies", "ok"); break;
    case "reset-hk": invoke("reset_hotkeys").then((c) => { cfg = c; afterConfig(); toast("Raccourcis par défaut rétablis", "ok"); }).catch((err) => toast(String(err), "error")); break;
    case "update-open": go("application"); break;
    case "update-check": S.updState = "checking"; S.updMsg = ""; renderPage(true); invoke("update_check"); break;
    case "update-install": S.updState = "downloading"; S.updProgress = null; renderTop(); renderPage(true); invoke("update_install").catch((err) => { S.updState = "error"; S.updMsg = String(err); renderTop(); renderPage(true); }); break;
    case "update-page": invoke("open_release_page", { url: d.val }).catch((err) => toast(String(err), "error")); break;
  }
});
document.addEventListener("input", (e) => {
  const t = e.target, d = t.dataset;
  if (t.id === "q") { S.sel = 0; renderResults(); return; }
  if (d.num) { const s = SET[d.num]; if (t.value === "") return; const v = setFromUi(s, t.value); if (v != null) save({ [s.key]: v }, 500); return; }
  if (d.rng) { const s = SET[d.rng], v = parseFloat(t.value); t.style.setProperty("--p", ((v - s.min) / (s.max - s.min)) * 100 + "%"); const o = document.getElementById("out-" + d.rng); if (o) o.textContent = `${fmt(v)} ${unitOf(s)}`; setFromUi(s, v); refreshDynamic(); save({ [s.key]: cfg[s.key] }, 350); return; }
  if (d.txt) { const s = SET[d.txt]; cfg[s.key] = t.value; save({ [s.key]: t.value.trim() }, 700); return; }
  if (d.prev) { S.prev[d.prev] = parseFloat(t.value) || 0; if (d.prev === "lowest") updatePreview(); else { const el = $('[data-dyn="preview-out"]'); if (el) el.innerHTML = DYN["preview-out"](); } return; }
});
document.addEventListener("change", (e) => { const d = e.target.dataset; if (d.sel) { const s = SET[d.sel]; save({ [s.key]: s.num ? Number(e.target.value) : e.target.value }); } });
document.addEventListener("mouseover", (e) => {
  const z = e.target.closest("[data-zone]");
  $$("[data-zone].hl").forEach((x) => { if (!z || x.dataset.zone !== z.dataset.zone) x.classList.remove("hl"); });
  if (z) $$(`[data-zone="${z.dataset.zone}"]`).forEach((x) => x.classList.add("hl"));
});
$("#results").addEventListener("mousemove", (e) => { const b = e.target.closest("[data-res]"); if (b && +b.dataset.res !== S.sel) { S.sel = +b.dataset.res; moveSel(0); } });
$("#titlebar").addEventListener("dblclick", (e) => { if (!e.target.closest("button")) win.toggleMaximize(); });
document.addEventListener("keydown", (e) => {
  const k = e.key;
  if (S.capture) {
    e.preventDefault(); e.stopPropagation();
    const combo = comboFromEvent(e);
    if (!combo) return;
    if (combo === "esc") { cancelCapture(); renderPage(true); return; }
    finishCapture(combo); return;
  }
  if (e.ctrlKey && !e.altKey && (k === "f" || k === "F")) { e.preventDefault(); openSearch(app.classList.contains("searching") ? $("#q").value : ""); return; }
  if (e.target.id === "pfName" && k === "Enter") { e.preventDefault(); $('[data-act="profile-save"]').click(); return; }
  if (app.classList.contains("searching")) {
    if (k === "ArrowDown") { e.preventDefault(); moveSel(1); }
    else if (k === "ArrowUp") { e.preventDefault(); moveSel(-1); }
    else if (k === "Enter") { e.preventDefault(); choose(S.sel); }
    else if (k === "Escape") { e.preventDefault(); closeSearch(); }
    else if (k === "Tab") { e.preventDefault(); $("#q").focus(); }
    return;
  }
  if (k === "Escape") { if (closeRead()) return; if (closeProfileMenu(true)) return; }
  if (e.ctrlKey && !e.altKey && /^Digit[1-9]$/.test(e.code) && !/^(INPUT|SELECT|TEXTAREA)$/.test(e.target.tagName)) { const id = ORDER[Number(e.code.slice(5)) - 1]; if (id) { e.preventDefault(); go(id); } return; }
  if (S.profileMenu && (k === "ArrowDown" || k === "ArrowUp")) {
    e.preventDefault(); const items = $$("#pmenu .pm-item"); const i = items.indexOf(document.activeElement);
    items[(i + (k === "ArrowDown" ? 1 : -1) + items.length) % items.length].focus();
  }
}, true);

/* ------------------------------------------------------------------ événements du moteur */
function onResult(p) {
  const r = p.result || {};
  if (p.action === "relist_all") S.lastRun = { at: p.at, changes: r.changes || [], summary: r.summary, message: r.message };
  addLog({ at: p.at, level: r.level === "error" ? "error" : r.level === "warn" ? "warn" : "ok", text: `${ACTION_NAMES[p.action] || p.action} : ${r.message}` });
  if (r.level === "error" && document.hidden) toast(r.message, "error");
  // Le dernier prix et l'activité viennent de l'historique (il contient le nom de l'objet).
  loadHistory().then(() => { renderChrome(); if (S.page === "accueil") renderPage(true); });
  refreshStats();
}
function onReading(p) {
  if (S.read !== "loading") return;
  clearTimeout(readTimeout);
  S.readData = p; S.readMs = Math.round(performance.now() - S.readAt); S.read = "done";
  showReadState();
}
function onLog(l) {
  addLog(l);
  if (S.read === "loading" && l.level === "error" && /^\[Lecture\]/.test(l.text)) { clearTimeout(readTimeout); S.read = "error"; S.readError = l.text.replace(/^\[Lecture\]\s*/, ""); showReadState(); }
  if (S.calib === "running" && l.level === "error" && /^\[Calibration auto\]/.test(l.text)) { S.calib = null; S.calibResult = { ok: false, message: l.text.replace(/^\[Calibration auto\]\s*/, "") }; if (S.page === "calibration") renderPage(true); }
}
function onCalibration(p) {
  S.calib = null; S.calibResult = p;
  invoke("get_state").then((s) => { snapshot = s; cfg = s.config; afterConfig(); });
  toast(p.message, p.ok ? "ok" : "error");
}
function onBusy(b) {
  S.busy = b.busy; S.busyAction = b.busy ? b.action : null;
  const bar = $("#loopbar");
  if (b.busy && ["sell_all", "relist_all"].includes(b.action)) { bar.classList.remove("hidden"); bar.classList.add("indet"); $("i", bar).style.width = "0"; }
  else if (!b.busy) bar.classList.add("hidden");
  if (!b.busy && S.read === "loading" && b.action === "read_test") setTimeout(() => { if (S.read === "loading") { S.read = "error"; S.readError = S.readError || "Lecture impossible."; showReadState(); } }, 400);
  renderTop();
  if (S.page === "ventes") renderPage(true);
}
function onLoop(p) {
  const bar = $("#loopbar");
  if (p.total) { bar.classList.remove("indet"); $("i", bar).style.width = Math.min(100, (p.done / p.total) * 100) + "%"; }
  if (p.finished) bar.classList.add("hidden");
}
function onStatus(s) {
  S.status = s;
  if (s.paused !== undefined && s.paused !== snapshot.paused) { snapshot.paused = s.paused; renderToggles(); }
  renderTop(); refreshDynamic();
}
function onGlass(mode) { S.glass = mode; app.classList.toggle("no-os-glass", mode === "none"); if (S.page === "apparence" || S.page === "diagnostic") renderPage(true); }
const NAV_EVENTS = { shortcuts: "raccourcis", calibration: "calibration" };

/* ------------------------------------------------------------------ démarrage */
(async function init() {
  snapshot = await invoke("get_state");
  cfg = snapshot.config || {};
  $("#ver").textContent = snapshot.version || "";
  S.busy = !!snapshot.busy;
  S.upd = snapshot.update || null;
  try { S.glass = await invoke("set_glass"); } catch (e) { S.glass = "none"; }
  applyLook();
  renderChrome(); renderProfile(); renderPage();
  loadHistory(); refreshStats();
  setInterval(refreshStats, 15000);
  listen("config", (c) => { cfg = c; invoke("get_state").then((s) => { snapshot = s; cfg = s.config; afterConfig(); }); });
  listen("glass", onGlass);
  listen("busy", onBusy);
  listen("result", onResult);
  listen("row", (r) => addLog({ at: new Date().toLocaleTimeString("fr-FR"), level: r.level === "error" ? "error" : r.level === "warn" ? "warn" : "ok", text: r.message }));
  listen("loop", onLoop);
  listen("log", onLog);
  listen("reading", onReading);
  listen("calibration", onCalibration);
  listen("status", onStatus);
  listen("nav", (p) => go(NAV_EVENTS[p] || p));
  listen("update", onUpdate);
  listen("update_progress", (p) => { S.updProgress = p; if (S.page === "application") renderPage(true); });
  listen("update_failed", (msg) => { S.updState = "error"; S.updMsg = msg; renderTop(); if (S.page === "application") renderPage(true); toast("Mise à jour impossible", "error"); });
  document.addEventListener("visibilitychange", () => { if (document.visibilityState === "visible") scheduleBackdrop(); });
  // Mode de démonstration (captures d'écran) : #search, #lire, #profil ou une page.
  const h = (location.hash || "").slice(1);
  if (PAGES[h]) go(h); else if (h === "search") openSearch("plancher"); else if (h === "profil") { S.profileMenu = true; renderProfile(); }
})();
})();
