# Transformationsbefehle

## move
tip: Die Auswahl verschieben, oder zum Auswahlwerkzeug zurückkehren
needs: Eine Auswahl. Punkte, die auf Geometrie projiziert sind, bleiben, wo sie sind. Der
  Schritt geht mit dem weiter, was von der Auswahl übrig ist, und mit allen Teilen von zuvor
  Zerteiltem. Liegt sein Drehpunkt auf einem Punkt, braucht er diesen.

Startet das Verschiebewerkzeug, oder kehrt zum Auswahlwerkzeug zurück. Ziehen Sie irgendwo in
der Ansicht, um die ausgewählten [[help::glossary::POINT|Punkte]] in der Ebene durch den
Bezugspunkt zu verschieben, die der Ansicht zugewandt ist, oder ziehen Sie einen Griff des
Gizmos, um entlang seiner Achse oder Ebene zu verschieben; das Werkzeug verschiebt Punkte nie
in die Tiefe, wo Sie es nicht sehen. Halten Sie Ctrl, um auf Punkte, das Raster oder
Geometrieoberflächen zu fangen. Geben Sie genaue Werte im
[[help::tool_dialog::WINDOW|Werkzeugdialog]] ein.

Loslassen macht die Verschiebung zu einem einzelnen Schritt zum Rückgängigmachen;
[[help::command::tool::SELECT]] während des Ziehens nimmt sie zurück. Jede Bearbeitung
erhält die [[help::glossary::RELATION|Beziehungen]] und [[help::glossary::LOCK|Sperren]], und
auf Geometrie projizierte Punkte bleiben, wo sie sind.

## rotate
tip: Die Auswahl drehen, oder zum Auswahlwerkzeug zurückkehren
needs: Wie [[help::command::transform::MOVE]].

Startet das Drehwerkzeug, oder kehrt zum Auswahlwerkzeug zurück. Ein Ziehen dreht die Auswahl
um den Bezugspunkt um den Winkel, um den sich der Zeiger um ihn dreht, wie in Blender; ein
Griff des Gizmos oder eine Achssperre dreht sie um eine Achse. Halten Sie Ctrl für Schritte
von 15°. Geben Sie genaue Winkel im [[help::tool_dialog::WINDOW|Werkzeugdialog]] ein.

## scale
tip: Die Auswahl skalieren, oder zum Auswahlwerkzeug zurückkehren
needs: Wie [[help::command::transform::MOVE]]. Referenzebenen und Referenzachsen allein
  haben keine Größe zum Skalieren.

Startet das Skalierwerkzeug, oder kehrt zum Auswahlwerkzeug zurück. Ein Ziehen skaliert die
Auswahl um den Bezugspunkt um so viel, wie sich der Abstand des Zeigers von ihm ändert; ein
Griff des Gizmos oder eine Achssperre skaliert nur entlang einer Achse. Halten Sie Ctrl für
Schritte von 0.1. Geben Sie genaue Faktoren im [[help::tool_dialog::WINDOW|Werkzeugdialog]]
ein.

## lock_x
tip: Die Transformation auf die X-Achse sperren, oder freigeben

Solange ein Transformationswerkzeug an ist, beschränkt es dieses auf die X-Achse:
verschieben entlang X, drehen um X, skalieren entlang X. Erneut verwendet, gibt es die
Transformation frei. Die anderen Achs- und Ebenensperren wirken ebenso.

## lock_y
tip: Die Transformation auf die Y-Achse sperren, oder freigeben

Solange ein Transformationswerkzeug an ist, beschränkt es dieses auf die Y-Achse:
verschieben entlang Y, drehen um Y, skalieren entlang Y. Erneut verwendet, gibt es die
Transformation frei.

## lock_z
tip: Die Transformation auf die Z-Achse sperren, oder freigeben

Solange ein Transformationswerkzeug an ist, beschränkt es dieses auf die Z-Achse:
verschieben entlang Z, drehen um Z, skalieren entlang Z. Erneut verwendet, gibt es die
Transformation frei.

## lock_yz
tip: Die Transformation auf die YZ-Ebene sperren, oder freigeben

Solange ein Transformationswerkzeug an ist, beschränkt es dieses auf die YZ-Ebene und lässt
X unberührt. Erneut verwendet, gibt es die Transformation frei.

## lock_xz
tip: Die Transformation auf die XZ-Ebene sperren, oder freigeben

Solange ein Transformationswerkzeug an ist, beschränkt es dieses auf die XZ-Ebene und lässt
Y unberührt. Erneut verwendet, gibt es die Transformation frei.

## lock_xy
tip: Die Transformation auf die XY-Ebene sperren, oder freigeben

Solange ein Transformationswerkzeug an ist, beschränkt es dieses auf die XY-Ebene und lässt
Z unberührt. Erneut verwendet, gibt es die Transformation frei.

## local_coordinates
tip: Entlang der eigenen Achsen der gewählten Fläche, Ebene oder Kante verschieben, drehen und skalieren (L)

Schaltet die Transformationswerkzeuge zwischen Weltkoordinaten und einem lokalen System um,
das die Auswahl vorgibt: bei einer Fläche die Hochachse (Y, oder Z bei Z oben) entlang ihrer
Normalen und x entlang ihrer ersten Seite, mit dem Bezugspunkt in der Mitte der Fläche; bei
einer Referenzebene die Hochachse entlang ihrer Normalen; bei einer Kante oder Referenzachse
die Hochachse entlang dieser. Das Gizmo zeigt die lokalen Achsen, die Achs- und
Ebenensperren (X, Y, Z und Shift damit) und das Fangen auf das Raster entlang einer Sperre
wirken entlang ihnen, und die Δ-Verschiebungen, Winkel und Skalierungsfaktoren des
Werkzeugdialogs sind lokal; absolute Positionen bleiben Weltpositionen. Punkte allein geben
kein System vor, also bleiben die Werkzeuge für sie in Weltkoordinaten. Die Wahl bleibt, wenn
die Werkzeuge verlassen werden.

## edit_pivot
tip: Den Bezugspunkt statt der Auswahl verschieben, oder zurück

Schaltet zwischen dem Verschieben der Auswahl und dem Verschieben des Bezugspunkts um. Der
Bezugspunkt ist, worum Drehen und Skalieren drehen und wachsen: die Mitte der Auswahl, außer
Sie haben ihn verschoben. Während der Bezugspunkt bearbeitet wird, verschiebt jedes
Transformationswerkzeug ihn statt der Auswahl. Ein verschobener Bezugspunkt bleibt, bis sich
die Auswahl ändert oder die Transformationswerkzeuge verlassen werden.

## dialog
tip: In den Dialog des Werkzeugs an sein erstes Feld gehen, oder hinaus

Geht in den [[help::tool_dialog::WINDOW|Werkzeugdialog]] des Transformationswerkzeugs an sein
erstes Feld, oder wieder hinaus, um eine genaue Verschiebung, einen Winkel oder einen Faktor
einzugeben.
