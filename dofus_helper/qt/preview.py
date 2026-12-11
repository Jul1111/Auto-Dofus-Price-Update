"""
Prototype de la nouvelle interface (PySide6). Rien n'est branché au moteur : données fictives.

    python -m dofus_helper.qt.preview                    ouvre la fenêtre (thème modifiable dans Options)
    python -m dofus_helper.qt.preview --shots DOSSIER    captures hors écran : chaque thème + chaque onglet
"""
from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

from PySide6.QtCore import QPointF, QRectF, Qt
from PySide6.QtGui import QColor, QFontMetricsF, QPainter, QPixmap
from PySide6.QtWidgets import (QApplication, QFrame, QHBoxLayout, QScrollArea, QStackedWidget, QTextEdit,
                               QVBoxLayout, QWidget)

from . import pages
from . import theme as themes
from .widgets import (Button, caps, Dialog, font, IconBadge, IconTile, label, load_fonts, Module, number,
                      paint_divider, pal, ProgressBar, Segmented, shadow, T, TabBar, Tag)
from .window import FramelessWindow

TABS = ("Accueil", "Prix", "Mes ventes", "Calibration", "Raccourcis", "Options")

STATE = (("Raccourcis actifs", "green"), ("Profil Principal", "accent"), ("Calibré", "green"), ("HDV vu à 12:41", "muted"))

ACTIVITY = (("12:41", "Gelée bleuet ×10", "9 499", "−1", "ok"),
            ("12:40", "Bois de frêne ×100", "4 210", "−10", "ok"),
            ("12:38", "Laine de bouftou ×10", "1 899", "=", "run"),
            ("12:35", "Rune Ine ×1", "—", "refusé", "bad"),
            ("12:31", "Plume de tofu ×100", "2 650", "−50", "ok"))

LOG = (("Parcours de 12:41", None),
       ("12:41:08", "<b>Gelée bleuet</b> lot 10 → <g>9 499</g> k <m>(moins cher 9 500)</m>"),
       ("12:40:51", "<b>Bois de frêne</b> lot 100 → <g>4 210</g> k"),
       ("12:38:12", "<b>Laine de bouftou</b> <m>déjà au bon prix</m> (<g>1 899</g> k)"),
       ("12:35:40", "<r><b>Rune Ine</b> : prix illisible, rien n'a été modifié</r>"),
       ("Vente rapide", None),
       ("12:31:02", "<b>Plume de tofu</b> lot 100 → <g>2 650</g> k · touche <a>F1</a>"))


class SubHead(QWidget):
    """Intertitre d'un panneau : capitales + filet orné."""

    def __init__(self, text: str, right: str = "", parent=None):
        super().__init__(parent)
        self.text, self.right = text.upper(), right
        self.f = font(8.6, 500, 1.6, title=True)
        self.setFixedHeight(26)

    def paintEvent(self, _):
        pc = pal()
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        fm = QFontMetricsF(self.f)
        y = self.height() / 2
        p.setFont(self.f); p.setPen(pc["muted"])
        p.drawText(QPointF(0, y + (fm.ascent() - fm.descent()) / 2), self.text)
        end = self.width()
        if self.right:
            rf = font(8.6, 500)
            rw = QFontMetricsF(rf).horizontalAdvance(self.right)
            p.setFont(rf)
            p.drawText(QRectF(self.width() - rw, 0, rw, self.height()), Qt.AlignmentFlag.AlignVCenter, self.right)
            end = self.width() - rw - 10
        paint_divider(p, fm.horizontalAdvance(self.text) + 10, end, y, T())


