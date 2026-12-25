# Dateidialog

Tipps, Hinweise und Dokumentation des Dateidialogs.

## parent_folder
tip: Übergeordneter Ordner

## window
title: Dateidialog
tip: Eine Datei oder einen Ordner wählen

Der Dateidialog wählt eine Datei oder einen Ordner: Geben Sie oben den Ordner ein oder
ändern Sie ihn, oder gehen Sie mit der Schaltfläche für den übergeordneten Ordner hoch;
klicken Sie auf einen Ordner in der Liste, um hineinzugehen, oder auf eine Datei, um ihren
Namen zu übernehmen; beim Schreiben geben Sie unten den Dateinamen ein.

## case_choice_window
title: Welches Dictionary?
tip: Der Case hat mehr als ein blockMeshDict: das zu öffnende wählen

Ein Case kann mehr als ein blockMeshDict enthalten: `system/blockMeshDict`, eines je
[[help::glossary::MESH_REGION|Netzregion]] in `system/<region>/`, oder ein älteres in
`constant/polyMesh/`. Dieses Fenster führt die im Case-Ordner gefundenen auf; wählen Sie das
zu öffnende. gui4blockMesh arbeitet an einem Dictionary auf einmal.
