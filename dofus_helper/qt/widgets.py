"""
Éléments de l'interface Qt. Direction artistique inspirée des nouvelles interfaces de Dofus 3,
sans les reproduire :

- panneaux DOUX : léger dégradé vertical, coins arrondis, filets fins, ombre discrète ;
- l'ORNEMENT du bandeau est le fil conducteur : filet orné sous les titres de modules,
  mini-bandeau orné en tête des fenêtres de dialogue ;
- boutons fins (contour d'un pixel, reflet discret), accent réservé à l'essentiel ;
- polices arrondies : Fredoka (titres, chiffres) et Nunito (texte), licence OFL.

Le thème actif est dans CURRENT ; la fenêtre le change avec set_theme() puis repeint tout.
"""
from __future__ import annotations

from pathlib import Path

from PySide6.QtCore import QPointF, QRectF, Qt, QVariantAnimation, Signal
from PySide6.QtGui import (QColor, QFont, QFontDatabase, QFontMetricsF, QLinearGradient, QPainter,
                           QPainterPath, QPen, QRadialGradient, QTransform)
from PySide6.QtWidgets import (QAbstractButton, QButtonGroup, QFrame, QGraphicsDropShadowEffect,
                               QHBoxLayout, QLabel, QPushButton, QSizePolicy, QVBoxLayout, QWidget)

from . import icons
from . import theme as themes
from .ornaments import MOTIFS, _motif_blade
from .theme import Theme

CURRENT: dict = {"theme": themes.get(themes.DEFAULT)}
FONT_DIR = Path(__file__).with_name("fonts")
TITLE, BODY = "Fredoka", "Nunito"
_NUNITO_STYLES = {400: "Regular", 500: "Medium", 600: "SemiBold", 700: "Bold", 800: "ExtraBold", 900: "Black"}


def load_fonts() -> None:
    """À appeler une fois après la création de QApplication."""
    for f in ("Fredoka.ttf", "Nunito.ttf"):
        QFontDatabase.addApplicationFont(str(FONT_DIR / f))


def T() -> Theme:
    return CURRENT["theme"]


def font(size: float, weight: int = 400, spacing: float = 0.0, title: bool = False) -> QFont:
    """title=True : Fredoka (titres, chiffres) ; sinon Nunito (texte courant)."""
    f = QFont(TITLE if title else BODY)
    f.setPointSizeF(size)
    if title:
        f.setWeight(QFont.Weight(weight))
    else:                         # la police variable Nunito ne suit que le nom de style
        f.setStyleName(_NUNITO_STYLES.get(weight, "Regular"))
    if spacing:
        f.setLetterSpacing(QFont.SpacingType.AbsoluteSpacing, spacing)
    return f


# ------------------------------------------------------------------ palette dérivée du thème
_PAL: dict = {}


def pal(t: Theme | None = None) -> dict:
    """Couleurs tirées du thème : fond, panneau (haut / bas), dalle, creux, filets…"""
    t = t or T()
    if t.key not in _PAL:
        base, panel = QColor(t.body_bottom), QColor(t.body_top)
        _PAL[t.key] = {
            "base": base.darker(118),                 # fond de la fenêtre
            "panel_top": panel.lighter(112),          # panneau : haut un peu plus clair
            "panel": panel,
            "slab": panel.lighter(116),               # dalles (lignes de liste)
            "slab_hi": panel.lighter(132),
            "recess": base.darker(128),               # creux : champs, rails
            "edge": QColor(0, 0, 0, 105),             # filet sombre fin
            "shine": QColor(255, 255, 255, 20),       # reflet du bord haut
            "line": QColor(255, 255, 255, 22),        # séparateurs
            "accent": QColor(t.accent), "gold": QColor(t.gold), "text": QColor(t.text),
            "muted": QColor(t.muted), "green": QColor(t.green), "red": QColor(t.red),
        }
    return _PAL[t.key]


def color(role) -> QColor:
    if isinstance(role, QColor):
        return role
    return QColor(pal()[role]) if role in pal() else QColor(role)


def alpha(c, a: float) -> QColor:
    c = QColor(color(c))
    c.setAlphaF(a)
    return c


def shadow(widget: QWidget, blur: int = 22, dy: int = 3, a: int = 90) -> None:
    fx = QGraphicsDropShadowEffect(widget)
    fx.setBlurRadius(blur)
    fx.setOffset(0, dy)
    fx.setColor(QColor(0, 0, 0, a))
    widget.setGraphicsEffect(fx)


def draw_title(p: QPainter, rect: QRectF, text: str, f: QFont, fill="#ffffff", edge=None,
               align=Qt.AlignmentFlag.AlignCenter) -> None:
    """Titre clair au liseré sombre FIN et à l'ombre douce (titres de bandeau)."""
    fm = QFontMetricsF(f)
    tw = fm.horizontalAdvance(text)
    x = rect.left() if align & Qt.AlignmentFlag.AlignLeft else rect.center().x() - tw / 2
    y = rect.center().y() + (fm.ascent() - fm.descent()) / 2
    path = QPainterPath()
    path.addText(x, y, f, text)
    path.setFillRule(Qt.FillRule.WindingFill)        # les contours de Fredoka se chevauchent (t, f)
    p.save()
    p.setRenderHint(QPainter.RenderHint.Antialiasing)
    e = QColor(edge) if edge is not None else QColor(0, 0, 0)
    sh = QColor(e); sh.setAlpha(90)
    p.fillPath(path.translated(0, 1.6), sh)                                    # ombre douce
    e.setAlpha(170)
    p.strokePath(path, QPen(e, 1.3, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap, Qt.PenJoinStyle.RoundJoin))
    p.fillPath(path, color(fill))
    p.restore()


def _motif(t: Theme, h: float, scale: float) -> QPainterPath:
    return QTransform().scale(scale, scale).map(MOTIFS.get(t.motif, _motif_blade)(h / scale))


