# Mesh quality

Tipps und Dokumentation des Dialogs Netzqualität.

## window
title: Netzqualität
tip: Was checkMesh zu diesem Netz sagen würde und wo die schlechtesten Zellen sind

Netz > Netzqualität öffnet diesen Dialog. Er rechnet die Zellen so aus, wie blockMesh sie
erzeugen würde, ohne OpenFOAM zu starten, und zeigt die Werte, die checkMesh für sie melden
würde. Solange er offen ist, folgen die Werte jeder Änderung einen Moment später; blasse Werte
sind die von vor der letzten Änderung.

Die [[help::glossary::NON_ORTHOGONALITY|Nicht-Orthogonalität]] sollte unter 70° bleiben, die
[[help::glossary::SKEWNESS|Schiefe]] unter 4 und das
[[help::glossary::ASPECT_RATIO|Seitenverhältnis]] unter 1000, und jede Zelle braucht ein
Volumen über null. Flächen zwischen 70° und 90° sind eine Warnung: checkMesh zählt sie, aber
das Netz besteht. Das Seitenverhältnis fehlt, solange Zellen umgestülpt sind, denn für sie sagt
es nichts aus. Die Zeile unter den Werten sagt, wie viele Prüfungen nicht bestanden sind.

Darunter stehen die zehn schlechtesten Zellen jenseits einer Grenze, einige je Wert, mit ihrem
[[help::glossary::BLOCK|Block]] und ihrem Platz darin, gezählt ab 1 entlang der
[[help::glossary::BLOCK_DIRECTION|Richtungen]] x1, x2 und x3. Ein Klick wählt den Block aus und
bringt ihn ins Bild. Die Ansicht umrandet die Zellen: magenta für die Nicht-Orthogonalität,
hellblau für die Schiefe, gelb für das Seitenverhältnis und rot für das Volumen; eine Zelle,
die zu klein zum Sehen ist, hat einen Ring um sich. Umrandet werden je Wert bis zu 100 Zellen.

Ein Netz mit mehr als 5 Millionen Zellen wird nur auf Wunsch ausgerechnet. Die Prüfungen von
checkMesh zur Topologie und zu Patches der Typen wedge und empty werden hier nicht gemacht, und
Patches, die `mergePatchPairs` verbindet, sind so berücksichtigt, wie sie davor sind.

## show_marks
tip: Die schlechtesten Zellen in der Ansicht über dem Modell umranden

## calculate
tip: Dieses Netz trotz seiner Größe ausrechnen; das kann dauern und viel Speicher brauchen

## worst_cell
tip: Klicken, um den Block dieser Zelle auszuwählen und ins Bild zu bringen

## volume
tip: Das Volumen der kleinsten Zelle; eine, deren Volumen nicht über null liegt, ist umgestülpt

## verdict
tip: Die Prüfungen von Winkeln, Schiefe, Seitenverhältnis, Volumen, Flächeninhalten und Ausrichtung der Flächen
