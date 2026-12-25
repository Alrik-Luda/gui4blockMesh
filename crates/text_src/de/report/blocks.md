# Blöcke

Hinweise und Fehlertexte von Block erstellen, Extrudieren, Block bearbeiten und den Gradierungswerkzeugen.

## block_gone
Dieser Block existiert nicht mehr.

## quads_share_corners
Diese Vierecke teilen zwei Ecken, aber keine Kante; sie ergeben keinen Block.

## faces_touch_at_point
Diese Flächen berühren sich nur in einem Punkt; sie ergeben keinen Block.

## two_faces_rule
Zwei Flächen ergeben einen Block, wenn beide Vierecke sind (getrennt, oder mit gemeinsamer
Kante für einen Keil) oder beide getrennte Dreiecke.

## faces_not_closed
Diese Flächen schließen keine Hülle: Eine Kante gehört nur zu einer Fläche oder zu mehr als zwei.

## shell_rule
Eine Hülle ergibt einen Block, wenn sie aus sechs Vierecken besteht (ein Quader) oder aus drei
Vierecken und zwei getrennten Dreiecken (ein Keil).

## needs_eight_points
Block erstellen braucht nichts, acht Punkte oder Flächen ausgewählt; {points} ausgewählt.

## needs_facing_faces
Block erstellen braucht zwei einander gegenüberliegende Flächen, oder fünf oder sechs
Flächen, die eine Hülle schließen; {faces} gewählt.

## first_cell_too_large
Die erste Zelle muss kleiner sein als die Zellen einer gleichmäßigen Teilung.

## not_a_block
Daraus wird kein richtiger Block: Er wäre flach, verdreht oder umgestülpt.

## refine_both_walls_needs_cells
Beide Wände zu verfeinern braucht mindestens {n_cells} Zellen in der Richtung.

## refine_wall_needs_cells
Eine Wand zu verfeinern braucht mindestens {n_cells} Zellen in der Richtung.

## linked_need_same_cells
x{first} und x{second} dieses Blocks sind über Nachbarblöcke verbunden und brauchen daher
dieselbe Zellanzahl.

## linked_need_same_grading
x{first} und x{second} dieses Blocks sind über Nachbarblöcke verbunden und brauchen daher
dieselbe Gradierung.

## extrusion_changed
Die Extrusion hat sich seitdem geändert; verschieben Sie stattdessen ihre äußeren Flächen.

## select_one_block
Wählen Sie einen Block zum Bearbeiten (der Blockfilter hilft); {blocks} ausgewählt.

## block_set
Block auf {x1} × {x2} × {x3} Zellen gesetzt.

## block_set_graded
Block auf {x1} × {x2} × {x3} Zellen gesetzt, {grading}.

## block_set_others
Block auf {x1} × {x2} × {x3} Zellen gesetzt; {blocks}, die Kanten mit ihm teilen, folgen.

## block_set_graded_others
Block auf {x1} × {x2} × {x3} Zellen gesetzt, {grading}; {blocks}, die Kanten mit ihm teilen, folgen.

## direction_uniform
x{direction} gleichmäßig

## direction_graded
x{direction} {grading}

## direction_edge_by_edge
x{direction} Kante für Kante