def _paint_motif(p: QPainter, w: float, motif: QPainterPath, t: Theme, inset: float, strength: float, scale: float):
    dark = QColor(t.band_edge).darker(150); dark.setAlpha(int(150 * strength))
    light = QColor(255, 255, 255, int(38 * strength))
    p.setBrush(Qt.BrushStyle.NoBrush)
    for side in (0, 1):
        tr = QTransform().translate(inset, 0) if side == 0 else QTransform().translate(w - inset, 0).scale(-1, 1)
        path = tr.map(motif)
        p.setPen(QPen(light, max(1.2, 2.2 * scale))); p.drawPath(path.translated(0, max(0.9, 1.2 * scale)))
        p.setPen(QPen(dark, max(1.1, 2.0 * scale))); p.drawPath(path)


def paint_band(p: QPainter, rect: QRectF, t: Theme, motif_scale: float = 1.0, inset: float = 60.0,
               radius: float = 0.0) -> None:
    """Dégradé + reflet + motif en relief : le bandeau de titre (aussi en petit)."""
    w, h = rect.width(), rect.height()
    p.save()
    p.setRenderHint(QPainter.RenderHint.Antialiasing)
    p.translate(rect.topLeft())
    clip = QPainterPath()
    clip.addRoundedRect(QRectF(0, 0, w, h + radius + 1), radius, radius)
    p.setClipPath(clip)
    p.setClipRect(QRectF(0, 0, w, h), Qt.ClipOperation.IntersectClip)
    g = QLinearGradient(0, 0, w, 0)
    g.setColorAt(0, QColor(t.band_edge)); g.setColorAt(0.5, QColor(t.band_mid)); g.setColorAt(1, QColor(t.band_edge))
    p.fillRect(QRectF(0, 0, w, h), g)
    sheen = QLinearGradient(0, 0, 0, h)
    sheen.setColorAt(0, QColor(255, 255, 255, 34)); sheen.setColorAt(0.5, QColor(255, 255, 255, 0))
    sheen.setColorAt(1, QColor(0, 0, 0, 40))
    p.fillRect(QRectF(0, 0, w, h), sheen)
    _paint_motif(p, w, _motif(t, h, motif_scale), t, inset, 1.0, motif_scale)
    p.restore()


def paint_divider(p: QPainter, x0: float, x1: float, y: float, t: Theme) -> None:
    """Filet orné (le motif du bandeau réduit à un trait) : petit losange, puis un trait gravé
    qui s'efface vers la droite."""
    if x1 - x0 < 20:
        return
    p.save()
    p.setRenderHint(QPainter.RenderHint.Antialiasing)
    acc = QColor(t.accent)
    d = QPainterPath()
    d.moveTo(x0, y); d.lineTo(x0 + 5, y - 3.5); d.lineTo(x0 + 10, y); d.lineTo(x0 + 5, y + 3.5); d.closeSubpath()
    p.setPen(Qt.PenStyle.NoPen)
    p.setBrush(alpha(acc, 0.75)); p.drawPath(d)
    for dy, c in ((0.0, QColor(0, 0, 0, 120)), (1.0, QColor(255, 255, 255, 22))):   # trait gravé
        g = QLinearGradient(x0 + 14, 0, x1, 0)
        c2 = QColor(c); c2.setAlpha(0)
        g.setColorAt(0, c); g.setColorAt(1, c2)
        p.setPen(QPen(g, 1)); p.drawLine(QPointF(x0 + 14, y + dy), QPointF(x1, y + dy))
    p.restore()


def paint_coin(p: QPainter, r: QRectF) -> None:
    """Pièce de kamas (dégradé doré, cerclage, reflet)."""
    p.save()
    p.setRenderHint(QPainter.RenderHint.Antialiasing)
    s = r.width()
    g = QRadialGradient(QPointF(r.left() + s * 0.38, r.top() + s * 0.32), s * 0.7)
    g.setColorAt(0, QColor("#fff1c4")); g.setColorAt(0.55, QColor("#eab04a")); g.setColorAt(1, QColor("#a2661f"))
    p.setPen(QPen(QColor(70, 40, 8, 200), max(1.0, s * 0.04))); p.setBrush(g)
    p.drawEllipse(r.adjusted(s * 0.04, s * 0.04, -s * 0.04, -s * 0.04))
    p.setPen(QPen(QColor(255, 246, 214, 150), max(0.8, s * 0.035))); p.setBrush(Qt.BrushStyle.NoBrush)
    p.drawEllipse(r.adjusted(s * 0.25, s * 0.25, -s * 0.25, -s * 0.25))
    p.restore()


def paint_panel(p: QPainter, r: QRectF, radius: float = 8.0, top=None, bottom=None, border=None) -> QPainterPath:
    """Panneau doux : dégradé vertical, filet sombre fin, reflet d'un pixel en haut."""
    pc = pal()
    path = QPainterPath(); path.addRoundedRect(r, radius, radius)
    g = QLinearGradient(0, r.top(), 0, r.bottom())
    g.setColorAt(0, top or pc["panel_top"]); g.setColorAt(1, bottom or pc["panel"])
    p.fillPath(path, g)
    p.setBrush(Qt.BrushStyle.NoBrush)
    p.setPen(QPen(border or pc["edge"], 1)); p.drawPath(path)
    p.setPen(QPen(pc["shine"], 1))
    p.drawLine(QPointF(r.left() + radius, r.top() + 1), QPointF(r.right() - radius, r.top() + 1))
    return path


class _Hover:
    """Repeint au survol (widgets peints à la main)."""

    def enterEvent(self, e):
        self.update(); super().enterEvent(e)

    def leaveEvent(self, e):
        self.update(); super().leaveEvent(e)


# ------------------------------------------------------------------ petits éléments
def label(text: str, kind: str = "", size: float = 9.5, weight: int = 400, wrap: bool = False,
          title: bool = False, spacing: float = 0.0) -> QLabel:
    lb = QLabel(text)
    if kind:
        lb.setObjectName(kind)          # muted, gold, green, red, accent
    lb.setFont(font(size, weight, spacing, title))
    lb.setWordWrap(wrap)
    return lb


