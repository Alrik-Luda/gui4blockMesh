# Ansicht

Hilfe zum Ansichtsbereich.

## window
title: Ansicht
tip: Das Netz in 3D: darauf zeigen, zum Wählen klicken, zum Bewegen der Ansicht ziehen

Die Ansicht zeigt das Netz in 3D. Zeigen Sie auf ein Element, um zu sehen, was es ist,
klicken Sie, um es zu wählen, und ziehen Sie, um die Ansicht oder, mit eingeschaltetem
Transformationswerkzeug, die Auswahl zu bewegen.

**Wählen.** Ein Klick wählt, was unter dem Zeiger ist, und ein Klick ins Leere lässt alles
los. Halten Sie beim Klicken Shift, um ein Element hinzuzufügen oder wieder herauszunehmen.
Ein Rechtsklick auf eine Kante öffnet ihr Menü: ihre Form, die Form an die passenden Kanten
geben, den [[help::edit_edge::WINDOW|Kanteneditor]], und Beziehungen und Sperren. Ein
Rechtsklick auf eine Fläche öffnet die Befehle der Fläche (Fläche bearbeiten, Flächen
extrudieren, Patch zuweisen) und darunter die Befehle des Blocks, zu dem sie gehört: Block
bearbeiten, Region zuweisen, die gespiegelten, linearen und polaren Kopien, Sperren,
Beziehungen und Löschen. Ein Blockbefehl wählt zuerst den Block. Mit dem Blockfilter (`4`)
öffnet ein Rechtsklick auf einen Block nur die Blockbefehle. Ein Rechtsklick auf die Achsen
in der Ecke der Ansicht wählt, welche Achse nach oben zeigt.

**Die Ansicht bewegen.** Mit der mitgelieferten Mausbelegung kreist Rechtsziehen um den
Punkt unter dem Zeiger, Mittelziehen schwenkt, und das Mausrad zoomt zum Zeiger hin; halten
Sie Shift, um Kreisen und Schwenken feiner zu machen und mit dem Mausrad entlang der Ansicht
zu fliegen. Die linke Taste gehört dem aktiven Werkzeug. Belegungen wie die von Blender und
ParaView lassen sich in den [[help::preferences::WINDOW|Einstellungen]] wählen.

**Kameras.** [[help::command::view::FIT]] passt die Auswahl ein,
[[help::command::view::FIT_ALL]] das ganze Netz, und [[help::command::view::HOME]] kehrt zur
Startansicht zurück. Die Standardansichten wie [[help::command::view::FRONT]] und
[[help::command::view::TOP]] sehen entlang der Achsen. [[help::command::view::QUAD]] zeigt
oben, vorne, rechts und 3D nebeneinander, wie eine technische Zeichnung; jeder Bereich hat
seine eigene Kamera, und die Seitenbereiche schwenken und zoomen nur.

**Was gezeichnet wird.** [[help::command::display::SKELETON]] zeigt Punkte und Linien,
[[help::command::display::SURFACE]] die äußeren Flächen in ihren Patch-Farben, und
[[help::command::display::XRAY]] alles durchscheinend. [[help::command::display::DIVISIONS]]
zeichnet die Zellen, die blockMesh auf den Blockflächen erzeugen wird, mit ihrer Gradierung,
als Raster. Der Ansichtswürfel oder die Ansichtskugel in der Ecke zeigt, in welche Richtung
Sie sehen; klicken Sie darauf, um von einer Seite, Kante oder Ecke aus zu sehen.

Wo mehrere Elemente genau übereinander liegen, markiert ein kleiner Ring den
[[help::glossary::STACK|Stapel]]; lassen Sie den Zeiger darauf ruhen, um eines zu wählen.
