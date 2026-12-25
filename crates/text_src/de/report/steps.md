# Schritte

Hinweise des Schrittbaums und die Gründe, warum ein Schritt nicht ausgeführt wird.

## not_in_tree
{tool} wurde nicht ausgeführt: Es kann kein Schritt des Schrittbaums sein.

## missing
Nicht ausgeführt: Es fehlt {steps}.

## step_with_number
Schritt {number} ({step})

## suppressed_by_hand
Von Hand unterdrückt.

## refused
Nicht ausgeführt: {reason}

## suppressed
Schritt {number} unterdrückt.

## suppressed_with
count: n
one: Schritt {number} unterdrückt und mit ihm {n} Schritt, der ihn braucht.
other: Schritt {number} unterdrückt und mit ihm {n} Schritte, die ihn brauchen.

## unsuppressed
Schritt {number} wird wieder ausgeführt.

## unsuppressed_with
count: n
one: Schritt {number} wird wieder ausgeführt und mit ihm {n} Schritt, der ihn braucht.
other: Schritt {number} wird wieder ausgeführt und mit ihm {n} Schritte, die ihn brauchen.

## steps_lost
count: n
one: {n} späterer Schritt lässt sich nicht mehr ausführen; der Schrittbaum sagt, warum.
other: {n} spätere Schritte lassen sich nicht mehr ausführen; der Schrittbaum sagt, warum.

## not_changed
Schritt {number} wurde nicht geändert: {reason}

## moved_outside
In der Datei verschoben, außerhalb des Programms: {points}.

## read
count: n
one: {n} Schritt gelesen.
other: {n} Schritte gelesen.

## read_changed
Die Datei wurde außerhalb des Programms geändert: {changes}. Die Schritte folgen ihr.

## changed_moved
count: n
one: {n} Punkt verschoben
other: {n} Punkte verschoben

## changed_new
count: n
one: {n} neuer Schritt für Hinzugefügtes
other: {n} neue Schritte für Hinzugefügtes

## changed_gone
count: n
one: {n} Schritt unterdrückt, weil das von ihm Erzeugte fehlt
other: {n} Schritte unterdrückt, weil das von ihnen Erzeugte fehlt

## changed_values
andere Werte

## read_not_followed
Die Datei wurde außerhalb des Programms so geändert, dass die Schritte noch nicht folgen können. Sie ist geöffnet, wie sie ist, ohne die {n} Schritte, die sie enthielt.

## read_unreadable
Die Schritte in der Datei lassen sich nicht lesen ({reason}). Sie ist geöffnet, wie sie ist, ohne sie.

## reason_line
`{line}`

## reason_version
sie stammen aus einer neueren Version

## makes_vertex
Erzeugt {point}.

## makes_edge
Verbindet {points}.

## makes_face
Erzeugt die Fläche durch {points}.

## makes_block
Erzeugt den Block mit den Ecken {points}.

## extrudes
Extrudiert {faces}.

## partly
Für {n} von {n_all} ausgeführt; die übrigen sind weg oder liegen jetzt zwischen zwei Blöcken.

## moves
Verschiebt {elements}: {axes}.

## axis_by
{axis} um {value}

## axis_to
{axis} auf {value}

## axis_onto
{axis} auf {point}

## rotates
Dreht {elements} um {angle}° um {axis}.

## scales
Skaliert {elements} mit {factors}.

## deletes
Löscht {elements} und alles, was darauf aufbaut.

## removed_before
Nicht ausgeführt: Was er braucht, wurde gelöscht von {steps}.

## revolves
Rotiert {elements} um die Achse; Segmente: {segments}.

## mirrors
Spiegelt {elements}.

## copies
Macht {copies} von {elements}.

## cuts
Macht {cuts} durch den Blockring an der Kante.

## splits
Trennt das Netz entlang der Ebene in {name}_a und {name}_b.

## joins
Verbindet zwei Blöcke und mit ihnen die anderen Paare entlang des Schnitts.

## merges
Führt {elements} zusammen.

## no_direction
Eine Richtung braucht eine Komponente, die nicht 0 ist.

## edge_point_gone
die Kante hat diesen Punkt nicht mehr

## edge_is_no_arc
die Kante ist kein Bogen mehr

## edge_in_no_block
die Kante gehört zu keinem Block