def caps(text: str, kind: str = "muted", size: float = 8.2) -> QLabel:
    """Petit libellé en capitales espacées (en-têtes de colonnes, légendes de chiffres)."""
    return label(text.upper(), kind, size, 500, title=True, spacing=1.3)


def number(text: str, kind: str = "gold", size: float = 17) -> QLabel:
    """Chiffre mis en avant (Fredoka, sans contour)."""
    return label(text, kind, size, 600, title=True)


class KeyCap(QWidget):
    """Touche de clavier. variant "band" : cerclée de blanc sur le bandeau ; "body" : touche fine."""

    def __init__(self, text: str, variant: str = "body", parent=None):
        super().__init__(parent)
        self.text, self.variant = text, variant
        self.f = font(8.5 if variant == "band" else 8.8, 500 if variant == "band" else 600, title=variant != "band")
        w = QFontMetricsF(self.f).horizontalAdvance(text) + 14
        self.setFixedSize(int(max(24, w)), 22 if variant == "band" else 24)

    def paintEvent(self, _):
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        r = QRectF(self.rect()).adjusted(0.5, 0.5, -0.5, -0.5)
        if self.variant == "band":
            p.setPen(QPen(QColor(255, 255, 255, 200), 1.3)); p.setBrush(Qt.BrushStyle.NoBrush)
            p.drawRoundedRect(r, 4, 4)
            p.setPen(QColor("#ffffff"))
        else:
            pc = pal()
            p.setPen(Qt.PenStyle.NoPen); p.setBrush(QColor(0, 0, 0, 90))
            p.drawRoundedRect(r, 4, 4)                                    # bord bas de la touche
            top = r.adjusted(0, 0, 0, -2)
            g = QLinearGradient(0, top.top(), 0, top.bottom())
            g.setColorAt(0, pc["slab_hi"]); g.setColorAt(1, pc["slab"])
            p.setBrush(g); p.setPen(QPen(pc["edge"], 1))
            p.drawRoundedRect(top, 4, 4)
            r = top
            p.setPen(pc["text"])
        p.setFont(self.f)
        p.drawText(r, Qt.AlignmentFlag.AlignCenter, self.text)


def keys(text: str) -> QWidget:
    """« ctrl+alt+f3 » → touches séparées par des +."""
    w = QWidget()
    row = QHBoxLayout(w)
    row.setContentsMargins(0, 0, 0, 0)
    row.setSpacing(3)
    for i, part in enumerate(text.split("+")):
        if i:
            row.addWidget(label("+", "muted", 8.5, 600))
        row.addWidget(KeyCap(part.capitalize() if len(part) > 2 else part.upper()))
    return w


class Tag(QLabel):
    """Étiquette discrète en capitales : fond teinté, texte coloré. kind : ok, run, warn, bad, info."""

    def __init__(self, text: str, kind: str = "run", parent=None):
        super().__init__(text.upper(), parent)
        self.setObjectName("tag")
        self.setProperty("kind", kind)
        self.setFont(font(7.4, 500, 0.9, title=True))
        self.setFixedHeight(18)
        self.setAlignment(Qt.AlignmentFlag.AlignCenter)


class IconTile(_Hover, QAbstractButton):
    """Petit bouton carré à icône. variant : slab (gris), danger, accent, flat (sans fond)."""

    def __init__(self, icon: str, tip: str = "", variant: str = "slab", size: int = 32, checkable: bool = False,
                 parent=None):
        super().__init__(parent)
        self.icon, self.variant = icon, variant
        self.setFixedSize(size, size)
        self.setCheckable(checkable)
        self.setToolTip(tip)
        self.setCursor(Qt.CursorShape.PointingHandCursor)

    def paintEvent(self, _):
        pc = pal()
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        r = QRectF(self.rect()).adjusted(0.5, 0.5, -0.5, -0.5)
        hover = self.underMouse()
        if self.variant == "flat":
            if hover:
                p.setPen(Qt.PenStyle.NoPen); p.setBrush(QColor(255, 255, 255, 22))
                p.drawRoundedRect(r, 5, 5)
            ic = pc["text"] if hover else pc["muted"]
        elif self.variant == "danger":
            red = pc["red"]
            p.setPen(QPen(alpha(red, 0.45), 1)); p.setBrush(alpha(red, 0.22 if hover else 0.12))
            p.drawRoundedRect(r, 6, 6)
            ic = red.lighter(115)
        elif self.variant == "accent":
            acc = pc["accent"].lighter(108) if hover else pc["accent"]
            g = QLinearGradient(0, r.top(), 0, r.bottom())
            g.setColorAt(0, acc.lighter(106)); g.setColorAt(1, acc.darker(108))
            p.setPen(QPen(acc.darker(150), 1)); p.setBrush(g)
            p.drawRoundedRect(r, 6, 6)
            ic = QColor(T().on_accent)
        else:
            top, bot = (pc["slab_hi"], pc["slab"]) if not hover else (pc["slab_hi"].lighter(110), pc["slab"].lighter(110))
            if self.isChecked():
                top, bot = pc["slab_hi"].lighter(112), pc["slab_hi"]
            paint_panel(p, r, 6, top, bot)
            ic = pc["accent"] if self.isChecked() else pc["text"]
        s = r.width() * (0.5 if self.variant != "flat" else 0.58)
        icons.paint(p, QRectF(r.center().x() - s / 2, r.center().y() - s / 2, s, s), self.icon, ic)