class MainWindow(FramelessWindow):
    def __init__(self, theme_key: str = themes.DEFAULT):
        super().__init__("Dofus Price Helper", "Ctrl+Alt+O")
        lay = QVBoxLayout(self.content)
        lay.setContentsMargins(0, 0, 0, 0)
        lay.setSpacing(0)

        bar = QWidget(); bar.setObjectName("toolbar")                     # visite · onglets · panneau
        row = QHBoxLayout(bar); row.setContentsMargins(14, 2, 14, 0)
        tour = IconTile("help", "Visite guidée", size=32)
        tour.clicked.connect(self.show_tour)
        row.addWidget(tour)
        row.addStretch(1)
        self.tabs = TabBar(TABS)
        row.addWidget(self.tabs)
        row.addStretch(1)
        self.side_toggle = IconTile("panel", "Panneau Activité : affiché / masqué", size=32, checkable=True)
        self.side_toggle.setChecked(True)
        self.side_toggle.toggled.connect(lambda on: self.side.setVisible(on and self.width() >= 1000))
        row.addWidget(self.side_toggle)
        lay.addWidget(bar)

        lay.addWidget(self._loop_banner())

        mid = QHBoxLayout(); mid.setSpacing(0)                             # pages | panneau Activité
        self.stack = QStackedWidget()
        for page in (pages.home(), pages.prices(), pages.relist(), pages.calibration(), pages.shortcuts(),
                     pages.options(self.set_theme_key)):
            self.stack.addWidget(page)
        self.tabs.currentChanged.connect(self.stack.setCurrentIndex)
        mid.addWidget(self.stack, 1)
        self.side = self._side()
        mid.addWidget(self.side)
        lay.addLayout(mid, 1)
        lay.addWidget(self._journal())

        self.tour = None
        self.resize(1200, 860)
        self.set_theme_key(theme_key)

    def set_theme_key(self, key: str):
        self.set_theme(themes.get(key))

    def set_theme(self, t):
        super().set_theme(t)
        if hasattr(self, "_log"):
            self._fill_log()

    def resizeEvent(self, e):
        super().resizeEvent(e)
        self.side.setVisible(self.width() >= 1000 and self.side_toggle.isChecked())
        if self.tour:
            self.tour.setGeometry(self.content.rect())

    # ---- parcours en cours : bandeau fin sous les onglets (n'apparaît que pendant un parcours)
    def _loop_banner(self) -> QWidget:
        wrap = QWidget(); wrap.setObjectName("toolbar")
        wl = QHBoxLayout(wrap); wl.setContentsMargins(16, 12, 16, 0)
        m = Module(accent=True, padding=10)
        r = QHBoxLayout(); r.setSpacing(12)
        r.addWidget(IconBadge("play", "accent", 30))
        col = QVBoxLayout(); col.setSpacing(0)
        col.addWidget(label("Toute la liste", "", 10, 700))
        col.addWidget(label("Gelée bleuet · 9 prix baissés", "muted", 8.8, 500))
        r.addLayout(col)
        r.addSpacing(8)
        r.addWidget(ProgressBar(31 / 50, 6), 1)
        r.addWidget(number("31 / 50", "accent", 12))
        r.addSpacing(4)
        r.addWidget(IconTile("pause", "Pause", size=30))
        r.addWidget(Button("Arrêter", "danger", 30, icon="stop"))
        m.body.addLayout(r)
        wl.addWidget(m)
        return wrap

    # ---- panneau de droite : état, activité, dernière lecture
    def _side(self) -> QScrollArea:
        inner = QWidget(); inner.setObjectName("side")
        v = QVBoxLayout(inner); v.setContentsMargins(0, 12, 16, 14)
        m = Module("Activité", "clock", padding=14)
        b = m.body
        b.setSpacing(4)
        st = QHBoxLayout(); st.setSpacing(14)                              # état en une ligne de points
        grid = QVBoxLayout(); grid.setSpacing(3)
        for i in range(0, 4, 2):
            line = QHBoxLayout(); line.setSpacing(14)
            for text, kind in STATE[i:i + 2]:
                cell = QHBoxLayout(); cell.setSpacing(6)
                cell.addWidget(label("●", kind, 7))
                cell.addWidget(label(text, "muted" if kind == "muted" else "", 9, 600))
                cell.addStretch(1)
                line.addLayout(cell, 1)
            grid.addLayout(line)
        st.addLayout(grid)
        b.addLayout(st)
        b.addSpacing(6)
        b.addWidget(SubHead("Dernières actions"))
        for t, what, price, delta, kind in ACTIVITY:
            r = QHBoxLayout(); r.setSpacing(8); r.setContentsMargins(0, 3, 0, 3)
            r.addWidget(label(t, "muted", 8.8, 600))
            r.addWidget(label(what, "red" if kind == "bad" else "", 9.6, 700), 1)
            r.addWidget(label(price, "gold" if kind != "bad" else "muted", 10, 600, title=True))
            d = label(delta, "green" if kind == "ok" else "muted", 8.6, 700)
            d.setFixedWidth(40); d.setAlignment(Qt.AlignmentFlag.AlignRight | Qt.AlignmentFlag.AlignVCenter)
            r.addWidget(d)
            b.addLayout(r)
        b.addSpacing(6)
        b.addWidget(SubHead("Dernière lecture", "il y a 12 s"))
        b.addWidget(label("Gelée bleuet", "accent", 10.2, 700))
        for lot, price, unit, ok in (("Lot de 1", "999", "999", True), ("Lot de 10", "9 500", "950", True),
                                     ("Lot de 100", "89 000", "890", True), ("Lot de 1000", "—", "", False)):
            r = QHBoxLayout(); r.setContentsMargins(0, 2, 0, 2)
            r.addWidget(label(lot, "muted", 9.2, 600), 1)
            r.addWidget(label(price, "gold" if ok else "muted", 10.4, 600, title=True))
            u = label(f"{unit} /u" if unit else "", "muted", 8.6, 500); u.setFixedWidth(56)
            u.setAlignment(Qt.AlignmentFlag.AlignRight | Qt.AlignmentFlag.AlignVCenter)
            r.addWidget(u)
            b.addLayout(r)
        b.addSpacing(8)
        foot = QHBoxLayout()
        foot.addWidget(label("Prêt : F1 sur un objet.", "muted", 9, 600)); foot.addStretch(1)
        foot.addWidget(Button("Lire", "slab", 28, icon="eye"))
        b.addLayout(foot)
        v.addWidget(m)
        v.addStretch(1)
        sa = QScrollArea(); sa.setWidgetResizable(True); sa.setFrameShape(QFrame.Shape.NoFrame)
        sa.setWidget(inner); sa.setFixedWidth(356)
        return sa

    # ---- journal
    def _journal(self) -> QWidget:
        w = QWidget(); w.setObjectName("toolbar"); w.setFixedHeight(200)
        wl = QHBoxLayout(w); wl.setContentsMargins(16, 4, 16, 14)
        tools = [Segmented(["Tout", "Ventes", "Erreurs"], 64, 24),
                 IconTile("copy", "Copier les lignes affichées", "flat", 24),
                 IconTile("trash", "Effacer", "flat", 24)]
        m = Module("Journal", "chat", padding=14, tools=tools)
        self._log = QTextEdit(); self._log.setObjectName("log"); self._log.setReadOnly(True)
        self._log.setFont(font(9.4, 500))
        m.body.addWidget(self._log)
        wl.addWidget(m)
        shadow(m, 18, 2, 70)
        return w

    def _fill_log(self):
        t, pc = T(), pal()
        rep = {"<g>": f'<span style="color:{t.gold};font-weight:700">', "</g>": "</span>",
               "<m>": f'<span style="color:{t.muted}">', "</m>": "</span>",
               "<r>": f'<span style="color:{t.red}">', "</r>": "</span>",
               "<a>": f'<span style="color:{t.accent};font-weight:700">', "</a>": "</span>",
               "<b>": '<span style="font-weight:700">', "</b>": "</span>"}
        html = []
        for ts, msg in LOG:
            if msg is None:
                html.append(f'<div style="margin-top:5px;color:{t.accent};font-family:Fredoka;letter-spacing:1px">'
                            f'{ts.upper()}</div>')
                continue
            for k, v in rep.items():
                msg = msg.replace(k, v)
            html.append(f'<div><span style="color:{t.muted}">{ts}</span>&nbsp;&nbsp;{msg}</div>')
        self._log.setHtml("".join(html))

    # ---- visite guidée : fenêtre de dialogue à mini-bandeau orné
    def show_tour(self):
        if self.tour is None:
            self.tour = TourOverlay(self.content, self.close_tour)
        self.tour.setGeometry(self.content.rect())
        self.tour.show()
        self.tour.raise_()

    def close_tour(self):
        if self.tour:
            self.tour.hide()