## length_not_positive
eine Länge muss größer als 0 sein

## shapes
Formt {edges}: {shape}.

## projects
Projiziert {edges} auf {geometry}.

## shapes_edge
Gibt der Kante ihre Form: {shape}. Ihre Punkte gehen mit, wenn ein früherer Schritt die Kante verschiebt.

## inserts_point
Fügt der Kurve der Kante einen Punkt hinzu.

## removes_point
Nimmt einen Punkt aus der Kurve der Kante.

## flips_arc
Klappt den Bogen der Kante auf die andere Seite.

## removes_points
Nimmt Kontrollpunkte aus {edges}.

## copies_shape
Gibt den anderen Kanten ihrer Richtung die Form der Kante.

## grades_edge
Gradiert die Kante in jedem Block, der sie nutzt: {grading}.

## sets_cells
Setzt die Zellen eines Blocks und der Blöcke, die Kanten mit ihm teilen: {settings}.

## sets_count
{count} in {direction}

## sets_grading
Gradierung von {direction}

## sets_edge_gradings
count: n
one: Gradierung von {n} Kante
other: Gradierung von {n} Kanten

## sets_length
Macht den Block in {direction} {length} lang.

## not_mixed
Kontrollpunkte passen nicht mit Punkten oder Referenzen in einen Schritt. Wählen Sie sie allein aus.

## no_reference_named
es gibt keine Referenz namens {name}

## no_reference_from_these
woraus sie entsteht, ergibt keine Ebene oder Achse mehr

## references_have_no_size
eine Ebene oder Achse hat keine Größe zum Skalieren

## faces_are_internal
die Flächen liegen inzwischen zwischen zwei Blöcken

## name_taken
der Name {name} ist vergeben

## assigns
Legt {elements} in das Patch {name}.

## assigns_new
Erzeugt das Patch {name} aus {elements}.

## unassigns
Nimmt {elements} aus ihren Patches.

## groups
Legt {patches} in die Gruppe {group}.

## edits_patch
Setzt Name, Typ und Gruppen des Patches {name}.

## edits_default_patch
Setzt Name und Typ des Standard-Patches.

## deletes_patch
Löscht das Patch {name}; seine Flächen gehen in das Standard-Patch.

## puts_into_region
Legt {elements} in die Region {name}.

## takes_out_of_region
Nimmt {elements} aus ihren Regionen.

## makes_reference
Erzeugt die Referenz {name}. Sie folgt dem, woraus sie entsteht.

## adds_geometry
Fügt die Geometrie {name} hinzu, auf die projiziert werden kann.

## inserts_template
Fügt die Vorlage {template} ein.

## reorders
Ordnet die Ecken von {elements} so, dass x1 und x2 wie eingestellt verlaufen.

## turns_right_side_out
Stülpt {elements} richtig herum.

## snaps
Verschiebt die Punkte von {elements} geradewegs auf {plane}.

## adds_relations
Fügt {relations} hinzu. Was nach dem Pfeil steht, folgt.

## sets_relation_value
Setzt {relation} auf {value}.

## swaps_roles
Vertauscht die Rollen: {relation}.

## flips_relation
Lässt {relation} andersherum gelten.

## solves_relation
Lässt {relation} wieder gelten.

## removes_relations
Entfernt {relations}.

## keeps_on_plane
Verschiebt {elements} auf die Ebene {plane} und hält sie dort.

## locks_in_place
Sperrt {elements} an Ort und Stelle.

## locks
Sperrt {elements}: {axes}.

## unlocks
Entsperrt {elements}.

## anchors
Verankert {elements}: Keine Beziehung verschiebt sie.

## releases
Löst die Anker ({elements}): Beziehungen können die Punkte wieder verschieben.

## sets_couple
Koppelt die Patches {owner} und {neighbour} als {name}.

## removes_couple
Entfernt die Kopplung {name}.

## no_such_relation
diese Beziehung gibt es nicht

## nothing_to_swap
ihre Rollen lassen sich nicht vertauschen

## nothing_to_flip
sie gilt nur auf eine Weise

## no_couple_named
es gibt keine Kopplung namens {name}

## moved_along
Die Beziehungen haben {corners} mitverschoben.

## variable_used
{step} benutzt sie

## of_file
{number} der geöffneten Datei
