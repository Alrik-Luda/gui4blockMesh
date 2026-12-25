# Wiederherstellung

Hilfe zum Wiederherstellungsdialog.

## window
title: Nicht exportierte Arbeit wiederherstellen
tip: Nicht exportierte Arbeit an diesem Dictionary wurde automatisch gesichert: wiederherstellen oder verwerfen

Solange ein Dictionary nicht exportierte Änderungen hat, sichert gui4blockMesh sie
automatisch, alle paar Minuten wie in den [[help::preferences::WINDOW|Einstellungen]]
festgelegt, und noch einmal, wenn Sie das Dictionary schließen, ein anderes öffnen oder das
Programm beenden. Dieser Dialog erscheint, wenn Sie ein Dictionary öffnen, auf das solche
Arbeit wartet.

**Wiederherstellen** setzt die gesicherte Arbeit an die Stelle dessen, was aus der Datei
gelesen wurde. Sie gilt als nicht exportiert, exportieren Sie sie also, um sie in die Datei
zu schreiben. **Verwerfen** entfernt die Sicherung und behält, was die Datei enthält.

Wurde die Datei außerhalb von gui4blockMesh geändert, seit die Arbeit begann, sagt der
Dialog es. Wiederherstellen bringt dann die Arbeit zurück, wie sie in gui4blockMesh war, und
der nächste Export ersetzt die Datei, die als Sicherung aufbewahrt wird.

Die automatische Sicherung wird nach jedem Export entfernt, und wenn Sie ohne nicht
exportierte Arbeit schließen.
