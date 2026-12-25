# Geometrie

Tipps, Hinweise und Dokumentation der Geometrie.

## add_surface_file
tip: Eine STL- oder OBJ-Datei wählen: Sie wird ein Eintrag triSurface. Eine Datei von außerhalb des Case wird in seinen Geometrieordner kopiert, wo blockMesh sie sucht.

## window
title: Geometrie
tip: Die Geometrieoberflächen des Dictionarys, jede gezeigt oder verborgen
needs: Die Datei der Oberfläche und einen freien Namen.

Das Geometriefenster führt die Oberflächen der [[help::glossary::GEOMETRY|Geometrie]]-Einträge
des Dictionarys auf: Formen wie Quader, Kugel, Zylinder oder Ebene, und Oberflächendateien.
Jede Zeile sagt, woraus sie gelesen wurde, und hat einen eigenen Schalter, um sie in der
Ansicht zu zeigen; [[help::command::display::GEOMETRY]] zeigt oder verbirgt alle. Öffnen Sie
das Fenster mit [[help::command::display::GEOMETRY_WINDOW]].

Eine Oberflächendatei wird dort gesucht, wo OpenFOAM 14 sie sucht: in `constant/geometry`,
wenn dieser Ordner existiert, sonst in `constant/triSurface`. STL-Dateien, als Text oder
binär, und OBJ-Dateien werden gelesen. Eine Datei, die nicht gefunden oder gelesen werden
kann, wird mit dem Grund aufgeführt. Das Lesen geschieht im Hintergrund, sodass eine große
Datei das Fenster nie aufhält, und es ändert das Dictionary nie.

"Oberflächendatei hinzufügen" nimmt eine STL- oder OBJ-Datei als neuen Eintrag `triSurface`.
Eine Datei von außerhalb des Case wird in seinen Geometrieordner kopiert, wo blockMesh sie
findet.

Oberflächen werden durchscheinend gezeichnet. Auf sie projizierte Punkte, Kanten und Flächen
werden dort gezeigt, wo blockMesh sie hinlegen wird, und das Verschiebewerkzeug fängt auf
ihre Ecken, Kanten und Flächen, solange Ctrl gehalten wird.
