# Darstellungsbefehle

## skeleton
tip: Das Netz nur als Punkte und Linien zeichnen

Zeichnet das Netz nur als Punkte und Linien, ohne Flächen. Alles ist zu sehen und zu wählen.

## surface
tip: Die äußeren Flächen des Netzes als feste Oberflächen zeichnen

Zeichnet die äußeren Flächen des Netzes als feste Oberflächen in den Farben ihrer Patches
oder Regionen. Linien und Punkte hinter den Flächen sind verborgen.

## xray
tip: Die Flächen durchscheinend zeichnen, sodass Blöcke im Inneren zu sehen und zu wählen sind

Zeichnet die Flächen durchscheinend, sodass Blöcke im Inneren des Netzes zu sehen und zu
wählen sind, und jede Linie und jeder Punkt wird gezeichnet.
[[help::command::display::INTERNAL_FACES]] fügt die Flächen zwischen Blöcken hinzu.

## internal_faces
tip: Die Flächen zwischen Blöcken im Röntgenmodus zeigen oder verbergen

Zeigt oder verbirgt die Flächen zwischen Blöcken im Röntgenmodus. In den anderen Modi sind
sie verborgen.

## origin
tip: Die Marke am Weltursprung zeigen oder verbergen

Zeigt oder verbirgt einen kleinen Ring am Weltursprung, (0 0 0), zur Orientierung in der
Ansicht. Er wird unter dem Modell gezeichnet, sodass das Modell ihn verdeckt.

## world_axes
tip: Die blassen Weltachsen durch den Ursprung zeigen oder verbergen

Zeigt oder verbirgt drei blasse Linien durch den Weltursprung entlang X (rot), Y (grün) und
Z (blau), zur Orientierung in der Ansicht. Sie werden unter dem Modell gezeichnet und reichen
bis an die Ränder der Ansicht.

## divisions
tip: Die Zellunterteilungen auf den Blockflächen zeigen oder verbergen

Zeigt oder verbirgt die Zellunterteilungen: auf jeder Blockfläche das Raster der Zellen, die
blockMesh erzeugen wird, aus den [[help::glossary::CELL_COUNT|Zellanzahlen]] und der
[[help::glossary::GRADING|Gradierung]] des Blocks. Die Punkte entlang jeder Kante werden so
gesetzt, wie blockMesh sie setzt. Die Zellen im Inneren eines Blocks werden nicht gezeichnet,
und auf einer Fläche mit mehr als einer Million Zellen nur jede zweite, dritte oder weitere
Linie.

## colour_by_region
tip: Die äußeren Flächen nach Region statt nach Patch färben, oder zurück

Färbt die äußeren Flächen nach der [[help::glossary::CELL_ZONE|Region]] ihres Blocks statt
nach ihrem Patch, und die Legende führt die Regionen auf. Erneut verwendet, kehrt es zu den
Patch-Farben zurück.

## relation_marks
tip: Die Marken der Beziehungen und Sperren zeigen oder verbergen

Zeigt oder verbirgt die kleinen Abzeichen, die [[help::glossary::RELATION|Beziehungen]] und
[[help::glossary::LOCK|Sperren]] an den Kanten markieren.

## geometry
tip: Die Geometrieoberflächen zeigen oder verbergen

Zeigt oder verbirgt die [[help::glossary::GEOMETRY|Geometrie]]-Oberflächen des
Dictionarys. Welche Oberflächen gezeigt werden, wird im
[[help::geometry::WINDOW|Geometriefenster]] gewählt.

## geometry_window
tip: Das Geometriefenster öffnen oder schließen: die Oberflächen, jede gezeigt oder verborgen

Öffnet oder schließt das [[help::geometry::WINDOW|Geometriefenster]], das die Oberflächen
der [[help::glossary::GEOMETRY|Geometrie]] des Dictionarys aufführt und jede zeigt oder
verbirgt.
