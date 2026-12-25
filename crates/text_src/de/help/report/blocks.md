# Erklärungen der Blockmeldungen

## needs_eight_points
tip: Block erstellen braucht nichts, acht Punkte oder Flächen ausgewählt

Ein Block entsteht aus acht Ecken, aus Flächen oder aus nichts (ein Quader am
Platzierungspunkt). Siehe [[help::command::create::BLOCK]].

## needs_facing_faces
tip: Block erstellen braucht zwei gegenüberliegende Flächen oder eine geschlossene Hülle

Zwei Flächen ergeben den Block zwischen ihnen; fünf oder sechs Flächen, die eine Hülle
schließen, ergeben den Block darin. Siehe [[help::command::create::BLOCK]].

## two_faces_rule
tip: Zwei Flächen ergeben nur in bestimmten Anordnungen einen Block

Beide Flächen müssen Vierecke sein, voneinander getrennt oder mit gemeinsamer Kante für einen
Keil, oder beide getrennte Dreiecke. Andere Paare haben kein Hexaeder zwischen sich.

## quads_share_corners
tip: Die zwei Vierecke teilen Ecken, aber keine Kante

Zwei Vierecke mit gemeinsamer Kante ergeben einen Keil; teilen sie zwei Ecken, die keine
Kante bilden, falten sie sich übereinander und ergeben keinen Block.

## faces_touch_at_point
tip: Die Flächen berühren sich nur in einem Punkt

Flächen, die sich nur an einer Ecke berühren, haben keinen Block zwischen sich. Wählen Sie
Flächen, die einander gegenüberliegen oder eine Kante teilen.

## faces_not_closed
tip: Die Flächen schließen keine Hülle

Für einen Block aus einer Hülle muss jede Kante zu genau zwei der gewählten Flächen gehören.
Wählen Sie die fehlenden Flächen, oder lassen Sie die überzähligen weg.

## shell_rule
tip: Eine Hülle ergibt nur als Quader oder Keil einen Block

Sechs Vierecke ergeben einen Quader; drei Vierecke und zwei Dreiecke einen Keil. Andere
Hüllen haben kein Hexaeder darin.

## not_a_block
tip: Die Ecken ergeben keinen richtigen Block

Der Block wäre flach, verdreht oder umgestülpt. Prüfen Sie, dass die acht Punkte die Ecken
eines Quaders sind und keine davon an derselben Stelle liegen.

## first_cell_too_large
tip: Die erste Zelle ist größer als die Zellen einer gleichmäßigen Teilung

Zu einer Wand hin zu verfeinern macht die Zellen dort kleiner als im Kern. Eine erste Zelle,
die größer als bei gleichmäßiger Teilung ist, lässt nichts zum Hineinwachsen. Geben Sie eine
kleinere erste Zelle ein, oder geben Sie der Richtung weniger Zellen.

## refine_both_walls_needs_cells
tip: Beide Wände zu verfeinern braucht mehr Zellen

Jede Wand und der Kern bekommen eigene Zellen, also braucht die Richtung mindestens die
genannte Zahl. Erhöhen Sie ihre Zellanzahl im [[help::edit_block::WINDOW|Blockeditor]].

## refine_wall_needs_cells
tip: Eine Wand zu verfeinern braucht mehr Zellen

Die Wand und der Kern bekommen eigene Zellen, also braucht die Richtung mindestens die
genannte Zahl. Erhöhen Sie ihre Zellanzahl im [[help::edit_block::WINDOW|Blockeditor]].

## linked_need_same_cells
tip: Zwei Richtungen dieses Blocks sind verbunden und brauchen dieselbe Zellanzahl

Über die Nachbarblöcke herum führt eine Richtung dieses Blocks zu einer anderen zurück.
Kanten, die so verbunden sind, müssen dieselbe Zellanzahl haben, also ändern Sie beide
zusammen.

## linked_need_same_grading
tip: Zwei Richtungen dieses Blocks sind verbunden und brauchen dieselbe Gradierung

Wie bei Zellanzahlen müssen über die Nachbarblöcke verbundene Kanten gleich gradiert sein.
Geben Sie beiden Richtungen dieselbe Gradierung.

## extrusion_changed
tip: Die Extrusion hat sich seitdem geändert, also lässt sich ihre Tiefe nicht mehr setzen

Das Feld Tiefe wirkt nur direkt nach [[help::command::create::EXTRUDE]]. Verschieben Sie
stattdessen die äußeren Flächen mit dem Verschiebewerkzeug.

## select_one_block
tip: Block bearbeiten wirkt auf genau einen Block

Wählen Sie einen Block, oder wählen Sie alle seine Ecken aus; der Blockfilter
([[help::command::selection::FILTER_BLOCKS]]) hilft.