class TourOverlay(QWidget):
    """Voile sombre + fenêtre de la visite guidée."""

    def __init__(self, parent, on_close):
        super().__init__(parent)
        later = Button("Plus tard", "slab", 34)
        start = Button("Commencer la visite", height=34, icon="play")
        d = Dialog("Visite guidée", "Bienvenue ! En deux minutes, je te montre comment vendre au juste prix sans "
                   "passer ta journée à comparer les lots. Ouvre l'HDV sur l'onglet « Vente », puis lance la visite.",
                   (later, start))
        d.setFixedSize(520, 236)
        for b in (later, start, d.close_btn):
            b.clicked.connect(on_close)
        shadow(d, 40, 8, 160)
        lay = QVBoxLayout(self)
        lay.addStretch(1)
        lay.addWidget(d, 0, Qt.AlignmentFlag.AlignHCenter)
        lay.addStretch(1)

    def paintEvent(self, _):
        QPainter(self).fillRect(self.rect(), QColor(0, 0, 0, 140))


# ------------------------------------------------------------------ lancement
def _app() -> QApplication:
    app = QApplication.instance() or QApplication(sys.argv)
    load_fonts()
    app.setFont(font(9.5, 500))
    return app


def interactive() -> int:
    app = _app()
    win = MainWindow()
    win.show()
    return app.exec()


