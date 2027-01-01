# Dialog Extrudieren

Tipps und Dokumentation des Dialogs Extrudieren.

## depth
tip: Wie weit die neuen Blöcke aus den Flächen reichen; eine neue Tiefe verschiebt ihre äußeren Flächen

## cells_along
tip: Zellen der neuen Blöcke entlang der Extrusion; jeder Block, der diese Richtung teilt, folgt

## window
title: Extrudieren
tip: Die Tiefe der gerade extrudierten Blöcke und ihre Zellen entlang dieser

Nach [[help::command::create::EXTRUDE]] zeigt der Dialog des Schritts die Tiefe der neuen
[[help::glossary::BLOCK|Blöcke]] und ihre [[help::glossary::CELL_COUNT|Zellen]] entlang der
Extrusion. Er öffnet sich wieder mit einem Klick auf den Schritt im
[[help::step_tree::WINDOW|Schrittbaum]]. Ein Wert gilt, sobald Sie sein Feld verlassen, als
Änderung des Schritts: Eine neue Tiefe verschiebt die äußeren Flächen entlang der Extrusion,
eine neue Anzahl geht durch jeden Block, der diese Richtung teilt, und alle späteren Schritte
folgen. Die neuen äußeren Flächen sind gewählt, sodass ein Transformationswerkzeug sie
ebenfalls verschieben kann.
