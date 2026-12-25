# Erklärungen der Geometriemeldungen

## not_shown
tip: Eine Geometrieoberfläche konnte nicht angezeigt werden

Die Meldung nennt den Grund: eine Datei, die nicht gefunden oder gelesen werden kann, eine
Form mit fehlenden oder unmöglichen Werten (ein Radius von 0, `min` über `max`), oder ein
Dateiformat, das gui4blockMesh nicht liest. Der Eintrag selbst bleibt erhalten und wird
unverändert zurückgeschrieben. Braucht blockMesh die Oberfläche für eine Projektion,
korrigieren Sie den Eintrag oder die Datei, bevor Sie es ausführen.

## found_elsewhere
tip: Eine Oberflächendatei liegt in einem Ordner, in dem OpenFOAM 14 nicht sucht

OpenFOAM 14 liest Oberflächendateien aus `constant/geometry`, wenn dieser Ordner existiert,
und aus `constant/triSurface` nur, wenn nicht. Die Datei liegt im anderen Ordner, also wird
blockMesh sie nicht finden, auch wenn gui4blockMesh sie zeigt. Verschieben Sie die Datei in
den Ordner, den OpenFOAM 14 verwendet.

## file_note
tip: Eine Oberflächendatei wurde gelesen, mit einem Hinweis

Die Datei konnte angezeigt werden, aber der Hinweis nennt etwas, das für OpenFOAM 14 zählt:

- Eine OBJ-Datei, die Flächenecken vom Ende rückwärts zählt (negative Zahlen):
gui4blockMesh liest sie, OpenFOAM 14 nicht. Speichern Sie sie erneut mit einfachen
Eckennummern, oder als STL.

- Eine binäre STL-Datei, deren Kopf mit `solid` beginnt: OpenFOAM 14 hält jede so
beginnende Datei für Text-STL und scheitert daran. Speichern Sie sie als Text-STL, oder
ändern Sie ihren Kopf.

## not_added
tip: Die Oberflächendatei konnte nicht hinzugefügt werden

Die Meldung nennt den Grund: Sie ist keine STL- oder OBJ-Datei, oder eine andere Datei
gleichen Namens liegt bereits im Geometrieordner des Case. Benennen Sie eine der beiden
Dateien um, und fügen Sie sie dann erneut im [[help::geometry::WINDOW|Geometriefenster]]
hinzu.

## not_added_copy_failed
tip: Die Oberflächendatei konnte nicht in den Case kopiert werden

Dateien von außerhalb des Case werden in seinen Geometrieordner kopiert, damit blockMesh sie
findet. Das Kopieren scheiterte aus dem genannten Grund, oft fehlende Schreibrechte im
Case-Ordner. Nichts wurde hinzugefügt.

## geometry_unreadable
tip: Das Lesen der Geometrie ist als Ganzes gescheitert

Keine Oberfläche wird angezeigt, aber die Einträge `geometry` des Dictionarys bleiben
erhalten und werden unverändert zurückgeschrieben. Öffnen Sie das Dictionary erneut, um es
noch einmal zu versuchen.
