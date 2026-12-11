"""
Icônes pleines et trapues (esprit « jeu »), tracées en QPainterPath sur une grille de 24 × 24.
Une seule couleur : elles suivent le thème. Aucune image externe.
"""
from __future__ import annotations

import math
from functools import lru_cache

from PySide6.QtCore import QPointF, QRectF, Qt
from PySide6.QtGui import QColor, QPainter, QPainterPath, QPainterPathStroker, QPixmap, QPolygonF


def _stroke(path: QPainterPath, w: float) -> QPainterPath:
    s = QPainterPathStroker()
    s.setWidth(w)
    s.setCapStyle(Qt.PenCapStyle.RoundCap)
    s.setJoinStyle(Qt.PenJoinStyle.RoundJoin)
    return s.createStroke(path)


def _poly(*pts) -> QPainterPath:
    p = QPainterPath()
    p.addPolygon(QPolygonF([QPointF(x, y) for x, y in pts]))
    p.closeSubpath()
    return p


def _circle(x, y, r) -> QPainterPath:
    p = QPainterPath()
    p.addEllipse(QPointF(x, y), r, r)
    return p


def _rrect(x, y, w, h, r) -> QPainterPath:
    p = QPainterPath()
    p.addRoundedRect(QRectF(x, y, w, h), r, r)
    return p


def _line(*pts, w=2.6) -> QPainterPath:
    p = QPainterPath(QPointF(*pts[0]))
    for pt in pts[1:]:
        p.lineTo(QPointF(*pt))
    return _stroke(p, w)


