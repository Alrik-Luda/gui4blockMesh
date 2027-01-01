# Prüfung

Befunde der Prüfungen, die vor einem Export über das Modell laufen.

## no_blocks
Es gibt keinen Block, der geschrieben werden kann; blockMesh braucht mindestens einen.

## diagonal_collapse
Block {block} lässt eine Ecke auf die diagonal gegenüberliegende Ecke einer Fläche
zusammenfallen; gültig ist nur das Zusammenfallen auf eine benachbarte Ecke.

## block_not_writable
Block {id} verwendet einen gelöschten Punkt und wird aus der Datei ausgelassen.

## broken_block
Block {id} hat eine Linie, Fläche oder einen Punkt verloren, die nicht neu gezeichnet wurden;
er wird aus seinen Eckpunkten geschrieben.

## broken_face
Fläche {id} hat eine Linie oder einen Punkt verloren, die nicht neu gezeichnet wurden.

## face_not_used_by_block
Fläche {id} ist projiziert oder überstrichen, aber kein Block verwendet sie; blockMesh bekommt sie nicht.

## point_name_invalid
Der Name von Punkt {id} ist kein gültiges, eindeutiges Wort; stattdessen wird sein Index
verwendet.

## block_name_invalid
Der Name `{name}` von Block {block} ist kein gültiges, eindeutiges Wort; er wird ausgelassen.

## block_zone_invalid
Die Zone `{zone}` von Block {block} ist kein gültiges Wort; sie wird ausgelassen.

## patch_name_invalid
Der Patch-Name `{patch_name}` ist kein gültiges Dictionary-Wort.

## unknown_geometry
`project` verweist auf die nicht definierte Geometrie `{name}`.

## external_geometry_units
Die Geometrie `{geometry}` bleibt in ihren ursprünglichen Einheiten und wird nicht
umgerechnet; ein Export mit anderem scale verschiebt sie gegenüber dem Netz.

## patch_face_not_writable
Fläche {face_id} von Patch `{patch_name}` gehört zu keinem schreibbaren Block und wird
ausgelassen.

## face_in_two_patches
Fläche {face_id} steht in den Patches `{other}` und `{patch_name}`; blockMesh scheitert an
einer Fläche, die schon zu einem anderen Patch gehört.

## internal_face_in_patch
Fläche {face_id} von Patch `{patch_name}` liegt zwischen zwei Blöcken; blockMesh scheitert
an einer inneren Fläche in einem Patch.

## merge_pair_unknown_patch
`mergePatchPairs` nennt den fehlenden Patch `{name}`.

## zero_rotation_axis
Patch `{patch_name}` hat eine rotationale Transformation mit einer Achse der Länge null.

## steep_grading
In Block {block} unterscheiden sich benachbarte Zellen entlang x{direction} in der Größe um
den Faktor {steepest}; mehr Zellen oder ein kleineres Verhältnis halten es unter {limit}.

## cell_size_jump
Die Zellgröße springt um den Faktor {factor} von Block {smaller} zu Block {larger} an Punkt
{point}; eine Gradierung zur gemeinsamen Fläche hin oder mehr Zellen in Block {larger}
glätten es.

## couples_written
{couples} nach `{file}` geschrieben: Führen Sie nach blockMesh createNonConformalCouples aus,
und geben Sie den Feldern `#includeEtc "caseDicts/setConstraintTypes"`, damit die
gekoppelten Patches ihre Bedingungen bekommen.

## inside_out_block
Block {block} ist umgestülpt: Seine Ecken sind linkshändig geordnet. Tauschen Sie die
ersten vier Ecken mit den letzten vier, oder kehren Sie beide Schleifen um.

## unused_point
Punkt {point} wird von keinem Block verwendet; blockMesh übergeht ihn.

## duplicate_point_on_patch
Die Punkte {first_point} und {second_point} liegen an derselben Stelle auf Patch-Flächen;
sie bleiben getrennt, wie an einem nicht-konformen Interface.

## duplicate_point
Die Punkte {first_point} und {second_point} liegen an derselben Stelle; Blöcke, die den einen
verwenden, sind nicht mit Blöcken verbunden, die den anderen verwenden.

## two_dimensional_cells
Block {block} liegt zwischen zwei empty- oder wedge-Flächen, hat aber {n_cells} Zellen quer
dazu; ein 2D-Netz braucht genau 1.

## too_many_cells
Die Blöcke haben {n_cells} Zellen; so viele Punkte kann OpenFOAM nicht nummerieren. Verringern
Sie die Zellanzahlen.

## arc_point_on_line
Der Bogen der Kante {name} hat seinen Punkt auf der Linie der Kante; blockMesh bricht ab
("lies on the line of edge"). Verschieben Sie den Punkt von der Linie weg.

