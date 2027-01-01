# Geometrie

Lesen der Oberflächen von Geometrieeinträgen.

## no_extension
eine Datei ohne Endung wird nicht gelesen (STL und OBJ schon)

## format_not_read
`.{extension}`-Dateien werden noch nicht gelesen (STL und OBJ schon)

## at_line
Zeile {line}: {problem}

## obj_point_coordinates
ein Punkt braucht drei Koordinaten

## obj_not_face_corner
`{token}` ist keine Flächenecke

## obj_no_point
es gibt keinen Punkt {number}

## obj_no_point_of
es gibt keinen Punkt {corner}: die Datei hat {n_points}

## stl_too_short
ein binäres STL beginnt mit {n_prefix_bytes} Bytes Kopf und Dreieckszahl; die Datei hat
{n_bytes}

## stl_count_mismatch
der Kopf nennt {n_triangles} Dreiecke, die Datei enthält {n_held}

## stl_no_triangles
die Datei hat keine Dreiecke

## stl_extra_bytes
{n_extra} Bytes nach dem letzten der {n_triangles} Dreiecke blieben ungelesen.

## stl_corner_not_finite
Dreieck {triangle} hat eine Ecke, die keine endliche Zahl ist

## stl_vertex_coordinates
ein Eckpunkt braucht drei Koordinaten

## stl_facet_too_many
eine Facette hat mehr als drei Eckpunkte

## stl_facet_vertices
eine Facette hat {n} Eckpunkte statt drei

## stl_ends_in_facet
die Datei endet innerhalb einer Facette

## stl_no_facets
die Datei hat keine Facetten

## box_corners_not_finite
seine Ecken sind keine endlichen Zahlen

## box_min_above_max
sein `min` {min} liegt in einer Richtung über seinem `max` {max}

## radius_not_positive
sein Radius {radius} ist keine positive Zahl

## cylinder_points_same
sein `point1` und `point2` sind derselbe Punkt

## plane_normal_zero
seine Normale hat die Länge null

## not_a_coordinate
`{token}` ist keine Koordinate

## obj_only_lines
die Datei hat Linien, aber keine Flächen: sie beschreibt eine Kurve, keine Oberfläche

## obj_no_faces
die Datei hat keine Flächen

## obj_relative_corners
Die Datei zählt einige Flächenecken vom letzten Punkt rückwärts (negative Zahlen), was
OpenFOAM 14 nicht liest.

## stl_binary_solid_header
Die Datei ist ein binäres STL, dessen Kopf mit `solid` beginnt: OpenFOAM 14 hält eine solche
Datei für ASCII und scheitert daran. Ändern Sie den Kopf, oder speichern Sie sie als ASCII.

## keyword_missing
sein `{keyword}` fehlt

## keyword_not_number
sein `{keyword}` `{written}` ist keine Zahl

## keyword_not_vector
sein `{keyword}` `{written}` sind nicht drei Zahlen in Klammern

## box_not_two_points
sein `box` `{written}` sind nicht zwei Punkte in Klammern

## box_and_min_max
er hat sowohl `box` als auch `min`/`max`; OpenFOAM 14 nimmt eines davon

## box_missing
er hat weder `box` noch `min` und `max`

## plane_values_missing
seine `{form}`-Werte fehlen, sowohl im Eintrag als auch in einem Unter-Dictionary `{form}Dict`

## plane_type_unknown
sein `planeType` `{other}` ist keiner von planeEquation, embeddedPoints und pointAndNormal

## plane_form_unclear
er braucht `planeType`, oder die Schlüsselwörter genau einer Form: `point` und `normal`;
`point1`, `point2` und `point3`; oder `a`, `b`, `c` und `d`

## file_empty
sein `file` ist leer

## scale_and_units
er hat sowohl `scale` als auch `units`; OpenFOAM 14 nimmt eines davon

## units_unknown
sein `units` `{written}` ist keine bekannte Länge

## scale_not_positive
sein scale {scale} ist keine positive Zahl

## not_added
Nicht hinzugefügt: {problem}.

## not_added_copy_failed
Nicht hinzugefügt: {file} konnte nicht kopiert werden: {error}.

## not_surface_file
{file} ist keine STEP-, STL- oder OBJ-Datei

## file_name_taken
eine andere {file_name} liegt bereits in {folder}; benennen Sie eine davon um

## geometry_unreadable
Das Lesen der Geometrie ist fehlgeschlagen; keine Oberfläche wird angezeigt.

## geometry_added
Geometrie `{name}` hinzugefügt.

## file_copied
{file} wurde nach {copy} kopiert.

## read
Geometrie: {n_shown} von {entries} angezeigt.

## read_triangles
Geometrie: {n_shown} von {entries} angezeigt, {triangles} aus dem Case gelesen.

## read_problems
Geometrie: {n_shown} von {entries} angezeigt; {problems} in den Meldungen.

## read_triangles_problems
Geometrie: {n_shown} von {entries} angezeigt, {triangles} aus dem Case gelesen; {problems} in
den Meldungen.

## not_shown
Geometrie `{name}` wird nicht angezeigt: {problem}.

## no_file_chosen
keine Datei gewählt

## found_elsewhere
Geometrie `{name}`: {file} liegt in {folder}, aber OpenFOAM 14 sucht in {expected} (es liest
constant/triSurface nur, solange der Case keinen Ordner constant/geometry hat), also wird
blockMesh sie nicht finden. Sie wird hier trotzdem angezeigt.

## file_missing
{path} existiert nicht; blockMesh bricht ab, wenn es sie nicht findet

## not_in_case
das Dictionary liegt in keinem Case-Ordner, also kann {file} nicht gesucht werden (ein Case
hat sie in constant/geometry)

## file_unreadable
{file} konnte nicht gelesen werden: {error}

## file_note
Geometrie `{name}`, {file}: {note}

## file_read
Geometrie `{name}`: {file} ({format}, {triangles}) aus {folder} gelesen.

## step_not_step
sie beginnt nicht wie eine STEP-Datei (`ISO-10303-21`)

## step_empty
sie enthält keine Elemente

## step_no_solid
sie enthält keine Volumenkörper oder Flächen, nur Kurven, Punkte oder eine Zeichnung

## step_nothing_converted
keine der Flächen in {file} ließ sich umwandeln

## nothing_read
{file} konnte nicht gelesen werden

## name_taken
Es gibt schon eine Geometrie `{name}`.

## faces_missing
{faces} ließen sich nicht umwandeln; an ihrer Stelle ist ein Loch.

## file_converted
{file} wurde in {copy} umgewandelt.