class Button(_Hover, QAbstractButton):
    """Bouton fin : contour d'un pixel, dégradé discret, reflet d'un pixel, capitales espacées.
    variant : accent (action principale), slab (secondaire), danger."""

    def __init__(self, text: str, variant: str = "accent", height: int = 34, min_width: int = 0, icon: str = "",
                 parent=None):
        super().__init__(parent)
        self.setText(text)
        self.variant, self.icon = variant, icon
        self.f = font(9.4 if height >= 32 else 8.8, 500, 1.2, title=True)
        w = QFontMetricsF(self.f).horizontalAdvance(text.upper()) + 34 + (22 if icon else 0)
        self.setFixedHeight(height)
        self.setMinimumWidth(int(max(min_width, w)))
        self.setCursor(Qt.CursorShape.PointingHandCursor)

    def paintEvent(self, _):
        pc = pal()
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        r = QRectF(self.rect()).adjusted(0.5, 0.5, -0.5, -0.5)
        hover, down = self.underMouse(), self.isDown()
        if self.variant == "accent":
            c = pc["accent"].lighter(107) if hover else pc["accent"]
            top, bot, edge, fg = c.lighter(108), c.darker(112), c.darker(165), QColor(T().on_accent)
        elif self.variant == "danger":
            c = pc["red"]
            top, bot = alpha(c, 0.30 if hover else 0.20), alpha(c, 0.18 if hover else 0.10)
            edge, fg = alpha(c, 0.55), c.lighter(112)
        else:
            top, bot = (pc["slab_hi"].lighter(108), pc["slab"].lighter(108)) if hover else (pc["slab_hi"], pc["slab"])
            edge, fg = pc["edge"], pc["text"]
        if down:
            top = bot
        path = QPainterPath(); path.addRoundedRect(r, 6, 6)
        g = QLinearGradient(0, r.top(), 0, r.bottom())
        g.setColorAt(0, top); g.setColorAt(1, bot)
        p.fillPath(path, g)
        p.setPen(QPen(edge, 1)); p.drawPath(path)
        p.setPen(QPen(QColor(255, 255, 255, 60 if self.variant == "accent" else 22), 1))
        p.drawLine(QPointF(r.left() + 6, r.top() + 1.2), QPointF(r.right() - 6, r.top() + 1.2))
        text = self.text().upper()
        fm = QFontMetricsF(self.f)
        tw = fm.horizontalAdvance(text)
        s = 14 if self.icon else 0
        x0 = r.center().x() - (tw + (s + 7 if s else 0)) / 2
        if s:
            icons.paint(p, QRectF(x0, r.center().y() - s / 2, s, s), self.icon, fg)
            x0 += s + 7
        p.setFont(self.f); p.setPen(fg)
        p.drawText(QRectF(x0, r.top(), tw + 4, r.height()), Qt.AlignmentFlag.AlignVCenter, text)


class Toggle(QAbstractButton):
    """Interrupteur : rail creusé + bouton d'accent (éteint) ; rail d'accent + bouton clair (allumé)."""

    def __init__(self, checked: bool = False, parent=None):
        super().__init__(parent)
        self.setCheckable(True)
        self.setChecked(checked)
        self.setCursor(Qt.CursorShape.PointingHandCursor)
        self.setFixedSize(40, 22)
        self._pos = 1.0 if checked else 0.0
        self._anim = QVariantAnimation(self, duration=150)
        self._anim.valueChanged.connect(self._step)
        self.toggled.connect(self._go)

    def _go(self, on: bool):
        self._anim.stop()
        self._anim.setStartValue(self._pos)
        self._anim.setEndValue(1.0 if on else 0.0)
        self._anim.start()

    def _step(self, v):
        self._pos = float(v)
        self.update()

    def paintEvent(self, _):
        pc = pal()
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        r = QRectF(self.rect()).adjusted(1, 2, -1, -2)
        on = self._pos >= 0.5
        p.setPen(QPen(pc["edge"], 1)); p.setBrush(alpha(pc["accent"], 0.85) if on else pc["recess"])
        p.drawRoundedRect(r, r.height() / 2, r.height() / 2)
        d = r.height() - 6
        x = r.left() + 3 + (r.width() - 6 - d) * self._pos
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor("#ffffff") if on else pc["accent"])
        p.drawEllipse(QRectF(x, r.top() + 3, d, d))


class ProgressBar(QWidget):
    """Barre de progression fine (rail creusé, remplissage en dégradé)."""

    def __init__(self, value: float = 0.0, height: int = 6, fill="accent", parent=None):
        super().__init__(parent)
        self.value, self.fill = value, fill
        self.setFixedHeight(height)
        self.setSizePolicy(QSizePolicy.Policy.Expanding, QSizePolicy.Policy.Fixed)

    def paintEvent(self, _):
        pc = pal()
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        r = QRectF(self.rect())
        rad = r.height() / 2
        p.setPen(Qt.PenStyle.NoPen); p.setBrush(pc["recess"])
        p.drawRoundedRect(r, rad, rad)
        f = QRectF(r.left(), r.top(), r.width() * self.value, r.height())
        if f.width() > 1:
            c = color(self.fill)
            g = QLinearGradient(f.left(), 0, f.right(), 0)
            g.setColorAt(0, c.darker(125)); g.setColorAt(1, c)
            p.setBrush(g)
            p.drawRoundedRect(f, rad, rad)


