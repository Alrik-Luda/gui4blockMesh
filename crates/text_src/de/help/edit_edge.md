# Kanteneditor

Tipps, Hinweise und Dokumentation des Kanteneditors.

## arrow
title: Gradierungspfeil (in der Ansicht)
tip: Der Pfeil auf der Kante zeigt, in welche Richtung die Gradierung läuft
hint: Die Gradierung läuft vom Ende zur Spitze: Ein Expansionsverhältnis über 1 lässt die Zellen zur Spitze hin wachsen.

## flip
title: Umkehren (die Gradierung)
tip: Die Gradierung umdrehen: Sie läuft vom anderen Ende
hint: Ein Verhältnis von 4 vom anderen Ende ist dasselbe wie 0.25 von diesem.

## edit_block
tip: Die Zellanzahl gehört zur Richtung des Blocks
hint: Wählt einen Block dieser Kante, sodass der Blockeditor ihn zeigt; dort wird die Anzahl seiner Richtung für alle Blöcke entlang von ihr gesetzt.

## window
title: Kanteneditor
tip: Form und Gradierung der gewählten Kante, im Abschnitt Element

Der Kanteneditor im Abschnitt Element der [[help::side_panel::WINDOW|Seitenleiste]] zeigt die
gewählte [[help::glossary::EDGE|Kante]], sobald eine Kante gewählt ist: ihre Form und, wenn
sie zu einem Block gehört, ihre [[help::glossary::GRADING|Gradierung]].
[[help::command::mesh::EDIT_EDGE]] und [[help::command::mesh::EDIT_ELEMENT]] wählen die
ausgewählte Kante und bringen den Abschnitt in Sicht.

**Form:** gerade, Bogen, Spline, Polylinie, B-Spline, oder auf
[[help::glossary::GEOMETRY|Geometrie]] projiziert. Ein Bogen wird durch einen Punkt auf ihm
oder durch seinen Winkel und seine Achse angegeben; Sie können auch seinen Radius eingeben
oder ihn auf die andere Seite umkehren. Splines, Polylinien und B-Splines werden durch
Punkte entlang ihnen angegeben: hinzufügen, entfernen oder gleichmäßig verteilen. Hat die
Kante passende Kanten in ihrer Blockrichtung, bietet ein Kontrollkästchen an, ihnen dieselbe
Form zu geben.

**Gradierung:** dieselbe Zeile wie eine Richtung im Blockeditor, mit einem Verhältnis oder
Segmenten und den Vorlagen, die zu einer Wand hin verfeinern. Der Pfeil auf der Kante zeigt,
in welche Richtung die Gradierung läuft, und Umkehren dreht sie um. Die Zellanzahl wird nur
gezeigt: Sie gehört zur [[help::glossary::BLOCK_DIRECTION|Blockrichtung]], ändern Sie sie
also im Blockeditor.

Änderungen warten bis Anwenden, das mit Abbrechen erscheint, sobald sich etwas geändert hat.
Anwenden setzt die Form auf die Kante und die Gradierung in jeden Block, der sie verwendet,
umgekehrt, wo ein Block die Kante andersherum durchläuft, als einzelnen Schritt zum
Rückgängigmachen. Ein Block, dessen vier Kanten in einer Richtung sich dann unterscheiden,
wird mit [[help::glossary::SIMPLE_EDGE_GRADING|edgeGrading]] geschrieben.

Eine Kante, die zu keinem Block gehört, hat eine Form, aber keine Gradierung.
