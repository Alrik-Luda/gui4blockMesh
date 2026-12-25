# Auswahlbefehle

## filter_auto
tip: Wählen, was dem Zeiger am nächsten liegt: Punkt, Kante, Fläche oder Block

Setzt den Auswahlfilter auf Auto: Ein Klick findet einen Punkt, sonst eine Kante, sonst eine
Fläche unter dem Zeiger, und die gefundene Art wird die aktive Art. Blöcke werden nur mit
[[help::command::selection::FILTER_BLOCKS]] gefunden. Shift mit einem Klick findet nur die
aktive Art, sodass ein Shift-Klick, der einen Punkt verfehlt und eine Kante trifft, nichts
tut.

## filter_points
tip: Nur Punkte wählen

Setzt den Auswahlfilter auf Punkte: Zeigen und Klicken finden nur
[[help::glossary::POINT|Punkte]], und die anderen Elemente werden abgeblendet. Den Filter zu
ändern ändert weder, was ausgewählt, noch was mitgewählt ist.

## filter_lines
tip: Nur Kanten wählen

Setzt den Auswahlfilter auf Kanten: Zeigen und Klicken finden nur
[[help::glossary::EDGE|Kanten]], und die anderen Elemente werden abgeblendet.

## filter_faces
tip: Nur Flächen wählen

Setzt den Auswahlfilter auf Flächen: Zeigen und Klicken finden nur
[[help::glossary::FACE|Flächen]], und die anderen Elemente werden abgeblendet.

## filter_blocks
tip: Nur Blöcke wählen

Setzt den Auswahlfilter auf Blöcke: Zeigen und Klicken finden nur
[[help::glossary::BLOCK|Blöcke]], und die anderen Elemente werden abgeblendet. Auto findet nie
Blöcke, also ist dieser Filter der Weg, sie zu wählen.

## all
tip: Jedes Element der aktuellen Art wählen

Wählt jedes Element der aktuellen Art: jeden Punkt, jede Kante, Fläche oder jeden Block, wie
der Filter oder die aktive Art sagt. Was sonst gewählt war, bleibt gewählt. Bei Punkten
folgen die Kanten, Flächen und Blöcke als [[help::glossary::IMPLIED_ELEMENT|mitgewählte]]
Elemente, und eine Transformation verschiebt das ganze Netz.

## none
tip: Nichts auswählen

Leert die Auswahl.

## invert
tip: Die nicht ausgewählten Elemente der aktuellen Art wählen und den Rest loslassen

Wählt die Elemente der aktuellen Art, die weder gewählt noch mitgewählt sind, und lässt
alles andere los, sodass nichts die alte Auswahl wieder mitwählt.

## make_explicit
tip: Die mitgewählten Elemente der aktuellen Art zu gewählten machen

Macht die [[help::glossary::IMPLIED_ELEMENT|mitgewählten]] Elemente der aktuellen Art zu
gewählten. Werkzeuge, die mit einer Art arbeiten, etwa Patch zuweisen oder Extrudieren,
verwenden nur gewählte Elemente; so übergibt man ihnen Flächen oder Blöcke, die durch ihre
Punkte mitgewählt waren.
