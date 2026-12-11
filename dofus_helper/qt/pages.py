"""
Pages du prototype (Accueil, Prix, Mes ventes, Calibration, Raccourcis, Options).
Données fictives : rien n'est branché au moteur, c'est uniquement pour valider le rendu.
"""
from __future__ import annotations

from PySide6.QtCore import Qt
from PySide6.QtWidgets import (QButtonGroup, QComboBox, QFrame, QGridLayout, QHBoxLayout, QScrollArea,
                               QSlider, QSpinBox, QVBoxLayout, QWidget)

from . import theme as themes
from .widgets import (Button, caps, IconBadge, IconTile, keys, label, Module, number, ProgressBar,
                      Segmented, Slab, Tag, ThemeTile, Toggle)


def scroll_page(*blocks) -> QScrollArea:
    inner = QWidget()
    inner.setObjectName("page")
    lay = QVBoxLayout(inner)
    for b in blocks:
        if isinstance(b, QHBoxLayout):
            lay.addLayout(b)
        else:
            lay.addWidget(b)
    lay.addStretch(1)
    lay.setContentsMargins(16, 12, 10, 16)
    lay.setSpacing(14)
    sa = QScrollArea()
    sa.setWidgetResizable(True)
    sa.setFrameShape(QFrame.Shape.NoFrame)
    sa.setWidget(inner)
    return sa


def spin(value: int, lo: int = 0, hi: int = 1_000_000, suffix: str = "", width: int = 90) -> QSpinBox:
    s = QSpinBox()
    s.setRange(lo, hi); s.setValue(value); s.setSuffix(suffix); s.setFixedWidth(width)
    s.setAlignment(Qt.AlignmentFlag.AlignRight)
    return s


def combo(items, current: int = 0, width: int = 170) -> QComboBox:
    c = QComboBox()
    c.addItems(items); c.setCurrentIndex(current); c.setFixedWidth(width)
    return c


def slider(value: int, width: int = 170) -> QSlider:
    s = QSlider(Qt.Orientation.Horizontal)
    s.setRange(0, 100); s.setValue(value); s.setFixedWidth(width)
    return s


def row_line(first: bool = False) -> QFrame:
    """Conteneur d'une ligne de réglage, séparée de la précédente par un filet fin."""
    f = QFrame()
    if not first:
        f.setObjectName("rowLine")
    return f


def setting(title: str, *widgets, hint: str = "", first: bool = False) -> QFrame:
    """Un réglage : libellé + aide à gauche, réglage(s) à droite ; filet fin entre deux réglages."""
    f = row_line(first)
    r = QHBoxLayout(f); r.setContentsMargins(2, 9, 2, 9); r.setSpacing(10)
    col = QVBoxLayout(); col.setSpacing(1)
    col.addWidget(label(title, "", 10, 700))
    if hint:
        col.addWidget(label(hint, "muted", 9, 500, wrap=True))
    r.addLayout(col, 1)
    for w in widgets:
        r.addWidget(w)
    return f


# ------------------------------------------------------------------ Accueil
HOME_KEYS = (("f1", "tag", "Vendre", "Objet de l'inventaire : prix juste sous le moins cher. Sur une de tes ventes : la met à jour."),
             ("f2", "list", "Tout vendre", "Remet en vente au même prix tant que c'est sûr."),
             ("f3", "refresh", "Remettre sous le moins cher", "La vente sélectionnée dans « Mes ventes »."),
             ("ctrl+f3", "play", "Toute la liste", "Met à jour toutes tes ventes, une par une."))


