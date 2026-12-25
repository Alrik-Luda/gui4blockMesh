# Flächeneditor

Hilfe zum Flächeneditor.

## window
title: Flächeneditor
tip: Patch, Zellanzahlen und Gradierung der gewählten Fläche, im Abschnitt Element

Der Flächeneditor im Abschnitt Element der [[help::side_panel::WINDOW|Seitenleiste]] zeigt
die gewählte [[help::glossary::FACE|Fläche]], sobald eine Fläche gewählt ist;
[[help::command::mesh::EDIT_FACE]] und [[help::command::mesh::EDIT_ELEMENT]] wählen die
ausgewählte Fläche und bringen den Abschnitt in Sicht.

Auf dem Rand ist die erste Zeile der [[help::glossary::PATCH|Patch]], zu dem die Fläche
gehört; einen anderen zu wählen wirkt wie [[help::command::mesh::ASSIGN_PATCH]] für diese
eine Fläche. Eine Fläche zwischen zwei Blöcken liegt im Netz und hat keinen Patch.

Darunter folgen die [[help::glossary::CELL_COUNT|Zellanzahlen]] und die
[[help::glossary::GRADING|Gradierung]] der zwei
[[help::glossary::BLOCK_DIRECTION|Richtungen]] ihres Blocks, die in der Fläche liegen, als
Zeilen wie im Blockeditor. Sie gehören zum Block: Eine Änderung hier ändert den Block und
geht auf die Blöcke über, die Kanten mit ihm teilen, wie im Blockeditor. Eine Fläche, die zu
keinem Block gehört, hat nur die Patch-Zeile.

Änderungen warten, in der Ansicht in der Vorschau, bis Anwenden, das alles zu einem
einzigen Schritt zum Rückgängigmachen macht; Abbrechen, [[help::command::tool::SELECT]] oder
die Wahl eines anderen Elements verwirft sie.
