# Dateibefehle

Befehlseinträge sind nach den Aktions-IDs benannt (`file.new_dictionary`), wie die
Menüeinträge in `labels/menu/file.md`.

## new_dictionary
tip: Ein leeres blockMeshDict beginnen und wählen, wohin es geschrieben wird

Beginnt ein neues, leeres [[help::glossary::BLOCKMESHDICT|blockMeshDict]]. Wählen Sie zuerst,
wohin es geschrieben wird; dann bauen Sie das Netz mit den Erstellen-Befehlen, oder fügen
Sie eine [[help::templates::WINDOW|Vorlage]] hinzu.

## open_dictionary
tip: Eine blockMeshDict-Datei öffnen

Öffnet eine blockMeshDict-Datei: aus `system/`, `system/<region>/`, `constant/polyMesh/`,
oder eine Datei für `blockMesh -dict`. Beim Lesen gefundene Probleme stehen in der
Meldungsleiste.

## open_case
tip: Das blockMeshDict eines OpenFOAM-Case-Ordners öffnen

Öffnet einen Case-Ordner und findet sein blockMeshDict. Gibt es mehr als eines, fragt das
[[help::file_dialog::CASE_CHOICE_WINDOW|Fenster zur Wahl im Case]], welches geöffnet wird.

## export
tip: Das Netz prüfen und als blockMeshDict schreiben

Prüft das Netz und öffnet den [[help::export::WINDOW|Exportdialog]], der zeigt, was wohin
geschrieben wird, bevor er das blockMeshDict schreibt.

## close
tip: Das Dictionary schließen und zum Startbildschirm zurückkehren

Schließt das geöffnete Dictionary und kehrt zum Startbildschirm zurück. Nicht exportierte
Änderungen werden zuerst automatisch gesichert und beim erneuten Öffnen des Dictionarys im
[[help::recovery::WINDOW|Wiederherstellungsdialog]] wieder angeboten. Ein `*` im Fenstertitel
zeigt, dass es solche Änderungen gibt.

## quit
tip: gui4blockMesh schließen

Schließt gui4blockMesh. Wie bei [[help::command::file::CLOSE]] werden nicht exportierte
Änderungen zuerst automatisch gesichert und beim nächsten Öffnen des Dictionarys wieder
angeboten.

## import_geometry
tip: Eine STEP-, STL- oder OBJ-Datei lesen und zur Geometrie hinzufügen

Fragt nach einer STEP-, STL- oder OBJ-Datei und öffnet
[[help::geometry::IMPORT_WINDOW|Geometrie importieren]]; das fügt sie der
[[help::glossary::GEOMETRY|Geometrie]] des Dictionarys hinzu, um Kanten darauf zu projizieren und
darauf zu fangen.