def home() -> QScrollArea:
    sess = Module("Cette session", "coin")
    row = QHBoxLayout(); row.setSpacing(0)
    for i, (cap, value, kind) in enumerate((("Kamas en vente", "1 284 500", "gold"), ("Objets en vente", "23", ""),
                                            ("Prix baissés", "9", ""), ("Lectures refusées", "1", "red"))):
        col = QVBoxLayout(); col.setSpacing(0)
        col.addWidget(caps(cap))
        col.addWidget(number(value, kind or "", 18))
        row.addLayout(col, 2 if i == 0 else 1)
    sess.body.addLayout(row)

    steps = Module("Premiers pas", "flag")
    for done, title, hint in ((True, "Calibrer", "HDV ouvert sur l'onglet « Vente », puis « Calibrer »."),
                              (True, "Tester une lecture", "Sélectionne un objet de ton inventaire dans l'HDV."),
                              (False, "Première vente", "Sélectionne un objet de ton inventaire et appuie sur F1.")):
        s = Slab(selected=not done)
        s.row.addWidget(IconBadge("check" if done else "tag", "green" if done else "accent", 30))
        col = QVBoxLayout(); col.setSpacing(0)
        col.addWidget(label(title, "muted" if done else "", 10.2, 700))
        col.addWidget(label(hint, "muted", 9, 500))
        s.row.addLayout(col, 1)
        s.row.addWidget(Tag("Fait", "ok") if done else Button("Tester", height=30))
        steps.body.addWidget(s)

    kb = Module("Touches principales", "keyboard")
    for k, icon, title, desc in HOME_KEYS:
        s = Slab()
        s.row.addWidget(IconBadge(icon, "accent", 34))
        col = QVBoxLayout(); col.setSpacing(1)
        col.addWidget(label(title, "", 10.4, 700))
        col.addWidget(label(desc, "muted", 9, 500, wrap=True))
        s.row.addLayout(col, 1)
        s.row.addWidget(keys(k))
        kb.body.addWidget(s)
    links = QHBoxLayout(); links.setSpacing(8)
    links.addWidget(Button("Tous les raccourcis", "slab", 30, icon="keyboard"))
    links.addWidget(Button("Aide-mémoire en jeu", "slab", 30, icon="scroll"))
    links.addStretch(1)
    kb.body.addLayout(links)
    return scroll_page(sess, steps, kb)


# ------------------------------------------------------------------ Prix
def prices() -> QScrollArea:
    pv = Module("Aperçu", "eye")
    row = QHBoxLayout(); row.setSpacing(36)
    for name, val, kind in (("Moins cher", "9 500", ""), ("Ton prix", "9 499", "gold"), ("Écart", "−1", "green")):
        col = QVBoxLayout(); col.setSpacing(0)
        col.addWidget(caps(name))
        col.addWidget(number(val, kind, 19))
        row.addLayout(col)
    row.addStretch(1)
    pv.body.addLayout(row)
    pv.body.addWidget(label("Lot de 1, prix moyen 10 000 k, avec tes réglages actuels.", "muted", 9, 500))

    uc = Module("Undercut", "tag")
    uc.body.addWidget(setting("Mode", Segmented(["−1 kama", "Pourcentage", "Arrondi"], 90),
                              hint="De combien passer sous le moins cher.", first=True))
    uc.body.addWidget(setting("Valeur", spin(1, suffix=" k")))
    uc.body.addWidget(setting("Arrondi", combo(["Aucun", "Au 10 inférieur", "Au 100 inférieur", "Au 1 000 inférieur"], 1)))

    fl = Module("Prix plancher", "warn")
    fl.body.addWidget(setting("Prix min", spin(0, suffix=" k", width=110), hint="0 = désactivé.", first=True))
    fl.body.addWidget(setting("% du prix moyen", spin(60, 0, 100, " %"), hint="En dessous, l'outil demande avant de vendre."))
    fl.body.addWidget(setting("Concurrent en dessous", combo(["Demander", "Ignorer", "S'aligner"], 0, 140)))
    return scroll_page(pv, uc, fl)


