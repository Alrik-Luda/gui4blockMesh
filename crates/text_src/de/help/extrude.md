# Dialog Extrudieren

Tipps und Dokumentation des Dialogs Extrudieren.

## depth
tip: Wie weit die neuen Blöcke aus den Flächen reichen; eine neue Tiefe verschiebt ihre äußeren Flächen

## cells_along
tip: Zellen der neuen Blöcke entlang der Extrusion; jeder Block, der diese Richtung teilt, folgt

## window
title: Extrudieren
tip: Die Tiefe der gerade extrudierten Blöcke und ihre Zellen entlang dieser

Direkt nach [[help::command::create::EXTRUDE]] zeigt der Dialog Extrudieren die Tiefe der
neuen [[help::glossary::BLOCK|Blöcke]] und ihre [[help::glossary::CELL_COUNT|Zellen]] entlang
der Extrusion. Ein Wert gilt, sobald Sie sein Feld verlassen (oder ein Ziehen loslassen),
jeder als eigener Schritt zum Rückgängigmachen: Eine neue Tiefe verschiebt die äußeren
Flächen entlang der Extrusion, eine neue Anzahl geht durch jeden Block, der diese Richtung
teilt. Der Dialog bleibt, solange die neuen äußeren Flächen gewählt sind, sodass ein
Transformationswerkzeug sie ebenfalls verschieben kann, und schließt sich, wenn Sie etwas
anderes wählen, wenn ein Rückgängig die Extrusion zurücknimmt, oder mit seiner
Schließen-Schaltfläche.
