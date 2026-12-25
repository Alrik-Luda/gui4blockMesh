# Blockeditor

Tipps, Hinweise und Dokumentation des Blockeditors.

## ratio
tip: Expansionsverhältnis: die letzte Zelle über der ersten. Eine negative Zahl gilt als Kehrwert: -2 ergibt 0.5
hint: Das Verhältnis gilt für die ganze Kante, nicht von einer Zelle zur nächsten: Bei 20 Zellen macht ein Verhältnis von 10 jede Zelle etwa 13 % länger als die vorige. Die Zeile unter der Reihe zeigt die erste und letzte Zellgröße.

## cells_belong_to_direction
title: Zellanzahl einer Kante (nur angezeigt)
tip: Die Zellanzahl gehört zur Richtung des Blocks: im Blockeditor setzen

## edge_by_edge
tip: Die vier Kanten sind verschieden gradiert; bleibt so, außer Sie wählen ein Verhältnis oder Segmente, oder schalten die Kantengradierung ein

## segment_length
tip: Anteil an der Länge (blockMesh skaliert die Anteile auf die Summe 1)
hint: Anteile von 1, 2 und 1 ergeben ein Viertel, eine Hälfte und ein Viertel der Länge, dasselbe wie 0.25, 0.5 und 0.25.

## segment_cells
tip: Anteil an den Zellen (skaliert wie die Längen, dann gerundet)
hint: Anteile von 1, 3 und 1 bei 50 Zellen ergeben 10, 30 und 10 Zellen. Das Segment mit dem größten Anteil nimmt, was die Rundung übrig lässt.

## segment_no_cells
tip: blockMesh kann ein Segment ohne Zellen nicht setzen: Geben Sie ihm einen größeren Zellanteil oder mehr Zellen
hint: Mit weniger Zellen als Segmenten übergeht blockMesh die Segmente und verteilt die Zellen gleichmäßig.

## segment_remove
title: 🗑 (ein Segment)
tip: Dieses Segment entfernen

## segment_add
tip: Ein Segment nach dem letzten hinzufügen, wie dieses

## preset_start
tip: Kleine Zellen am Anfang, wachsend in einen gleichmäßigen Kern
hint: Geben Sie links die erste Zellgröße ein, bevor Sie klicken. Der Anfang ist das Ende am Punkt 0 des Blocks. Die Hälfte der Zellen wächst von der ersten Zellgröße bis zur Größe des Kerns, sodass der Übergang in den Kern glatt ist.

## preset_both
tip: Kleine Zellen an beiden Enden, ein gleichmäßiger Kern dazwischen
hint: Geben Sie links die erste Zellgröße ein, bevor Sie klicken. Jedes Ende bekommt 30 % der Zellen, wachsend von der ersten Zellgröße bis zur Größe des Kerns, sodass der Übergang in den Kern glatt ist.

## preset_end
tip: Kleine Zellen am Ende, wachsend aus einem gleichmäßigen Kern
hint: Geben Sie links die erste Zellgröße ein, bevor Sie klicken. Das Ende ist das vom Punkt 0 des Blocks abgewandte. Die Hälfte der Zellen wächst von der ersten Zellgröße bis zur Größe des Kerns, sodass der Übergang in den Kern glatt ist.

## region
tip: Die Region des Blocks, als seine Zellzone geschrieben; leer für keine
hint: Blöcke mit demselben Regionsnamen landen in einer Zellzone. Der Name muss ein einzelnes Wort sein.

## region_pick
title: Regionsliste
tip: Eine vorhandene Region wählen

## edge_grading
tip: Jede der vier Kanten einer Richtung für sich gradieren (edgeGrading); jede Kante geht auf die Blöcke über, die sie teilen
hint: Jede Richtung zeigt dann ihre vier Kanten, nach ihren Punkten benannt, jede mit eigener Zeile. Die Zellanzahl bleibt bei der Richtung.

## steep_grading
tip: Benachbarte Zellen unterscheiden sich in der Größe um mehr als {factor}: mehr Zellen oder kleinere Verhältnisse glätten es
hint: Zellen, die ihre Größe von einer zur nächsten schnell ändern, kosten in den meisten Lösern Genauigkeit. Die Prüfungen melden es als Hinweis.