# ------------------------------------------------------------------ Mes ventes
def relist() -> QScrollArea:
    tl = Module("Toute la liste", "list")
    tl.body.addWidget(setting("Activer « Toute la liste »", Toggle(True),
                              hint="Ctrl+F3 met à jour toutes tes ventes, une par une.", first=True))
    tl.body.addWidget(setting("Défilement", combo(["Molette", "Flèches"], 0, 120)))
    tl.body.addWidget(setting("Lignes visibles", spin(14, 1, 40, width=70)))
    tl.body.addWidget(setting("Lignes max / appui", spin(50, 1, 200, width=70), hint="Au-delà, le parcours s'arrête."))

    hist = Module("Derniers parcours", "clock", tools=[IconTile("trash", "Effacer l'historique", "flat", 24)])
    for when, n, mod, dur, ok in (("Aujourd'hui 12:41", 48, 9, "2 min 14", True),
                                  ("Aujourd'hui 09:03", 50, 3, "2 min 31", True),
                                  ("Hier 22:17", 31, 0, "1 min 02", False)):
        s = Slab(selected=(n == 48))
        col = QVBoxLayout(); col.setSpacing(5)
        top = QHBoxLayout()
        top.addWidget(label(when, "", 10.2, 700)); top.addStretch(1)
        top.addWidget(label(f"{n} lignes · {dur}", "muted", 9, 600))
        col.addLayout(top)
        col.addWidget(ProgressBar(n / 50, 5, "accent" if ok else "red"))
        s.row.addLayout(col, 1)
        s.row.addSpacing(12)
        mc = QVBoxLayout(); mc.setSpacing(0)
        mc.addWidget(caps("baissés"), 0, Qt.AlignmentFlag.AlignRight)
        mc.addWidget(number(str(mod) if ok else "—", "gold" if ok else "muted", 14), 0, Qt.AlignmentFlag.AlignRight)
        s.row.addLayout(mc)
        s.row.addWidget(Tag("Terminé" if ok else "Interrompu", "ok" if ok else "warn"))
        hist.body.addWidget(s)
    return scroll_page(tl, hist)


# ------------------------------------------------------------------ Calibration
def calibration() -> QScrollArea:
    auto = Module("Calibration automatique", "bolt")
    row = QHBoxLayout(); row.setSpacing(8)
    row.addWidget(Button("Calibrer", height=36, icon="bolt"))
    row.addWidget(Button("Voir les zones", "slab", 36, icon="eye"))
    row.addWidget(Button("Lire (test)", "slab", 36, icon="target"))
    row.addStretch(1)
    row.addWidget(Tag("Calibré", "ok"))
    auto.body.addLayout(row)
    auto.body.addWidget(label("HDV ouvert sur l'onglet « Vente » : tout est placé tout seul.", "muted", 9, 500))

    prof = Module("Profil de calibration", "flag")
    row = QHBoxLayout(); row.setSpacing(8)
    row.addWidget(combo(["Principal", "Bonta – HDV ressources", "Mule Amakna"], 0, 230))
    row.addWidget(Button("Nouveau", "slab", 32))
    row.addWidget(Button("Renommer", "slab", 32))
    row.addWidget(IconTile("trash", "Supprimer le profil", "danger", 32))
    row.addStretch(1)
    prof.body.addLayout(row)
    prof.body.addWidget(label("Personnage : Kamaskeur (vu il y a 3 min)", "muted", 9, 500))

    zones = Module("Zones et points", "target", tools=[Button("Assistant", "slab", 26, icon="scroll")])
    for i, (name, ok) in enumerate((("Tableau des prix", True), ("Quantité", True), ("Champ « Prix du lot »", True),
                                    ("Bouton « Mettre en vente »", True), ("Prix moyen (optionnel)", False),
                                    ("Repère « Hôtel de vente »", True))):
        f = row_line(i == 0)
        r = QHBoxLayout(f); r.setContentsMargins(2, 7, 2, 7)
        dot = label("●", "green" if ok else "muted", 8); dot.setFixedWidth(16)
        r.addWidget(dot)
        r.addWidget(label(name, "" if ok else "muted", 10, 600), 1)
        r.addWidget(Tag("Calibré" if ok else "À faire", "ok" if ok else "run"))
        r.addWidget(IconTile("refresh", "Refaire cette zone", "flat", 24))
        zones.body.addWidget(f)
    zones.body.setSpacing(0)
    return scroll_page(auto, prof, zones)


