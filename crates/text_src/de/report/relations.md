# Beziehungen

Hinweise und Fehlertexte von Beziehungen, Sperren und Ankern, und was jede Beziehung braucht.

## edge_missing
Kante {edge} existiert nicht

## named_twice
ein Element ist doppelt genannt

## for_arcs
sie ist für Bögen, und eine Kante ist kein Bogen

## for_curves
sie ist für Bögen und Splines, und eine Kante ist gerade oder projiziert

## for_straight_and_arcs
sie ist für gerade Kanten und Bögen, nicht für andere Kurven

## cannot_mirror_arc
eine gerade Kante kann keinen Bogen spiegeln

## point_is_edge_end
der Punkt ist ein Ende der Kante

## tangent_two_edges
tangential braucht zwei Kanten

## edges_share_no_point
die Kanten teilen nicht genau einen Punkt

## projected_edge
der Verlauf einer projizierten Kante hängt von ihrer Oberfläche ab

## straight_tangent_collinear
zwei gerade Kanten sind nur tangential, wenn sie kollinear sind

## value_not_positive
ihr Wert muss über 0 liegen

## for_straight
sie ist für gerade Kanten, und eine Kante ist gekrümmt

## kind_takes
{relation} braucht {picks}

## takes_tangent_edges
zwei Kanten mit gemeinsamem Punkt, mindestens eine davon gekrümmt

## takes_mirror_about_edge
zwei Punkte oder zwei Kanten, und die Kante, an der gespiegelt wird

## takes_arcs_or_point
zwei oder mehr Bögen, oder Bögen und einen Punkt

## takes_two_points
zwei Punkte

## takes_points_and_plane
einen oder mehr Punkte und eine Referenzebene

## plane_missing
Referenzebene {plane} existiert nicht

## takes_point_and_edge
einen Punkt und eine gerade Kante oder einen Bogen

## takes_straight_edges
zwei oder mehr gerade Kanten

## takes_points_or_edges
zwei Punkte oder zwei Kanten

## takes_edges
zwei oder mehr Kanten

## takes_one_straight_edge
eine gerade Kante

## takes_arcs
zwei oder mehr Bögen

## takes_two_edges
zwei Kanten

## takes_one_edge
eine Kante

## takes_one_arc
einen Bogen

## takes_one_curve
einen Bogen oder Spline

## no_face_relation
die zwei Flächen müssen eine Kante teilen, die Seitenkanten der zweiten Fläche müssen gleichartig sein (beide gerade oder beide gekrümmt), und beide Paare von Seitenkanten müssen dieselbe Beziehung verlangen

## stops_edit
count: n
one: {names} verhindert diese Bearbeitung.
other: {names} verhindern diese Bearbeitung.

## now_straight
{edge} ist jetzt gerade

## points_kept_place
count: n
one: {n} Punkt behielt seinen Platz: Er ist gesperrt.
other: {n} Punkte behielten ihren Platz: Sie sind gesperrt.

## removed_item
{relation} ({reason})

## removed_no_longer_fit
count: n
one: {n} Beziehung wurde entfernt, da sie nicht mehr passt: {relations}.
other: {n} Beziehungen wurden entfernt, da sie nicht mehr passen: {relations}.

## broke_to_edit
{relations} aufgehoben, um die Bearbeitung auszuführen: {names}.

## relation_exists
Diese Beziehung besteht bereits.

## holds_already
Sie ist bereits erfüllt.

## pick_to_lock
Wählen Sie zuerst die zu sperrenden Punkte, Kanten, Flächen oder Blöcke.

## refused
{step} wurde abgelehnt: {reason}

## refused_setting_hint
{step} wurde abgelehnt: {reason} (Unter Einstellungen > Bearbeiten kann Alt Beziehungen aufheben.)

## refused_alt_hint
{step} wurde abgelehnt: {reason} Halten Sie Alt, um sie aufzuheben.

## stopped_where_allowed
Angehalten, wo die Beziehungen es erlauben. {refusal}

## swapped_roles
{reference} kann sich nicht bewegen, um sie zu erfüllen, also bleibt sie und {follower} folgt.

## corner_moved_by
{corner} um {distance} {unit}

## corners_moved
count: n
one: Die Beziehungen haben die Blockecke {moves} verschoben.
other: Die Beziehungen haben die Blockecken {moves} verschoben.

## kind_takes_pick_first
{relation} braucht {picks}: Wählen Sie diese zuerst.

## added
Beziehung {relation} hinzugefügt.

## locked_in_place
An Ort und Stelle gesperrt: {elements}.

## locked
Gesperrt: {elements}.

## unlocked
Entsperrt: {elements}.

## anchored
Verankert: {points}.

## released
Gelöst: {points}.

## nothing_to_anchor
Wählen Sie zuerst Punkte, die noch nicht verankert sind.

## nothing_to_release
Wählen Sie zuerst verankerte Punkte.

## takes_straight_edges_or_arcs
zwei oder mehr gerade Kanten oder Bögen

## takes_one_face
eine Fläche

## takes_faces
zwei oder mehr Flächen

## takes_two_faces
zwei Flächen

## face_not_closed
Fläche {face} hat weniger als drei Ecken

## face_named_twice
eine Fläche ist doppelt genannt

## face_projected
Fläche {face} hat eine auf Geometrie projizierte Kante, deren Oberfläche erst nach blockMesh bekannt ist

## face_too_stretched
Fläche {face} würde sich auf {ratio}:1 strecken, über die Grenze von {limit}:1

## face_too_pinched
Fläche {face} würde sich auf eine Ecke von {angle}° schließen, unter die Grenze von {limit}°

## stops_edit_because
count: n
one: {names} verhindert diese Bearbeitung: {reasons}. Die Grenzen, wie weit eine Flächeninhaltsbeziehung eine Fläche umformen darf, stehen unter Einstellungen > Bearbeiten.
other: {names} verhindern diese Bearbeitung: {reasons}. Die Grenzen, wie weit eine Flächeninhaltsbeziehung eine Fläche umformen darf, stehen unter Einstellungen > Bearbeiten.
