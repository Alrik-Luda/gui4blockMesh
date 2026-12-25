# Punkte zusammenführen

Hilfe zum Fenster Punkte zusammenführen.

## window
title: Punkte zusammenführen
tip: Die ausgewählten Punkte zu einem vereinen, oder jedes Paar, das näher als eine Toleranz liegt

Punkte zusammenführen vereint die ausgewählten [[help::glossary::POINT|Punkte]]. Öffnen Sie
es mit [[help::command::mesh::MERGE_POINTS]].

Führen Sie alle zu einem zusammen: zu einem von ihnen, der bleibt, wo er ist; zu einem neuen
Punkt in ihrer Mitte; oder zu einem Punkt an einer eingegebenen Position. Oder führen Sie nur
die Paare unter den ausgewählten Punkten zusammen, die näher als eine Toleranz liegen; wo
zwei zusammengeführt werden, bleibt der mit der kleineren Nummer.

Die Linien, Flächen und Blöcke der zusammengeführten Punkte gehen an den bleibenden Punkt
über, und solche, die dann eine schon vorhandene doppeln, werden entfernt. Ein
Zusammenführen, das einen Block weiter als zu einem Keil zusammenfallen ließe, wird
abgelehnt. Anwenden macht daraus einen einzigen Schritt zum Rückgängigmachen.

Punkte, die genau auf einen anderen fallen, wie beim Fangen, werden von selbst
zusammengeführt, solange "Zusammenfallende Punkte zusammenführen" in den Einstellungen an
ist.
