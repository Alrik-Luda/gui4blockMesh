# Fenster Muster

Tipps, Hinweise und Dokumentation des Fensters Muster.

## direction_handle
title: Griffe in der Ansicht
tip: Oder den runden Griff in der Ansicht ziehen; der eckige dreht die Richtung

## one_instance
tip: Jede Kopie beginnt, wo die vorige endet, und teilt deren Punkte
hint: Der Abstand ist dann die Länge der Auswahl entlang der Richtung, sodass die Kopien eine zusammenhängende Reihe bilden.

## full_rotation
tip: Ganz herum: Die Kopien (oder Segmente) und das Original teilen den Kreis gleichmäßig

## angle_between
tip: Die Drehung von einer Kopie (oder einem Segment) zur nächsten; der Winkel zur letzten folgt

## angle_to_last
tip: Die Drehung vom Original zur letzten Kopie (oder zum Ende des letzten Segments); der Winkel dazwischen folgt

## adapt_copy
tip: Die Kopien übernehmen die Zellanzahlen der Blöcke, auf die sie treffen; jeder Block, der diese Richtungen teilt, folgt

## adapt_existing
tip: Die schon vorhandenen Blöcke übernehmen die Zellanzahlen der Kopien; jeder Block, der diese Richtungen teilt, folgt

## thin_wall
tip: Die Kopien behalten auf diesen Flächen ihre eigenen Punkte, sodass jede Seite ihre eigene Fläche hat: eine dünne Wand im Gebiet, der ein Wand-Patch zu geben ist

## window
title: Muster
tip: Das Ausgewählte spiegeln, oder entlang einer Richtung oder um eine Achse kopieren

Muster kopiert, was ausgewählt ist: jeden ausgewählten Punkt und jede Linie, Fläche und jeden
Block, dessen Punkte alle ausgewählt sind. Öffnen Sie es mit [[help::command::mesh::MIRROR]],
[[help::command::mesh::LINEAR_PATTERN]] oder [[help::command::mesh::POLAR_PATTERN]]; das
Fenster kann zwischen den dreien wechseln.

**Spiegeln** spiegelt die Auswahl an einer Ebene, festgelegt durch einen Punkt und eine
Normale. "Das Original entfernen" verlegt die Auswahl auf die Spiegelseite, statt sie zu
kopieren. **Linear** erzeugt Kopien entlang einer Richtung, einen gegebenen Abstand
auseinander oder "eine Instanz auseinander", sodass jede Kopie beginnt, wo die vorige endet.
**Polar** erzeugt Kopien um eine Achse, die den Kreis mit eingeschalteter Voller Umdrehung
gleichmäßig teilen, oder, ausgeschaltet, im Winkel zwischen Kopien (oder, damit verbunden,
im Winkel zwischen Original und letzter Kopie); die Achse kann auch von einer gewählten
Kante kommen, der Linie einer geraden Kante oder der Achse eines Bogens, oder von "wählen"
neben X, Y, Z und eingegeben: Der nächste Klick in der Ansicht auf eine Kante oder eine
Referenzachse übernimmt deren Achse. Ebenen und Achsen gehen durch einen Punkt, den Sie
eingeben, vom Bezugspunkt nehmen oder am runden Griff in der Ansicht ziehen; der eckige Griff
dreht die Richtung.

Die Kopien behalten die Formen ihrer Kanten, die Zellanzahlen, die Gradierung und die
[[help::glossary::CELL_ZONE|Region]] ihrer Blöcke und die Patches ihrer Flächen. Gespiegelte
Blöcke bekommen ihre Ecken neu geordnet, damit sie nicht umgestülpt sind. Punkte einer Kopie,
die auf vorhandenen Punkten landen, werden mit ihnen zusammengeführt, sodass sich berührende
Kopien ein zusammenhängendes Netz bilden, und eine Fläche, die zwischen zwei Blöcke gerät,
verlässt ihren Patch.

Eine Fläche, die zwei Blöcke teilen, braucht auf beiden Seiten dieselben Zellanzahlen. Würde
eine Kopie einen schon vorhandenen Block an einer Fläche mit abweichenden Anzahlen treffen,
ändert Anwenden noch nichts: Das Fenster führt diese Flächen auf (die Anzahlen der Kopie und
des vorhandenen Blocks, entlang der zwei Richtungen der Fläche) und bietet drei Wege an.
**Die Kopien anpassen** gibt den Kopien die vorhandenen Anzahlen; **Die vorhandenen Blöcke
anpassen** gibt den vorhandenen Blöcken die Anzahlen der Kopien. In beiden Fällen folgt jeder
Block, der diese Richtung teilt, sodass das Netz stimmig bleibt. **Nicht verbinden: dünne
Wand** behält auf diesen Flächen die eigenen Punkte der Kopien, sodass jede Seite eine eigene
Fläche hat: eine Wand im Gebiet, der Sie dann einen Wand-Patch geben. Abbrechen kehrt zu den
Einstellungen zurück.

Solange das Fenster offen ist, zeigt die Ansicht die Kopien als blasse Linien. Anwenden macht
sie zu einem einzelnen Schritt zum Rückgängigmachen und wählt sie aus.

## pick_axis
tip: In der Ansicht auf eine Kante oder eine Referenzachse klicken, um ihre Achse zu übernehmen: die Linie einer geraden Kante, die Kreisachse eines Bogens