def _build(name: str) -> QPainterPath:
    if name == "pin":                                   # repère de carte
        p = QPainterPath(QPointF(12, 22.5))
        p.cubicTo(7, 16, 4.5, 12.5, 4.5, 9.5)
        p.arcTo(QRectF(4.5, 2, 15, 15), 180, -180)
        p.cubicTo(19.5, 12.5, 17, 16, 12, 22.5)
        return p.subtracted(_circle(12, 9.5, 3))
    if name == "flag":
        return _rrect(4.5, 2.5, 2.6, 19, 1.2).united(_poly((7, 3.5), (19.5, 3.5), (16.5, 8.5), (19.5, 13.5), (7, 13.5)))
    if name == "eye":
        p = QPainterPath(QPointF(1.5, 12))
        p.quadTo(12, 1.5, 22.5, 12)
        p.quadTo(12, 22.5, 1.5, 12)
        return p.subtracted(_circle(12, 12, 4.6)).united(_circle(12, 12, 2.6))
    if name == "lock":
        return _rrect(4.5, 10.5, 15, 11.5, 2.5).united(
            _stroke(_arc(12, 10.5, 4.6, 0, 180), 2.8)).subtracted(_rrect(11, 14.5, 2, 4, 1))
    if name == "exit":
        door = _rrect(3.5, 3, 11, 18, 2).subtracted(_rrect(6, 5.5, 6, 13, 1))
        return door.united(_line((10, 12), (20.5, 12), w=2.8)).united(_line((17, 8.5), (20.5, 12), (17, 15.5), w=2.8))
    if name == "play":
        return _poly((7, 4), (20, 12), (7, 20))
    if name == "pause":
        return _rrect(5.5, 4, 4.5, 16, 1.5).united(_rrect(14, 4, 4.5, 16, 1.5))
    if name == "stop":
        return _rrect(5, 5, 14, 14, 3)
    if name == "tag":                                   # étiquette de prix
        p = _poly((3, 4.5), (11.5, 3), (21, 12.5), (12.5, 21), (3, 11.5))
        return p.subtracted(_circle(8, 8, 2))
    if name == "check":
        return _line((4.5, 12.5), (9.5, 17.5), (19.5, 6.5), w=3.4)
    if name == "cross":
        return _line((6, 6), (18, 18), w=3).united(_line((18, 6), (6, 18), w=3))
    if name == "warn":
        t = _poly((12, 2.5), (22.5, 20.5), (1.5, 20.5))
        return t.subtracted(_rrect(10.8, 8, 2.4, 7, 1.2)).subtracted(_circle(12, 17.5, 1.4))
    if name == "search":
        return _stroke(_circle(10, 10, 6), 2.8).united(_line((14.5, 14.5), (20.5, 20.5), w=3.4))
    if name == "gear":
        pts = []
        for i in range(16):
            a = math.pi * 2 * i / 16
            r = 10 if i % 2 == 0 else 7.6
            pts.append((12 + r * math.cos(a), 12 + r * math.sin(a)))
        return _poly(*pts).united(_circle(12, 12, 7.6)).subtracted(_circle(12, 12, 3.2))
    if name == "target":
        return (_stroke(_circle(12, 12, 8.5), 2.4).united(_circle(12, 12, 3.4))
                .united(_line((12, 1), (12, 5))).united(_line((12, 19), (12, 23)))
                .united(_line((1, 12), (5, 12))).united(_line((19, 12), (23, 12))))
    if name == "refresh":
        return _stroke(_arc(12, 12, 7.5, 40, 280), 2.8).united(_poly((15.5, 2.5), (21.5, 6.5), (15, 10)))
    if name == "dots":
        return _circle(12, 5, 2).united(_circle(12, 12, 2)).united(_circle(12, 19, 2))
    if name == "chevron":
        return _line((6, 9.5), (12, 15.5), (18, 9.5), w=2.6)
    if name == "bolt":                                  # calibration automatique
        return _poly((13.5, 1.5), (4.5, 13.5), (11, 13.5), (9.5, 22.5), (19.5, 9.5), (13, 9.5), (15, 1.5))
    if name == "keyboard":
        body = _rrect(1.5, 6, 21, 12.5, 2.5)
        for y in (8.5, 11.5):
            for x in range(4, 20, 3):
                body = body.subtracted(_rrect(x, y, 2, 2, 0.4))
        return body.subtracted(_rrect(7, 14.5, 10, 2, 0.6))
    if name == "list":
        p = QPainterPath()
        for y in (6, 12, 18):
            p = p.united(_circle(4.5, y, 1.8)).united(_line((9, y), (20.5, y), w=2.8))
        return p
    if name == "clock":
        return _stroke(_circle(12, 12, 8.5), 2.6).united(_line((12, 7), (12, 12), (15.5, 14.5), w=2.4))
    if name == "chat":
        p = _rrect(2.5, 3.5, 19, 13.5, 4).united(_poly((6, 15), (6, 21.5), (12, 16)))
        return p
    if name == "coin":
        return _circle(12, 12, 9.5).subtracted(_stroke(_circle(12, 12, 5.5), 1.8))
    if name == "scroll":                                # visite guidée
        p = _rrect(5, 3.5, 14, 17, 2).subtracted(_rrect(7.5, 7, 9, 1.8, 0.8)) \
            .subtracted(_rrect(7.5, 10.5, 9, 1.8, 0.8)).subtracted(_rrect(7.5, 14, 6, 1.8, 0.8))
        return p.united(_rrect(3, 2, 18, 3.2, 1.6)).united(_rrect(3, 19, 18, 3.2, 1.6))
    if name == "help":
        p = QPainterPath(QPointF(8, 8.5))
        p.cubicTo(8, 3, 16.5, 3, 16.5, 8)
        p.cubicTo(16.5, 11.5, 12, 11.5, 12, 15)
        return _stroke(p, 3.2).united(_circle(12, 20, 2))
    if name == "panel":                                 # panneau latéral
        return _rrect(2.5, 4, 19, 16, 2.5).subtracted(_rrect(4.8, 6.3, 8.5, 11.4, 1)).subtracted(_rrect(14.8, 6.3, 4.4, 11.4, 1)) \
            .united(_rrect(14.8, 6.3, 4.4, 11.4, 1))
    if name == "copy":
        return _stroke(_rrect(8, 8, 12, 13, 2), 2.4).united(_stroke(_rrect(4, 3.5, 12, 13, 2), 2.4).subtracted(_rrect(8, 8, 12, 13, 2)))
    if name == "trash":
        return _rrect(5.5, 7.5, 13, 14.5, 2).subtracted(_rrect(8.5, 10, 1.8, 9.5, 0.8)) \
            .subtracted(_rrect(13.7, 10, 1.8, 9.5, 0.8)).united(_rrect(3.5, 4, 17, 2.6, 1.2)).united(_rrect(9, 2, 6, 3, 1.2))
    if name in ("down", "right", "up"):
        p = _line((12, 3.5), (12, 18), w=3).united(_poly((5.5, 13.5), (18.5, 13.5), (12, 21)))
        ang = {"down": 0, "right": -90, "up": 180}[name]
        from PySide6.QtGui import QTransform
        return QTransform().translate(12, 12).rotate(ang).translate(-12, -12).map(p)
    return _circle(12, 12, 3)


def _arc(cx, cy, r, start, span) -> QPainterPath:
    p = QPainterPath()
    rect = QRectF(cx - r, cy - r, 2 * r, 2 * r)
    p.arcMoveTo(rect, start)
    p.arcTo(rect, start, span)
    return p


@lru_cache(maxsize=None)
def path(name: str) -> QPainterPath:
    return _build(name)


def paint(p: QPainter, rect: QRectF, name: str, color) -> None:
    """Dessine l'icône dans `rect` (carré) avec la couleur donnée."""
    s = rect.width() / 24.0
    p.save()
    p.setRenderHint(QPainter.RenderHint.Antialiasing)
    p.translate(rect.topLeft())
    p.scale(s, s)
    p.setPen(Qt.PenStyle.NoPen)
    p.setBrush(QColor(color))
    p.drawPath(path(name))
    p.restore()


def pixmap(name: str, color, size: int = 16, ratio: float = 2.0) -> QPixmap:
    pm = QPixmap(int(size * ratio), int(size * ratio))
    pm.fill(Qt.GlobalColor.transparent)
    p = QPainter(pm)
    paint(p, QRectF(0, 0, size * ratio, size * ratio), name, color)
    p.end()
    pm.setDevicePixelRatio(ratio)
    return pm
