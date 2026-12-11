"""
Fenêtre sans cadre Windows : le bandeau orné (TitleBar) sert de barre de titre.

- glisser le bandeau = déplacer (avec l'aimantation de Windows), double-clic = agrandir ;
- les bords (gauche, droite, bas, et le haut du bandeau) redimensionnent ;
- Windows 11 : coins arrondis et ombre natifs (DWM), comme une vraie fenêtre.
"""
from __future__ import annotations

import ctypes
import sys

from PySide6.QtCore import QEvent, QRectF, Qt
from PySide6.QtGui import QColor, QLinearGradient, QPainter, QPen
from PySide6.QtWidgets import QVBoxLayout, QWidget

from . import widgets as w
from .theme import Theme

BORDER = 5          # épaisseur de la poignée de redimensionnement (gauche, droite, bas)


def _win11_frame(hwnd: int) -> None:
    """Coins arrondis + ombre DWM pour une fenêtre sans cadre (sans effet hors Windows 11)."""
    if sys.platform != "win32" or not hwnd:
        return
    try:
        dwm = ctypes.windll.dwmapi
        pref = ctypes.c_int(2)                                            # DWMWCP_ROUND
        dwm.DwmSetWindowAttribute(ctypes.c_void_p(hwnd), 33, ctypes.byref(pref), 4)

        class MARGINS(ctypes.Structure):
            _fields_ = [("l", ctypes.c_int), ("r", ctypes.c_int), ("t", ctypes.c_int), ("b", ctypes.c_int)]
        dwm.DwmExtendFrameIntoClientArea(ctypes.c_void_p(hwnd), ctypes.byref(MARGINS(0, 0, 1, 0)))  # ombre
    except (AttributeError, OSError):
        pass


class FramelessWindow(QWidget):
    def __init__(self, title: str, key: str = ""):
        super().__init__(None, Qt.WindowType.FramelessWindowHint | Qt.WindowType.Window)
        self.setMouseTracking(True)
        self.setMinimumSize(720, 560)
        root = QVBoxLayout(self)
        root.setSpacing(0)
        root.setContentsMargins(0, 0, 0, 0)
        self.bar = w.TitleBar(title, key)              # bandeau : toute la largeur, bord à bord
        root.addWidget(self.bar)
        self._root = QVBoxLayout()                      # sous le bandeau : marge = poignées des bords
        self._root.setSpacing(0)
        root.addLayout(self._root, 1)
        self.content = QWidget()
        self.content.setMouseTracking(True)
        self._root.addWidget(self.content, 1)
        self.bar.min_btn.clicked.connect(self.showMinimized)
        self.bar.max_btn.clicked.connect(lambda: self.showNormal() if self.isMaximized() else self.showMaximized())
        self.bar.close_btn.clicked.connect(self.close)
        self.bar.pin_btn.toggled.connect(self._pin)
        self._apply_margins()

    # -- thème
    def set_theme(self, t: Theme):
        w.CURRENT["theme"] = t
        self.setStyleSheet(w.stylesheet(t))
        for child in self.findChildren(QWidget):
            child.update()
        self.update()

    # -- fenêtre
    def _pin(self, on: bool):
        self.setWindowFlag(Qt.WindowType.WindowStaysOnTopHint, on)
        self.show()

    def _apply_margins(self):
        m = 0 if self.isMaximized() else BORDER
        self._root.setContentsMargins(m, 0, m, m)

    def showEvent(self, e):
        super().showEvent(e)
        _win11_frame(int(self.winId()))

    def changeEvent(self, e):
        if e.type() == QEvent.Type.WindowStateChange:
            self._apply_margins()
            self.bar.set_maximized(self.isMaximized())
        super().changeEvent(e)

    def _edges(self, pos) -> Qt.Edge:
        if self.isMaximized():
            return Qt.Edge(0)
        e = Qt.Edge(0)
        x, y, wd, ht = pos.x(), pos.y(), self.width(), self.height()
        g = BORDER + 3                                  # coins un peu plus larges, plus faciles à attraper
        if x <= BORDER:
            e |= Qt.Edge.LeftEdge
        elif x >= wd - BORDER:
            e |= Qt.Edge.RightEdge
        if y >= ht - BORDER:
            e |= Qt.Edge.BottomEdge
            if x <= g * 3:
                e |= Qt.Edge.LeftEdge
            elif x >= wd - g * 3:
                e |= Qt.Edge.RightEdge
        return e

    def mouseMoveEvent(self, ev):
        e = self._edges(ev.position().toPoint())
        L, R, B = Qt.Edge.LeftEdge, Qt.Edge.RightEdge, Qt.Edge.BottomEdge
        if e in (L | B, R | B):
            self.setCursor(Qt.CursorShape.SizeBDiagCursor if e & L else Qt.CursorShape.SizeFDiagCursor)
        elif e in (L, R):
            self.setCursor(Qt.CursorShape.SizeHorCursor)
        elif e == B:
            self.setCursor(Qt.CursorShape.SizeVerCursor)
        else:
            self.unsetCursor()

    def mousePressEvent(self, ev):
        e = self._edges(ev.position().toPoint())
        if ev.button() == Qt.MouseButton.LeftButton and e and self.windowHandle():
            self.windowHandle().startSystemResize(e)

    def paintEvent(self, _):
        p = QPainter(self)
        p.fillRect(self.rect(), w.pal()["base"])
        p.setPen(QPen(QColor(0, 0, 0, 160), 1))                     # liseré de la fenêtre
        p.drawRect(QRectF(self.rect()).adjusted(0.5, 0.5, -0.5, -0.5))