## arc_angle_not_positive
Der Bogen der Kante {name} dreht um {angle_deg}°; OpenFOAM 14 nimmt nur Winkel über 0 (drehen
Sie mit der entgegengesetzten Achse in die andere Richtung).

## arc_zero_axis
Der Bogen der Kante {name} hat eine Achse der Länge null; er lässt sich nicht bauen.

## arc_full_turn
Der Bogen der Kante {name} dreht um {angle_deg}°, eine volle Umdrehung oder mehr.

## arc_axis_along_edge
Der Bogen der Kante {name} hat seine Achse entlang der Kante, also macht blockMesh eine
gerade Linie daraus.

## curve_is_a_point
Alle Punkte der gekrümmten Kante {name} liegen an einer Stelle; blockMesh stürzt daran ab.

## curve_points_coincide
Zwei benachbarte Punkte der gekrümmten Kante {name} fallen zusammen.

## cyclic_cells_do_not_meet
count: n
one: Ein Netzpunkt auf den Kanten von `{name}` hat kein Gegenstück auf `{partner_name}`, obwohl die beiden gekoppelt sind. blockMesh nimmt das hin, aber checkMesh lehnt das Netz ab, und Löser koppeln Zellen, die sich nicht gegenüberliegen: Geben Sie beiden Seiten die gleichen Zellen, Gradierungen und Kurven.
other: {n} Netzpunkte auf den Kanten von `{name}` haben kein Gegenstück auf `{partner_name}`, obwohl die beiden gekoppelt sind. blockMesh nimmt das hin, aber checkMesh lehnt das Netz ab, und Löser koppeln Zellen, die sich nicht gegenüberliegen: Geben Sie beiden Seiten die gleichen Zellen, Gradierungen und Kurven.

## wedge_oblique
Der wedge-Patch `{patch}` liegt an keiner Koordinatenebene an, und OpenFOAM 14 bricht daran
ab. Drehen Sie das Netz so, dass der Keil gleichmäßig zu beiden Seiten der xy-, xz- oder
yz-Ebene liegt.

## wedge_in_coordinate_plane
Der wedge-Patch `{patch}` liegt in einer Koordinatenebene, und OpenFOAM 14 bricht daran ab.
Die beiden wedge-Patches müssen gleichmäßig zu beiden Seiten dieser Ebene liegen, jeder um
den halben Keilwinkel gedreht.

## face_of_many_blocks
Die Blöcke {blocks} haben alle die Fläche zwischen den Punkten {points}. Eine Fläche verbindet
höchstens zwei Blöcke; bei einem dritten bricht blockMesh ab oder macht ein
Netz, das checkMesh ablehnt.

## wedge_not_flat
Der wedge-Patch `{patch}` ist keine Ebene. Seine Zellen drehen sich dann nicht gleichmäßig um
die Achse, und checkMesh lehnt das Netz ab.

## merge_pair_apart
`mergePatchPairs` führt `{first_patch}` mit `{second_patch}` zusammen, aber die beiden liegen
nicht aufeinander: blockMesh lässt die Blöcke unverbunden oder bricht mit einem
Gleitkommafehler ab.

## curve_of_no_block
Die gekrümmte Kante {name} liegt an keinem Block; blockMesh bekommt sie nicht.

## curve_turns_back
Die gekrümmte Kante {name} kehrt an einem ihrer Punkte in sich zurück; prüfen Sie deren
Reihenfolge.

## mapped_internal_no_offset
Patch `{name}` (mappedInternal) tastet an seinen eigenen Flächen ab: Geben Sie ihm einen
Versatz in das Netz hinein (einen negativen Abstand entlang der äußeren Normalen).

## neighbour_is_itself
Patch `{name}` nennt sich selbst als Nachbarn; OpenFOAM 14 bricht daran ab.

## neighbour_missing
Patch `{name}` ({patch_type}) nennt den fehlenden Nachbarn `{partner_name}`.

## mapped_face_count_mismatch
Patch `{name}` mappt von `{partner_name}`, der {n_partner_faces} Netzflächen gegen seine
{n_own_faces} hat; ohne einen Eintrag `method` nimmt OpenFOAM 14 die Patches als konform an
(geben Sie `method intersection` für nicht-konforme an).

## neighbour_type_differs
Patch `{name}` ist {patch_type} mit dem Nachbarn `{partner_name}`, der {partner_type} ist;
der Nachbar eines cyclic muss ebenfalls cyclic sein (OpenFOAM 14 bricht daran ab).

## neighbour_type_uncoupled
Patch `{name}` ist {patch_type}, aber sein Nachbar `{partner_name}` ist {partner_type};
beide Seiten haben normalerweise denselben Typ.

## neighbour_names_other
Patch `{name}` nennt `{partner_name}` als seinen Nachbarn, aber dieser nennt
`{partner_neighbour}`; OpenFOAM 14 warnt davor.

