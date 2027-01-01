# Werkzeugdialog

Tipps, Hinweise und Dokumentation des Werkzeugdialogs.

## snap_to_geometry
tip: Auf einen Eckpunkt, sonst eine Kante, sonst die Fläche einer Geometrieoberfläche unter dem Zeiger. Punkte des Modells gehen vor.

## pivot_to_origin
tip: Setzt den Bezugspunkt in den Ursprung (0, 0, 0), sodass die Auswahl um ihn dreht und skaliert. Nur der Bezugspunkt bewegt sich.

## window
title: Werkzeugdialog
tip: Die genaue Verschiebung, Drehung oder Skalierung des Transformationswerkzeugs eingeben

Der Werkzeugdialog nimmt eingegebene Werte für die Transformationswerkzeuge: im Abschnitt
Werkzeug der [[help::side_panel::WINDOW|Seitenleiste]], oder unter der Legende über der
Ansicht, solange die Leiste verborgen ist. Gehen Sie mit
[[help::command::transform::DIALOG]] hinein.

Er zeigt die Summe des Schritts, mit dem das Werkzeug weitermacht, nicht die nächste
Bewegung. **Verschieben:** entlang x, y und z in den Einheiten des Dictionarys, jeweils als
Versatz oder als der Ort, an den es geht. **Drehen:** ein Winkel in Grad um eine Achse durch
den Bezugspunkt; ein positiver Winkel dreht gegen den Uhrzeigersinn, wenn man die Achse
hinabsieht. **Skalieren:** ein Faktor für x, y und z. Während der Bezugspunkt bearbeitet
wird, setzen die Felder ihn, um einen Versatz (Δ) oder an eine absolute Position, und In den
Ursprung verschieben setzt ihn auf (0, 0, 0).

Die Felder kommen nacheinander, und mit Tab in ein Feld zu gehen wählt seinen Wert aus,
sodass Sie den neuen direkt darüber tippen können; ein Feld abzuschließen wendet es an.
[[help::command::tool::SELECT]] verlässt ein Feld, ohne es anzuwenden. Die Felder nehmen auch [[help::variables::WINDOW|Variablen und Ausdrücke]]. Beim Ziehen zeigen die Felder, was das Ziehen tut. Halten Sie beim Ziehen
Ctrl, um beim Verschieben auf Punkte, das Raster oder Geometrieoberflächen zu fangen, beim
Drehen auf Schritte von 15° und beim Skalieren auf Schritte von 0.1.

## local_coordinates
tip: Entlang der eigenen Achsen der gewählten Fläche, Ebene oder Kante arbeiten statt der Weltachsen (L)