## window
title: Blockeditor
tip: Zellanzahlen und Gradierung des gewählten Blocks, im Abschnitt Element

Der Blockeditor im Abschnitt Element der [[help::side_panel::WINDOW|Seitenleiste]] legt fest,
wie ein gewählter [[help::glossary::BLOCK|Block]] in Zellen geteilt wird: die
[[help::glossary::CELL_COUNT|Zellanzahl]] und die [[help::glossary::GRADING|Gradierung]] in
jeder seiner drei [[help::glossary::BLOCK_DIRECTION|Richtungen]], x1, x2 und x3. Er erscheint,
sobald ein Block gewählt ist; [[help::command::create::EDIT_BLOCK]] und
[[help::command::mesh::EDIT_ELEMENT]] wählen den ausgewählten Block und bringen den Abschnitt
in Sicht. Der gewählte Block zeigt, in welche Richtung seine Richtungen laufen. Seine
[[help::glossary::CELL_ZONE|Region]] wird über dem Editor im Abschnitt Element gesetzt und
gilt sofort.

Jede Richtung ist eine Zeile. Mit **ein Verhältnis** gradiert ein einziges
[[help::glossary::EXPANSION_RATIO|Expansionsverhältnis]] die ganze Richtung. Mit
**Segmente** wird die Richtung in [[help::glossary::GRADING_SEGMENT|Segmente]] geteilt, jedes
mit seinem Anteil an der Länge, seinem Anteil an den Zellen und seinem eigenen Verhältnis.
Unter jeder Zeile zeigt der Editor, was blockMesh daraus machen wird: wie lang die Richtung
ist, die erste und letzte Zellgröße und die Zellen jedes Segments.

Um zu einer Wand hin zu verfeinern, wählen Sie Segmente, geben Sie die erste Zellgröße nach
"verfeinern mit erster Zelle" ein, und klicken Sie Anfang, Ende oder beide. Der Editor legt
Segmente an, die an den gewählten Enden mit dieser Größe beginnen und glatt in einen Kern
gleichmäßiger Zellen wachsen. Anfang ist das Ende am Punkt 0 des Blocks. Unterscheiden sich
benachbarte Zellen in der Größe mehr, als die Prüfungen erlauben, sagt die Zeile, wie steil
der steilste Sprung ist.

Zellanzahlen und Gradierungen gehören zu Kanten, und jeder Block, der eine Kante teilt, muss
ihr zustimmen. Eine Änderung geht daher auf alle Blöcke über, die entlang dieser Richtung
verbunden sind; der Editor sagt, wie viele folgen. Sind zwei Richtungen dieses Blocks über
seine Nachbarn verbunden, brauchen sie dieselbe Anzahl und Gradierung, und der Editor sagt
Ihnen, wenn nicht.

**Kantengradierung** zeigt die vier Kanten jeder Richtung einzeln, für einen Block, dessen
Kanten verschieden gradiert sind ([[help::glossary::SIMPLE_EDGE_GRADING|edgeGrading]]). Eine
Richtung, deren Kanten sich unterscheiden, zeigt "Kante für Kante" und bleibt so, bis Sie ihr
wieder ein Verhältnis oder Segmente geben.

Während Sie bearbeiten, ändert sich nichts am Netz: Die Ansicht zeigt die Änderung in der
Vorschau, und Anwenden und Abbrechen erscheinen darunter. Anwenden macht alles zu einem
einzelnen Schritt zum Rückgängigmachen. Abbrechen, [[help::command::tool::SELECT]] oder die
Wahl eines anderen Elements lässt das Netz, wie es war. Direkt nach
[[help::command::create::EXTRUDE]] zeigt der Editor auch die Tiefe der Extrusion, solange die
neuen Flächen gewählt bleiben. Eine neue Tiefe wirkt, sobald Sie das Feld verlassen, als
eigener Schritt.

## preview
tip: Zeigt die bearbeiteten Zellanzahlen und die Gradierung vor Anwenden in der Ansicht, mit gezeichneten Zellunterteilungen
hint: Nichts ändert sich bis Anwenden; Abbrechen oder das Abwählen des Kästchens zeigt wieder das Netz, wie es ist. Dasselbe Kästchen steht im Flächeneditor.
