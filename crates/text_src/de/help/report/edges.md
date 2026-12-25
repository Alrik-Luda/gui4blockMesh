# Erklärungen der Kantenmeldungen

## radius_too_small
tip: Der Radius ist kleiner als die halbe Länge der Kante

Kein Kreis mit diesem Radius geht durch beide Enden. Der kleinstmögliche Radius ist der
halbe Abstand zwischen ihnen, ein Halbkreis.

## no_matching_edges
tip: Es gab keine passenden Kanten zu ändern

Die Kante gehört zu keinem Block und hat daher keine Blockrichtung, oder die anderen Kanten
ihrer Richtung haben ihre Form bereits.

## no_geometry
tip: Es gibt keine Geometrie, auf die projiziert werden kann

Projektion braucht Oberflächen in `geometry` des Dictionarys. Fügen Sie zuerst eine im
[[help::geometry::WINDOW|Geometriefenster]] hinzu.

## arc_not_converted
tip: Der Bogen lässt sich so nicht bauen, also wurde er nicht umgewandelt

Sein Punkt liegt auf der Linie zwischen seinen Enden, oder seine Achse ist null. Korrigieren
Sie den Bogen zuerst im [[help::edit_edge::WINDOW|Kanteneditor]].

## shape_needs_point
tip: Eine Kurve braucht mindestens einen Punkt zwischen ihren Enden

Splines, Polylinien und B-Splines werden durch Punkte entlang ihnen angegeben. Fügen Sie
einen im [[help::edit_edge::WINDOW|Kanteneditor]] hinzu, oder machen Sie die Kante gerade.