# ------------------------------------------------------------------ Raccourcis
SHORTCUTS = (("Vendre", "tag", (("Vendre", "f1"), ("Tout vendre", "f2"), ("Meilleur lot", "f4"))),
             ("Mes ventes", "list", (("Remettre sous le moins cher", "f3"), ("Toute la liste", "ctrl+f3"))),
             ("Divers", "gear", (("Pause / reprendre", "ctrl+alt+p"), ("Voir les zones", "ctrl+alt+v"),
                                 ("Aide-mémoire en jeu", "ctrl+alt+h"), ("HUD par-dessus le jeu", "ctrl+alt+u"),
                                 ("Afficher / cacher l'outil", "ctrl+alt+o"))))


def shortcuts() -> QScrollArea:
    mods = []
    for n, (title, icon, rows) in enumerate(SHORTCUTS):
        tools = [Button("Par défaut", "slab", 26, icon="refresh")] if n == 0 else None
        m = Module(title, icon, tools=tools)
        for i, (name, k) in enumerate(rows):
            m.body.addWidget(setting(name, keys(k), IconTile("gear", "Changer la touche", "flat", 26), first=(i == 0)))
        m.body.setSpacing(0)
        mods.append(m)
    return scroll_page(*mods)


# ------------------------------------------------------------------ Options
def options(on_theme) -> QScrollArea:
    look = Module("Apparence", "eye")
    look.body.addWidget(label("Les thèmes des interfaces de Dofus 3. Clic = appliqué tout de suite.", "muted", 9.2, 500))
    grid = QGridLayout(); grid.setSpacing(10)
    group = QButtonGroup(look)
    for i, (key, t) in enumerate(themes.THEMES.items()):
        tile = ThemeTile(t)
        tile.setChecked(key == themes.DEFAULT)
        tile.clicked.connect(lambda _=False, k=key: on_theme(k))
        group.addButton(tile)
        grid.addWidget(tile, i // 4, i % 4)
    grid.setColumnStretch(4, 1)
    look.body.addLayout(grid)
    look.body.addWidget(setting("Taille de l'interface", combo(["90 %", "100 %", "110 %", "125 %"], 1, 100)))
    look.body.addWidget(setting("Animations", Toggle(True)))

    gen = Module("Son et HUD", "gear")
    gen.body.addWidget(setting("Volume", slider(60), label("60 %", "muted", 9.5, 700),
                               IconTile("play", "Tester le son", "slab", 28), first=True))
    gen.body.addWidget(setting("HUD par-dessus le jeu", Toggle(True), hint="Résultat de chaque action, discret, au-dessus du jeu."))
    gen.body.addWidget(setting("Opacité du HUD", slider(85), label("85 %", "muted", 9.5, 700)))
    gen.body.addWidget(setting("Alt maintenu : HUD cliquable", Toggle(False)))

    safe = Module("Sécurité", "lock")
    safe.body.addWidget(setting("Confirmer avant une grosse baisse", Toggle(True), hint="Plus de 30 % sous ton dernier prix.",
                                first=True))
    safe.body.addWidget(setting("Lecture rapide des chiffres", Toggle(True)))

    upd = Module("Mises à jour et sauvegarde", "refresh")
    row = QHBoxLayout(); row.setSpacing(8)
    row.addWidget(label("Version dev · à jour", "muted", 9.5, 600))
    row.addStretch(1)
    row.addWidget(Button("Rechercher", "slab", 30, icon="refresh"))
    row.addWidget(Button("Sauvegarder", "slab", 30, icon="copy"))
    upd.body.addLayout(row)
    for m in (gen, safe):
        m.body.setSpacing(0)
    return scroll_page(look, gen, safe, upd)
