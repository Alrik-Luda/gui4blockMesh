# Erklärungen der Erstellen-Meldungen

## face_corner_count
tip: Die Kanten laufen nicht um drei oder vier Ecken

Eine Fläche hat drei oder vier Ecken. Wählen Sie Kanten, die eine Schleife aus drei oder
vier bilden, oder eine offene Kette, die eine weitere Kante schließt.

## edges_not_one_face
tip: Die gewählten Kanten verzweigen sich oder zerfallen

Sie bilden keine Schleife oder Kette, also gibt es keine einzelne Fläche zu erstellen.
Wählen Sie nur die Kanten einer Fläche.

## on_a_line
tip: Die Punkte liegen auf einer Linie

Punkte auf einer Linie umschließen keinen Flächeninhalt, also ergeben sie keine Fläche.
Wählen Sie Punkte, die eine Fläche aufspannen.

## edge_without_length
tip: Die Kante hat keine Länge

Ihre zwei Enden liegen an derselben Stelle, also hätte ein Quadrat darauf keine Größe.
Verschieben Sie ein Ende, oder führen Sie die zwei Punkte zusammen.

## create_block_mixed_pick
tip: Block erstellen arbeitet mit Punkten oder mit Flächen, nicht mit beiden

Wählen Sie nur die acht Ecken, oder nur die Flächen.

## create_face_mixed_pick
tip: Fläche erstellen arbeitet mit Punkten oder mit Kanten, nicht mit beiden

Wählen Sie nur die Ecken, oder nur die Kanten.

## shared_faces_left_out
tip: Flächen, die zwei Blöcke teilen, wurden bei der Extrusion ausgelassen

Eine Fläche zwischen zwei Blöcken hat kein Außen, in das sie wachsen kann. Die anderen
Flächen wurden extrudiert.

## closed_automatically
tip: Flächen oder Blöcke entstanden von selbst

Automatisches Schließen ist an: Eine Kante, die eine Schleife schließt, ergab ihre Fläche,
und eine Fläche, die eine Hülle schließt, ergab ihren Block. Schalten Sie es mit
[[help::command::create::JOIN_AUTOMATICALLY]] aus, oder nehmen Sie sie mit Rückgängig zurück.