# ------------------------------------------------------------------ panneaux
class Module(QFrame):
    """Panneau doux. Titre (icône d'accent + capitales) suivi du filet orné ; remplir .body."""
    HEAD = 30

    def __init__(self, title: str = "", icon: str = "", padding: int = 16, accent: bool = False, tools=None,
                 parent=None):
        super().__init__(parent)
        self.title, self.icon, self.accent = title.upper(), icon, accent
        self.pad = padding
        lay = QVBoxLayout(self)
        lay.setContentsMargins(padding, padding + (self.HEAD if title else 0), padding, padding)
        lay.setSpacing(8)
        self.body = lay
        self.head_font = font(9.3, 500, 1.8, title=True)
        self.tools = None
        if tools:                                       # petits boutons à droite du titre
            self.tools = QWidget(self)
            tr = QHBoxLayout(self.tools); tr.setContentsMargins(0, 0, 0, 0); tr.setSpacing(4)
            for w in tools:
                tr.addWidget(w)
            self.tools.adjustSize()

    def resizeEvent(self, e):
        super().resizeEvent(e)
        if self.tools:
            self.tools.move(self.width() - self.pad - self.tools.width(), self.pad - 4)

    def paintEvent(self, _):
        pc = pal()
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        r = QRectF(self.rect()).adjusted(0.5, 0.5, -0.5, -0.5)
        paint_panel(p, r, 8, border=alpha(pc["accent"], 0.7) if self.accent else None)
        if not self.title:
            return
        x, y = r.left() + self.pad, r.top() + self.pad + 9
        if self.icon:
            icons.paint(p, QRectF(x, y - 7.5, 15, 15), self.icon, pc["accent"])
            x += 22
        fm = QFontMetricsF(self.head_font)
        p.setFont(self.head_font); p.setPen(pc["text"])
        p.drawText(QPointF(x, y + (fm.ascent() - fm.descent()) / 2), self.title)
        x += fm.horizontalAdvance(self.title) + 12
        end = (self.tools.x() - 10) if self.tools else r.right() - self.pad
        paint_divider(p, x, end, y, T())


class Slab(_Hover, QFrame):
    """Ligne de liste en léger relief. selected : filet d'accent. Remplir .row (QHBoxLayout)."""
    clicked = Signal()

    def __init__(self, selected: bool = False, parent=None):
        super().__init__(parent)
        self.selected = selected
        self.row = QHBoxLayout(self)
        self.row.setContentsMargins(10, 8, 12, 8)
        self.row.setSpacing(10)

    def mouseReleaseEvent(self, e):
        self.clicked.emit()
        super().mouseReleaseEvent(e)

    def paintEvent(self, _):
        pc = pal()
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        r = QRectF(self.rect()).adjusted(0.5, 0.5, -0.5, -0.5)
        top, bot = pc["slab"].lighter(105), pc["slab"].darker(104)
        if self.underMouse():
            top, bot = top.lighter(108), bot.lighter(108)
        paint_panel(p, r, 6, top, bot, alpha(pc["accent"], 0.8) if self.selected else None)
        if self.selected:                                   # liseré d'accent à gauche
            p.setPen(Qt.PenStyle.NoPen); p.setBrush(pc["accent"])
            p.drawRoundedRect(QRectF(r.left() + 3, r.top() + 8, 2.5, r.height() - 16), 1.2, 1.2)


class IconBadge(QWidget):
    """Pastille d'icône teintée (fond translucide, icône colorée) à gauche d'une ligne."""

    def __init__(self, icon: str, tint="accent", size: int = 32, parent=None):
        super().__init__(parent)
        self.icon, self.tint = icon, tint
        self.setFixedSize(size, size)

    def paintEvent(self, _):
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        r = QRectF(self.rect()).adjusted(0.5, 0.5, -0.5, -0.5)
        c = color(self.tint)
        p.setPen(QPen(alpha(c, 0.32), 1)); p.setBrush(alpha(c, 0.13))
        p.drawRoundedRect(r, 7, 7)
        s = r.width() * 0.5
        icons.paint(p, QRectF(r.center().x() - s / 2, r.center().y() - s / 2, s, s), self.icon, c)


