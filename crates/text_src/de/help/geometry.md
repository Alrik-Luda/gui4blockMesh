# Geometrie

Tipps, Hinweise und Dokumentation der Geometrie.

## add_surface_file
tip: Eine STEP-, STL- oder OBJ-Datei wählen: Sie wird ein Eintrag triSurface. Eine Datei von außerhalb des Case wird in seinen Geometrieordner kopiert, wo blockMesh sie sucht.

## step_unit
tip: Die STEP-Datei sagt es selbst

## file_unit
tip: Die Einheit, in der die Datei gezeichnet wurde; sie sagt es nicht selbst. Achten Sie auf die Größe darunter: Sie muss die des echten Teils sein

## size
tip: Der Quader um die Datei, so groß, wie sie im Netz sein wird

## deviation
tip: Wie weit die Dreiecke von den ursprünglichen Flächen entfernt sein dürfen. Kleiner ist genauer und gibt mehr Dreiecke; bleiben Sie deutlich unter der Höhe der ersten Zelle an einer Wand

## import
tip: Die Datei in den Geometrieordner des Case legen und zur Geometrie des Dictionarys hinzufügen

## import_window
title: Geometrie importieren
tip: Liest eine STEP-, STL- oder OBJ-Datei und fügt sie der Geometrie des Dictionarys hinzu
needs: Die Datei der Oberfläche, ihre Einheit und einen freien Namen.

Kanten lassen sich auf [[help::glossary::GEOMETRY|Geometrie]] projizieren, und Punkte fangen
darauf. *Datei > Geometrie importieren* liest eine Datei dafür; bis Sie auf Importieren klicken,
zeigt die Ansicht ihre scharfen Kanten dort, wo sie sein wird.

**STL- und OBJ-Dateien** werden genommen, wie sie sind. Sie sagen nicht, in welcher Einheit sie
gezeichnet wurden; wählen Sie sie also und vergleichen Sie die Größe mit der des echten Teils.
Ist es eine andere als die des Dictionarys, bekommt der Eintrag ein `scale`; die Datei bleibt,
wie sie ist.

**STEP-Dateien** enthalten exakte Formen, die blockMesh nicht lesen kann: Es projiziert auf
Dreiecke. Sie werden deshalb in eine OBJ-Datei umgewandelt, die in den Case kommt; die STEP-Datei
selbst kommt nicht hinein. "Größte Abweichung" sagt, wie weit die Dreiecke von den ursprünglichen
Flächen entfernt sein dürfen. Für eine andere Feinheit importieren Sie die Datei noch einmal. Die
Einheit ist die der Datei. Alle Körper einer Baugruppe sind an ihrem Platz, jeder eine Gruppe der
OBJ-Datei, zusammen eine Geometrie. Lose Kurven, Zeichnungen und Farben werden nicht gelesen.

Eine Datei von außerhalb des Case wird in seinen Geometrieordner kopiert, wo blockMesh sie
findet. Überschrieben wird dort nie etwas.

## window
title: Geometrie
tip: Die Geometrieoberflächen des Dictionarys, jede gezeigt oder verborgen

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

"Datei importieren" fügt eine STEP-, STL- oder OBJ-Datei als neuen Eintrag `triSurface` hinzu:
siehe [[help::geometry::IMPORT_WINDOW|Geometrie importieren]].

Oberflächen werden durchscheinend gezeichnet. Auf sie projizierte Punkte, Kanten und Flächen
werden dort gezeigt, wo blockMesh sie hinlegen wird, und das Verschiebewerkzeug fängt auf
ihre Ecken, Kanten und Flächen, solange Ctrl gehalten wird.
