# Werkzeugdialog

Tipps, Hinweise und Dokumentation des Werkzeugdialogs.

## snap_to_geometry
tip: Auf einen Eckpunkt, sonst eine Kante, sonst die Fläche einer Geometrieoberfläche unter dem Zeiger. Punkte des Modells gehen vor.

## apply_typed
tip: Wendet die oben eingegebenen Werte an: ein Verschieben oder Skalieren als ein Schritt, eine Drehung um jede eingegebene Achse nacheinander

## pivot_to_origin
tip: Setzt den Bezugspunkt in den Ursprung (0, 0, 0), sodass die Auswahl um ihn dreht und skaliert. Nur der Bezugspunkt bewegt sich.

## window
title: Werkzeugdialog
tip: Die genaue Verschiebung, Drehung oder Skalierung des Transformationswerkzeugs eingeben

Der Werkzeugdialog nimmt eingegebene Werte für die Transformationswerkzeuge: im Abschnitt
Werkzeug der [[help::side_panel::WINDOW|Seitenleiste]], oder unter der Legende über der
Ansicht, solange die Leiste verborgen ist. Gehen Sie mit
[[help::command::transform::DIALOG]] hinein.

**Verschieben**, und jedes Werkzeug, während der Bezugspunkt bearbeitet wird: x, y und z in
den Einheiten des Dictionarys, entweder als Versatz (Δ) oder als absolute Position; während
der Bezugspunkt bearbeitet wird, setzt In den Ursprung verschieben ihn auf (0, 0, 0).
**Drehen:** ein Winkel in Grad um x, y und z durch den Bezugspunkt, jeder für sich
angewendet; ein positiver Winkel dreht gegen den Uhrzeigersinn, wenn man die Achse
hinabsieht. **Skalieren:** ein Faktor für x, y und z.

Die Felder kommen nacheinander, und mit Tab in ein Feld zu gehen wählt seinen Wert aus,
sodass Sie den neuen direkt darüber tippen können; ein Feld abzuschließen wendet es an (oder,
mit ausgeschalteter Einstellung Eingegebene Werkzeugwerte: sofort anwenden, behält es bis
Anwenden, der nächsten Station für Tab nach dem letzten Feld; Enter wendet sie auch an,
[[help::command::tool::SELECT]] verwirft sie). [[help::command::tool::SELECT]] verlässt ein Feld, ohne es
anzuwenden. Die Felder nehmen auch [[help::variables::WINDOW|Variablen und Ausdrücke]]. Beim Ziehen zeigen die Felder, was das Ziehen tut. Halten Sie beim Ziehen
Ctrl, um beim Verschieben auf Punkte, das Raster oder Geometrieoberflächen zu fangen, beim
Drehen auf Schritte von 15° und beim Skalieren auf Schritte von 0.1.

## local_coordinates
tip: Entlang der eigenen Achsen der gewählten Fläche, Ebene oder Kante arbeiten statt der Weltachsen (L)