## cyclic_face_count_mismatch
Die cyclic-Patches `{name}` und `{partner_name}` haben {n_own_faces} und {n_partner_faces}
Netzflächen; ein cyclic koppelt seine Flächen eins zu eins, also müssen die Zellanzahlen
auf beiden Seiten übereinstimmen.

## couple_name_invalid
Der Name `{name}` der nicht-konformen Kopplung ist leer, doppelt vergeben oder kein
Dictionary-Wort.

## couple_with_itself
Die nicht-konforme Kopplung `{name}` koppelt `{patch}` mit sich selbst.

## couple_patch_missing
Die nicht-konforme Kopplung `{name}` nennt den fehlenden Patch `{side}`;
createNonConformalCouples bricht daran ab.

## couple_patch_coupled
Die nicht-konforme Kopplung `{name}` verwendet `{side}`, der bereits {patch_type} ist; die
ursprünglichen Patches einer Kopplung sind normalerweise einfach patch oder wall.

## couple_zero_axis
Die nicht-konforme Kopplung `{name}` hat eine rotationale Transformation mit einer Achse der
Länge null.

## twisted_block
Block {block} ist verdreht: {n_negative} seiner {n_measured} Ecken sind linkshändig.

## twisted_block_reported
count: n
one: Block {block} ist verdreht: {n} seiner Flächen zeigt nach innen. blockMesh bricht daran ab, außer checkBlockFaceOrientation ist aus.
other: Block {block} ist verdreht: {n} seiner Flächen zeigen nach innen. blockMesh bricht daran ab, außer checkBlockFaceOrientation ist aus.

## incompatible_transforms
Patch `{own_name}` und sein Nachbar `{neighbour_name}` haben unverträgliche
Transformationen ({own_transform} gegen {neighbour_transform}); OpenFOAM 14 bricht daran ab.
Verwenden Sie "Beide Seiten koppeln" im Patch-Editor, um dem Nachbarn die umgekehrte zu geben.

## cyclic_geometry_mismatch
Die Patches `{own_name}` und `{neighbour_name}` sind geometrisch nicht ähnlich genug, um
gekoppelt zu werden: Die Transformation ({transform}) trägt den Mittelpunkt von
`{neighbour_name}` {distance} von dem von `{own_name}` weg, mehr als die Längenskala des
Patches ({length_scale}) mal die Abgleichtoleranz ({tolerance}). OpenFOAM 14 bricht daran
ab; prüfen Sie die Flächen der beiden Patches und die Transformation.

## grading_ratio_invalid
Block {block} hat die Gradierung {ratio}; Expansionsverhältnisse müssen positive Zahlen
sein.

## grading_segment_invalid
Block {block} hat das Gradierungssegment ({length_share} {cell_share} {ratio}); seine Anteile
und sein Expansionsverhältnis müssen positive Zahlen sein.

## grading_segment_empty
Block {block} hat ein Gradierungssegment entlang x{direction}, das keine seiner {n_cells}
Zellen bekommt; mehr Zellen oder ein größerer Zellanteil geben ihm mindestens eine.

## shared_edge_cells
Die Blöcke {first_block} und {other_block} teilen die Kante zwischen den Punkten {low_point}
und {high_point}, geben ihr aber {first_cells} und {other_cells} Zellen; blockMesh wird mit
inkonsistenten Punktlagen scheitern.

## shared_edge_grading
Die Blöcke {first_block} und {other_block} teilen die Kante zwischen den Punkten {low_point}
und {high_point}, geben ihr aber verschiedene Gradierungen; blockMesh wird mit
inkonsistenten Punktlagen scheitern.

## sweep_fraction_outside
Die Sweep-Fläche {face} kann nicht vernetzt werden: Ihr Drehanteil {fraction} liegt außerhalb
von 0 bis 1.

## sweep_face_collapsed
Die Sweep-Fläche {face} kann nicht vernetzt werden: Sie ist zusammengefallen; sweep braucht
eine Fläche mit vier Punkten.

## unassigned_faces_to_default_patch
{outer_faces} ohne Patch, die in den Standard-Patch `{patch}` kommen.

## unassigned_faces_to_default_faces
{outer_faces} ohne Patch, die in den automatischen Patch `defaultFaces` von blockMesh kommen
(Typ empty).

## symmetry_plane_not_planar
Der symmetryPlane-Patch {patch} ist keine Ebene, was blockMesh ablehnt; teilen Sie ihn in
ebene Patches oder machen Sie ihn zu einem symmetry-Patch.

## high_aspect_ratio
Zellen von Block {block} sind {ratio}-mal länger als breit, mehr als die {limit}, die
checkMesh annimmt; flachere Gradierung oder mehr Zellen entlang ihrer langen Seite senken es.