def shots(out_dir: str) -> int:
    """Captures hors écran (aucune fenêtre n'apparaît) : un PNG par onglet, par thème, la visite
    guidée et une planche des thèmes."""
    os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
    if sys.platform == "win32":            # le rendu hors écran ne trouve pas seul les polices Windows
        os.environ.setdefault("QT_QPA_FONTDIR", os.path.join(os.environ.get("WINDIR", r"C:\Windows"), "Fonts"))
    app = _app()
    out = Path(out_dir); out.mkdir(parents=True, exist_ok=True)
    win = MainWindow()
    win.show()
    for i, name in enumerate(TABS):
        win.tabs.set_current(i)
        app.processEvents()
        win.grab().save(str(out / f"tab_{i}_{name}.png"))
    win.tabs.set_current(0)
    win.show_tour(); app.processEvents()
    win.grab().save(str(out / "visite.png"))
    win.close_tour()
    thumbs = []
    for key, t in themes.THEMES.items():
        win.set_theme_key(key)
        app.processEvents()
        full = win.grab()
        full.save(str(out / f"theme_{key}.png"))
        thumbs.append((t.name, full.scaledToWidth(600, Qt.TransformationMode.SmoothTransformation)))
    cols = 3
    tw, th = thumbs[0][1].width(), thumbs[0][1].height()
    rows = (len(thumbs) + cols - 1) // cols
    sheet = QPixmap(cols * (tw + 20) + 20, rows * (th + 50) + 20)
    sheet.fill(QColor("#1b1b1b"))
    p = QPainter(sheet)
    for i, (name, pm) in enumerate(thumbs):
        x, y = 20 + (i % cols) * (tw + 20), 20 + (i // cols) * (th + 50)
        p.setPen(QColor("#e8e8e8")); p.setFont(font(13, 600, title=True))
        p.drawText(x, y + 20, name)
        p.drawPixmap(x, y + 30, pm)
    p.end()
    sheet.save(str(out / "themes.png"))
    print(out)
    return 0


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--shots", metavar="DOSSIER")
    a = ap.parse_args()
    sys.exit(shots(a.shots) if a.shots else interactive())