# ------------------------------------------------------------------ fenêtre de dialogue
class Dialog(QFrame):
    """Fenêtre de dialogue : mini-bandeau orné (comme la fenêtre principale), texte, boutons."""
    HEAD = 44

    def __init__(self, title: str, text: str, buttons=(), parent=None):
        super().__init__(parent)
        self.title = title
        lay = QVBoxLayout(self)
        lay.setContentsMargins(24, self.HEAD + 18, 24, 20)
        lay.setSpacing(16)
        body = label(text, "", 10.2, 500, wrap=True)
        lay.addWidget(body)
        self.buttons = QHBoxLayout(); self.buttons.setSpacing(8)
        self.buttons.addStretch(1)
        for b in buttons:
            self.buttons.addWidget(b)
        lay.addLayout(self.buttons)
        self.close_btn = BandButton("cross", "Fermer", danger=True, parent=self)

    def resizeEvent(self, e):
        super().resizeEvent(e)
        self.close_btn.move(self.width() - 40, (self.HEAD - 30) // 2)

    def paintEvent(self, _):
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        r = QRectF(self.rect()).adjusted(0.5, 0.5, -0.5, -0.5)
        paint_panel(p, r, 10)
        paint_band(p, QRectF(r.left(), r.top(), r.width(), self.HEAD), T(), motif_scale=0.7, inset=14, radius=10)
        p.setPen(QPen(QColor(0, 0, 0, 120), 1))
        p.drawLine(QPointF(r.left(), r.top() + self.HEAD), QPointF(r.right(), r.top() + self.HEAD))
        draw_title(p, QRectF(r.left(), r.top(), r.width(), self.HEAD - 2), self.title, font(13, 600, title=True),
                   edge=QColor(T().band_edge).darker(240))


# ------------------------------------------------------------------ bandeau = barre de titre
class BandButton(_Hover, QAbstractButton):
    """Bouton blanc du bandeau (épingle, réduire, agrandir, fermer)."""

    def __init__(self, icon: str, tip: str, checkable: bool = False, danger: bool = False, parent=None):
        super().__init__(parent)
        self.icon, self.danger = icon, danger
        self.setFixedSize(34, 30)
        self.setToolTip(tip)
        self.setCheckable(checkable)
        self.setCursor(Qt.CursorShape.PointingHandCursor)

    def paintEvent(self, _):
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        r = QRectF(self.rect()).adjusted(2, 2, -2, -2)
        if self.underMouse() or self.isChecked():
            p.setPen(Qt.PenStyle.NoPen)
            p.setBrush(QColor("#c4373f") if self.danger and self.underMouse()
                       else QColor(0, 0, 0, 60) if self.isChecked() else QColor(255, 255, 255, 36))
            p.drawRoundedRect(r, 5, 5)
        c = QColor("#ffffff")
        cx, cy = r.center().x(), r.center().y()
        if self.icon in ("min", "max", "restore"):
            p.setPen(QPen(c, 1.4)); p.setBrush(Qt.BrushStyle.NoBrush)
            if self.icon == "min":
                p.drawLine(QPointF(cx - 6, cy + 1), QPointF(cx + 6, cy + 1))
            elif self.icon == "max":
                p.drawRoundedRect(QRectF(cx - 5.5, cy - 5.5, 11, 11), 2, 2)
            else:
                p.drawRoundedRect(QRectF(cx - 6, cy - 3, 9, 9), 2, 2)
                p.drawPolyline([QPointF(cx - 3, cy - 5), QPointF(cx - 3, cy - 7.5), QPointF(cx + 7, cy - 7.5),
                                QPointF(cx + 7, cy + 2.5), QPointF(cx + 4.5, cy + 2.5)])
        elif self.icon == "cross":
            p.setPen(QPen(c, 1.6, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap))
            p.drawLine(QPointF(cx - 5.5, cy - 5.5), QPointF(cx + 5.5, cy + 5.5))
            p.drawLine(QPointF(cx + 5.5, cy - 5.5), QPointF(cx - 5.5, cy + 5.5))
        else:
            if not self.isChecked():
                c.setAlpha(175)
            icons.paint(p, QRectF(cx - 7.5, cy - 7.5, 15, 15), self.icon, c)


class TitleBar(QWidget):
    """Bandeau orné qui sert de barre de titre : glisser = déplacer, double-clic = agrandir,
    bords = redimensionner. Boutons : épingler, réduire, agrandir, fermer."""
    HEIGHT = 52
    GRIP = 5

    def __init__(self, title: str, key: str = "", parent=None):
        super().__init__(parent)
        self.setFixedHeight(self.HEIGHT)
        self.setMouseTracking(True)
        self.title = title
        self.title_font = font(16, 600, title=True)
        row = QHBoxLayout(self)
        row.setContentsMargins(10, 0, 8, 2)
        row.setSpacing(2)
        self.pin_btn = BandButton("pin", "Toujours au-dessus du jeu (clic = activer / couper)", checkable=True)
        row.addWidget(self.pin_btn)
        row.addStretch(1)
        self.min_btn = BandButton("min", "Réduire")
        self.max_btn = BandButton("max", "Agrandir")
        self.close_btn = BandButton("cross", "Fermer (l'outil reste dans la zone de notification)", danger=True)
        for b in (self.min_btn, self.max_btn, self.close_btn):
            row.addWidget(b)
        self.cap = KeyCap(key, "band", self) if key else None
        if self.cap:
            self.cap.setToolTip("Afficher / cacher cette fenêtre depuis le jeu")

    def set_maximized(self, on: bool):
        self.max_btn.icon = "restore" if on else "max"
        self.max_btn.setToolTip("Restaurer" if on else "Agrandir")
        self.max_btn.update()

    def _title_x(self) -> float:
        tw = QFontMetricsF(self.title_font).horizontalAdvance(self.title)
        cap_w = self.cap.width() + 10 if self.cap else 0
        return self.width() / 2 - (34 + tw + cap_w) / 2

    def resizeEvent(self, e):
        super().resizeEvent(e)
        if self.cap:
            tw = QFontMetricsF(self.title_font).horizontalAdvance(self.title)
            self.cap.move(int(self._title_x() + 34 + tw + 10), self.HEIGHT // 2 - 12)

    def _edges(self, pos) -> Qt.Edge:
        if self.window().isMaximized():
            return Qt.Edge(0)
        e = Qt.Edge(0)
        if pos.y() <= self.GRIP:
            e |= Qt.Edge.TopEdge
        if pos.x() <= self.GRIP:
            e |= Qt.Edge.LeftEdge
        elif pos.x() >= self.width() - self.GRIP:
            e |= Qt.Edge.RightEdge
        if e & Qt.Edge.TopEdge and not e & (Qt.Edge.LeftEdge | Qt.Edge.RightEdge):
            if pos.x() <= self.GRIP * 3:
                e |= Qt.Edge.LeftEdge
            elif pos.x() >= self.width() - self.GRIP * 3:
                e |= Qt.Edge.RightEdge
        return e

    def mouseMoveEvent(self, ev):
        e = self._edges(ev.position().toPoint())
        Tp, L, R = Qt.Edge.TopEdge, Qt.Edge.LeftEdge, Qt.Edge.RightEdge
        if e == Tp:
            self.setCursor(Qt.CursorShape.SizeVerCursor)
        elif e in (L, R):
            self.setCursor(Qt.CursorShape.SizeHorCursor)
        elif e:
            self.setCursor(Qt.CursorShape.SizeFDiagCursor if e & L else Qt.CursorShape.SizeBDiagCursor)
        else:
            self.unsetCursor()

    def mousePressEvent(self, ev):
        if ev.button() != Qt.MouseButton.LeftButton:
            return
        handle = self.window().windowHandle()
        if handle is None:
            return
        e = self._edges(ev.position().toPoint())
        if e:
            handle.startSystemResize(e)
        else:
            handle.startSystemMove()          # Windows gère l'aimantation (Aero Snap)

    def mouseDoubleClickEvent(self, ev):
        if ev.button() == Qt.MouseButton.LeftButton:
            self.max_btn.click()

    def paintEvent(self, _):
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        w, h = self.width(), self.height()
        paint_band(p, QRectF(0, 0, w, h), T())
        p.setPen(QPen(QColor(255, 255, 255, 60), 1))
        p.drawLine(QPointF(0, h - 1.5), QPointF(w, h - 1.5))
        p.setPen(QPen(QColor(0, 0, 0, 130), 1))
        p.drawLine(QPointF(0, h - 0.5), QPointF(w, h - 0.5))
        x0 = self._title_x()
        tw = QFontMetricsF(self.title_font).horizontalAdvance(self.title)
        paint_coin(p, QRectF(x0, h / 2 - 13, 25, 25))
        draw_title(p, QRectF(x0 + 34, 0, tw + 4, h - 2), self.title, self.title_font,
                   edge=QColor(T().band_edge).darker(240), align=Qt.AlignmentFlag.AlignLeft)


# ------------------------------------------------------------------ onglets et sélecteurs
class TabBar(QWidget):
    """Onglets en capitales espacées, soulignés ; l'onglet actif prend l'accent."""
    currentChanged = Signal(int)

    def __init__(self, names, parent=None):
        super().__init__(parent)
        self.group = QButtonGroup(self)
        self.group.setExclusive(True)
        row = QHBoxLayout(self)
        row.setContentsMargins(0, 0, 0, 0)
        row.setSpacing(3)
        for i, n in enumerate(names):
            b = QPushButton(n.upper())
            b.setObjectName("tab")
            b.setCheckable(True)
            b.setFont(font(9.8, 400, 2.0, title=True))
            b.setFixedHeight(48)
            b.setCursor(Qt.CursorShape.PointingHandCursor)
            self.group.addButton(b, i)
            row.addWidget(b)
        self.group.button(0).setChecked(True)
        self.group.idClicked.connect(self.currentChanged)

    def set_current(self, i: int):
        self.group.button(i).setChecked(True)
        self.currentChanged.emit(i)


class Segmented(QWidget):
    """Choix collés (filtres, mode d'undercut…)."""
    currentChanged = Signal(int)

    def __init__(self, labels, width: int = 40, height: int = 28, parent=None):
        super().__init__(parent)
        self.group = QButtonGroup(self)
        row = QHBoxLayout(self)
        row.setContentsMargins(0, 0, 0, 0)
        row.setSpacing(0)
        for i, text in enumerate(labels):
            b = QPushButton(text)
            b.setObjectName("seg")
            b.setProperty("pos", "first" if i == 0 else "last" if i == len(labels) - 1 else "mid")
            b.setCheckable(True)
            b.setFixedHeight(height)
            b.setMinimumWidth(width)
            b.setFont(font(9, 500, 0.6, title=True))
            b.setCursor(Qt.CursorShape.PointingHandCursor)
            self.group.addButton(b, i)
            row.addWidget(b)
        self.group.button(0).setChecked(True)
        self.group.idClicked.connect(self.currentChanged)


class ThemeTile(_Hover, QAbstractButton):
    """Vignette d'un thème : mini fenêtre (bandeau orné, panneau, bouton d'accent) + nom."""

    def __init__(self, t: Theme, parent=None):
        super().__init__(parent)
        self.t = t
        self.setCheckable(True)
        self.setCursor(Qt.CursorShape.PointingHandCursor)
        self.setToolTip(f"Thème {t.name}")
        self.setFixedSize(150, 92)

    def paintEvent(self, _):
        t = self.t
        tp = pal(t)
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        r = QRectF(self.rect()).adjusted(1.5, 1.5, -1.5, -1.5)
        path = QPainterPath(); path.addRoundedRect(r, 8, 8)
        p.save()
        p.setClipPath(path)
        p.fillRect(r, tp["base"])
        paint_band(p, QRectF(r.left(), r.top(), r.width(), 24), t, motif_scale=0.5, inset=-30)
        mod = QRectF(r.left() + 8, r.top() + 32, r.width() - 16, 24)
        g = QLinearGradient(0, mod.top(), 0, mod.bottom())
        g.setColorAt(0, tp["panel_top"]); g.setColorAt(1, tp["panel"])
        p.setPen(QPen(tp["edge"], 1)); p.setBrush(g)
        p.drawRoundedRect(mod, 5, 5)
        p.setPen(QPen(QColor(t.accent).darker(160), 1)); p.setBrush(QColor(t.accent))
        p.drawRoundedRect(QRectF(mod.right() - 32, mod.top() + 6, 26, 12), 4, 4)
        p.setPen(Qt.PenStyle.NoPen); p.setBrush(tp["recess"])
        p.drawRoundedRect(QRectF(mod.left() + 7, mod.top() + 10, 54, 4), 2, 2)
        p.setBrush(QColor(t.accent))
        p.drawRoundedRect(QRectF(mod.left() + 7, mod.top() + 10, 32, 4), 2, 2)
        p.restore()
        p.setPen(QColor(t.text))
        p.setFont(font(9.5, 500, title=True))
        p.drawText(QRectF(r.left() + 10, r.top() + 60, r.width() - 20, 26),
                   Qt.AlignmentFlag.AlignVCenter | Qt.AlignmentFlag.AlignLeft, t.name)
        sel = self.isChecked()
        p.setBrush(Qt.BrushStyle.NoBrush)
        p.setPen(QPen(QColor(T().accent), 2) if sel else QPen(QColor(255, 255, 255, 70 if self.underMouse() else 25), 1))
        p.drawRoundedRect(r, 8, 8)
        if sel:
            c = QRectF(r.right() - 22, r.bottom() - 22, 15, 15)
            p.setPen(Qt.PenStyle.NoPen); p.setBrush(QColor(T().accent))
            p.drawEllipse(c)
            icons.paint(p, c.adjusted(3, 3, -3, -3), "check", QColor(T().on_accent))


# ------------------------------------------------------------------ feuille de style
def _arrow_svg(col: str) -> str:
    """Chevron des listes déroulantes (la feuille de style Qt n'accepte qu'une image)."""
    import tempfile
    path = Path(tempfile.gettempdir()) / "dofus_price_helper_qt" / f"arrow_{col.lstrip('#')}.svg"
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(f'<svg xmlns="http://www.w3.org/2000/svg" width="10" height="6" viewBox="0 0 10 6">'
                        f'<path d="M1 1l4 4 4-4" fill="none" stroke="{col}" stroke-width="1.5" '
                        f'stroke-linecap="round" stroke-linejoin="round"/></svg>', encoding="utf-8")
    return path.as_posix()


def stylesheet(t: Theme) -> str:
    pc = pal(t)

    def rgba(c, a: float) -> str:
        c = QColor(c)
        return f"rgba({c.red()},{c.green()},{c.blue()},{a})"

    recess, slab, slab_hi, panel = (pc[k].name() for k in ("recess", "slab", "slab_hi", "panel"))
    edge = "rgba(0,0,0,0.42)"
    line = rgba("#ffffff", 0.10)
    return f"""
    * {{ outline: none; }}
    QWidget#toolbar, QWidget#page, QScrollArea, QScrollArea > QWidget > QWidget, QWidget#side {{ background: transparent; }}
    QLabel {{ color: {t.text}; background: transparent; }}
    QLabel#muted {{ color: {t.muted}; }}
    QLabel#gold {{ color: {t.gold}; }}
    QLabel#green {{ color: {t.green}; }}
    QLabel#red {{ color: {t.red}; }}
    QLabel#accent {{ color: {t.accent}; }}
    QFrame#rowLine {{ background: transparent; border: none; border-top: 1px solid {line}; }}

    QLabel#tag {{ border-radius: 4px; padding: 0 7px; color: {t.muted}; background: {rgba('#ffffff', 0.06)};
                  border: 1px solid {rgba('#ffffff', 0.10)}; }}
    QLabel#tag[kind="ok"] {{ color: {t.green}; background: {rgba(t.green, 0.12)}; border-color: {rgba(t.green, 0.30)}; }}
    QLabel#tag[kind="warn"] {{ color: #f0b45e; background: rgba(240,180,94,0.12); border-color: rgba(240,180,94,0.30); }}
    QLabel#tag[kind="bad"] {{ color: {t.red}; background: {rgba(t.red, 0.12)}; border-color: {rgba(t.red, 0.30)}; }}
    QLabel#tag[kind="info"] {{ color: {t.accent}; background: {rgba(t.accent, 0.12)}; border-color: {rgba(t.accent, 0.30)}; }}

    QPushButton#tab {{ color: {t.muted}; background: transparent; border: none;
                       border-bottom: 2px solid {rgba('#ffffff', 0.12)}; padding: 0 20px; }}
    QPushButton#tab:hover {{ color: {t.text}; }}
    QPushButton#tab:checked {{ color: {t.accent}; border-bottom: 2px solid {t.accent}; }}

    QPushButton#seg {{ color: {t.muted}; background: {recess}; border: 1px solid {edge}; padding: 0 12px; }}
    QPushButton#seg[pos="first"] {{ border-top-left-radius: 6px; border-bottom-left-radius: 6px; }}
    QPushButton#seg[pos="mid"] {{ border-left: none; }}
    QPushButton#seg[pos="last"] {{ border-top-right-radius: 6px; border-bottom-right-radius: 6px; border-left: none; }}
    QPushButton#seg:hover {{ color: {t.text}; }}
    QPushButton#seg:checked {{ color: {t.accent}; background: qlineargradient(x1:0,y1:0,x2:0,y2:1, stop:0 {slab_hi}, stop:1 {slab}); }}

    QLineEdit, QSpinBox {{ color: {t.text}; background: {recess}; border: 1px solid {edge}; border-radius: 6px;
                           padding: 4px 9px; min-height: 20px; selection-background-color: {rgba(t.accent, 0.35)}; }}
    QLineEdit:focus, QSpinBox:focus {{ border-color: {rgba(t.accent, 0.8)}; }}
    QSpinBox::up-button, QSpinBox::down-button {{ width: 0; border: none; }}
    QComboBox {{ color: {t.text}; border: 1px solid {edge}; border-radius: 6px; padding: 4px 10px; min-height: 20px;
                 background: qlineargradient(x1:0,y1:0,x2:0,y2:1, stop:0 {slab_hi}, stop:1 {slab}); }}
    QComboBox:hover, QComboBox:on {{ border-color: {rgba(t.accent, 0.7)}; }}
    QComboBox::drop-down {{ border: none; width: 24px; }}
    QComboBox::down-arrow {{ image: url("{_arrow_svg(t.muted)}"); width: 10px; height: 6px; margin-right: 9px; }}
    QComboBox QAbstractItemView {{ color: {t.text}; background: {panel}; border: 1px solid {edge};
                                   selection-background-color: {slab_hi}; selection-color: {t.accent}; padding: 4px; }}

    QSlider::groove:horizontal {{ height: 5px; background: {recess}; border-radius: 2px; }}
    QSlider::sub-page:horizontal {{ background: {t.accent}; border-radius: 2px; }}
    QSlider::handle:horizontal {{ width: 13px; height: 13px; margin: -5px 0; border-radius: 7px;
                                  background: #f4f2ee; border: 1px solid {edge}; }}

    QScrollBar:vertical {{ background: transparent; width: 8px; margin: 3px 1px; }}
    QScrollBar::handle:vertical {{ background: {rgba('#ffffff', 0.14)}; border-radius: 3px; min-height: 30px; }}
    QScrollBar::handle:vertical:hover {{ background: {rgba('#ffffff', 0.24)}; }}
    QScrollBar::add-line, QScrollBar::sub-line, QScrollBar::add-page, QScrollBar::sub-page {{ height: 0; background: none; }}

    QTextEdit#log {{ color: {t.text}; background: transparent; border: none; selection-background-color: {rgba(t.accent, 0.3)}; }}
    QToolTip {{ color: {t.text}; background: {panel}; border: 1px solid {rgba(t.accent, 0.5)}; padding: 6px 9px; border-radius: 6px; }}
    QMenu {{ color: {t.text}; background: {panel}; border: 1px solid {edge}; padding: 4px; }}
    QMenu::item:selected {{ background: {slab_hi}; color: {t.accent}; }}
    """
