# Erklärungen der Muster- und Zusammenführungsmeldungen

## not_replicated
tip: Nichts wurde kopiert

Der Grund sagt, warum. Meist würde eine Kopie genau auf einem schon vorhandenen Block
landen; prüfen Sie den Abstand oder den Winkel, oder verwenden Sie "eine Instanz
auseinander". Ist das zu Kopierende nach einem Rückgängig weg, wählen Sie es erneut.

## not_merged
tip: Die Punkte wurden nicht zusammengeführt

Ein Zusammenführen, das einen Block flacher als einen Keil zusammenfallen ließe, wird
abgelehnt: Zwei Ecken eines Blocks dürfen sich treffen, aber nicht mehr. Nichts hat sich
geändert. Führen Sie weniger Punkte zusammen, oder löschen Sie zuerst den Block.

## nothing_to_merge
tip: Keine zwei der ausgewählten Punkte liegen so nah wie die Toleranz

Nichts hat sich geändert. Erhöhen Sie die Toleranz im
[[help::merge_points::WINDOW|Fenster Punkte zusammenführen]], oder führen Sie stattdessen
alle zu einem zusammen.

## replicate_source_gone
tip: Was kopiert werden sollte, existiert nicht mehr

Es wurde rückgängig gemacht oder gelöscht, während das Fenster Muster offen war. Wählen Sie
es erneut.
