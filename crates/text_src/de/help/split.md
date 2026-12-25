# Fenster Trennen

Tipps, Hinweise und Dokumentation des Fensters Trennen.

## plane_handle
title: Griffe in der Ansicht
tip: Oder den runden Griff in der Ansicht ziehen; der eckige dreht die Ebene

## pair_uncoupled
tip: Zwei einfache Patches: später koppeln, etwa nicht-konform mit createNonConformalCouples nach blockMesh.

## pair_cyclic
tip: Ein cyclic-Paar ohne Transformation: Die Strömung tritt durch, als wären die Seiten verbunden, und Sprungbedingungen (Lüfter, poröse Schikane) können darauf gesetzt werden.

## pair_mapped_walls
tip: Zwei Wände, die Werte miteinander austauschen, für eine thermische Schikane.

## pair_walls
tip: Zwei Wände: eine dünne feste Schikane.

## pair_non_conformal
tip: Zwei einfache Patches, gekoppelt durch createNonConformalCouples nach blockMesh (in createNonConformalCouplesDict geschrieben): Die Zellen der beiden Seiten müssen nicht übereinstimmen, wie bei einem gleitenden oder rotierenden Interface.

## window
title: Trennen
tip: Das Netz entlang einer Ebene in ein Paar zusammenfallender Patches trennen

Trennen schneidet das Netz entlang einer Ebene in zwei Seiten, die sich berühren, aber keine
Punkte teilen. Die Flächen dazwischen werden ein Paar aufeinanderliegender
[[help::glossary::PATCH|Patches]], `<name>_a` auf der nahen Seite und `<name>_b` auf der
Seite, in die die Normale zeigt: ein Interface für einen Lüfter, eine Schikane oder ein
gleitendes Teil. Öffnen Sie es mit [[help::command::mesh::SPLIT]].

Legen Sie die Ebene durch den Punkt, durch den sie geht, und ihre Normale fest: Geben Sie
sie ein, nehmen Sie den Bezugspunkt, oder ziehen Sie die Griffe in der Ansicht, den runden,
um die Ebene zu verschieben, und den eckigen, um sie zu drehen. Solange das Fenster offen
ist, zeigt die Ansicht die Ebene und wo sie schneiden würde. Wählen Sie, wie das Paar
gekoppelt wird: zwei einfache Patches, ein `cyclic`-Paar, `mappedWall`s, die Werte
austauschen, einfache Wände, oder eine [[help::couples::WINDOW|nicht-konforme Kopplung]].

Jeder Block, den die Ebene kreuzt, wird geschnitten, wie [[help::command::mesh::SUBDIVIDE]]
ihn schneidet. Die Ebene muss die vier Kanten einer
[[help::glossary::BLOCK_DIRECTION|Richtung]] jedes solchen Blocks kreuzen, damit beide Teile
Hexaeder bleiben; ein anders gekreuzter Block wird in der Warnfarbe gezeigt, und Anwenden
lehnt ab und wählt ihn.

Anwenden macht es zu einem einzelnen Schritt zum Rückgängigmachen. Trennen ist nicht
verfügbar, solange "Zusammenfallende Punkte zusammenführen" in den Einstellungen an ist,
denn die nächste Verschiebung würde das Interface wieder verschweißen.
