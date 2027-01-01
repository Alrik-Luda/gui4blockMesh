# Meldungen

_Erzeugt für gui4blockMesh 0.4.1_

<!-- Generated from the help texts by a test (src/user_docs.rs); do not edit by hand.
Rewrite with `GUI4BLOCKMESH_UPDATE_DOCS=1 cargo test -p gui4blockmesh user_docs`. -->

Jede Meldung, die eine Erklärung hat: warum sie erscheint, was blockMesh oder OpenFOAM tun würde, und wie sie zu beheben ist. Die Meldungsleiste öffnet dieselbe Erklärung für die Meldung unter dem Zeiger.

## Blöcke

<a id="report-blocks-faces_not_closed"></a>
### Die Flächen schließen keine Hülle

Für einen Block aus einer Hülle muss jede Kante zu genau zwei der gewählten Flächen gehören. Wählen Sie die fehlenden Flächen, oder lassen Sie die überzähligen weg.

<a id="report-blocks-faces_touch_at_point"></a>
### Die Flächen berühren sich nur in einem Punkt

Flächen, die sich nur an einer Ecke berühren, haben keinen Block zwischen sich. Wählen Sie Flächen, die einander gegenüberliegen oder eine Kante teilen.

<a id="report-blocks-first_cell_too_large"></a>
### Die erste Zelle ist größer als die Zellen einer gleichmäßigen Teilung

Zu einer Wand hin zu verfeinern macht die Zellen dort kleiner als im Kern. Eine erste Zelle, die größer als bei gleichmäßiger Teilung ist, lässt nichts zum Hineinwachsen. Geben Sie eine kleinere erste Zelle ein, oder geben Sie der Richtung weniger Zellen.

<a id="report-blocks-linked_need_same_cells"></a>
### Zwei Richtungen dieses Blocks sind verbunden und brauchen dieselbe Zellanzahl

Über die Nachbarblöcke herum führt eine Richtung dieses Blocks zu einer anderen zurück. Kanten, die so verbunden sind, müssen dieselbe Zellanzahl haben, also ändern Sie beide zusammen.

<a id="report-blocks-linked_need_same_grading"></a>
### Zwei Richtungen dieses Blocks sind verbunden und brauchen dieselbe Gradierung

Wie bei Zellanzahlen müssen über die Nachbarblöcke verbundene Kanten gleich gradiert sein. Geben Sie beiden Richtungen dieselbe Gradierung.

<a id="report-blocks-needs_eight_points"></a>
### Block erstellen braucht nichts, acht Punkte oder Flächen ausgewählt

Ein Block entsteht aus acht Ecken, aus Flächen oder aus nichts (ein Quader am Platzierungspunkt). Siehe [Block](reference.md#command-create-block) (`Alt+B`).

<a id="report-blocks-needs_facing_faces"></a>
### Block erstellen braucht zwei gegenüberliegende Flächen oder eine geschlossene Hülle

Zwei Flächen ergeben den Block zwischen ihnen; fünf oder sechs Flächen, die eine Hülle schließen, ergeben den Block darin. Siehe [Block](reference.md#command-create-block) (`Alt+B`).

<a id="report-blocks-not_a_block"></a>
### Die Ecken ergeben keinen richtigen Block

Der Block wäre flach, verdreht oder umgestülpt. Prüfen Sie, dass die acht Punkte die Ecken eines Quaders sind und keine davon an derselben Stelle liegen.

<a id="report-blocks-quads_share_corners"></a>
### Die zwei Vierecke teilen Ecken, aber keine Kante

Zwei Vierecke mit gemeinsamer Kante ergeben einen Keil; teilen sie zwei Ecken, die keine Kante bilden, falten sie sich übereinander und ergeben keinen Block.

<a id="report-blocks-refine_both_walls_needs_cells"></a>
### Beide Wände zu verfeinern braucht mehr Zellen

Jede Wand und der Kern bekommen eigene Zellen, also braucht die Richtung mindestens die genannte Zahl. Erhöhen Sie ihre Zellanzahl im [Blockeditor](reference.md#edit_block-window).

<a id="report-blocks-refine_wall_needs_cells"></a>
### Eine Wand zu verfeinern braucht mehr Zellen

Die Wand und der Kern bekommen eigene Zellen, also braucht die Richtung mindestens die genannte Zahl. Erhöhen Sie ihre Zellanzahl im [Blockeditor](reference.md#edit_block-window).

<a id="report-blocks-select_one_block"></a>
### Block bearbeiten wirkt auf genau einen Block

Wählen Sie einen Block, oder wählen Sie alle seine Ecken aus; der Blockfilter ([Blöcke](reference.md#command-selection-filter_blocks) (`4`)) hilft.

<a id="report-blocks-shell_rule"></a>
### Eine Hülle ergibt nur als Quader oder Keil einen Block

Sechs Vierecke ergeben einen Quader; drei Vierecke und zwei Dreiecke einen Keil. Andere Hüllen haben kein Hexaeder darin.

<a id="report-blocks-two_faces_rule"></a>
### Zwei Flächen ergeben nur in bestimmten Anordnungen einen Block

Beide Flächen müssen Vierecke sein, voneinander getrennt oder mit gemeinsamer Kante für einen Keil, oder beide getrennte Dreiecke. Andere Paare haben kein Hexaeder zwischen sich.

## Prüfungen

<a id="report-check-arc_angle_not_positive"></a>
### Ein durch Winkel und Achse gegebener Bogen hat einen Winkel von 0° oder weniger

OpenFOAM 14 baut einen durch Winkel und Achse gegebenen Bogen nur für einen Winkel über 0°. In welche Richtung er dreht, ergibt sich aus der Achse: Um andersherum zu drehen, lassen Sie den Winkel positiv und kehren die Achse um.

Öffnen Sie die Kante im [Kanteneditor](reference.md#edit_edge-window) und geben Sie ihr einen positiven Winkel mit der entgegengesetzten Achse, oder stellen Sie auf "ein Punkt darauf" um.

<a id="report-check-arc_axis_along_edge"></a>
### Die Achse eines Bogens läuft entlang der Kante, also zeichnet blockMesh ihn gerade

Ein durch Winkel und Achse gegebener Bogen dreht um die Achse. Läuft die Achse entlang der Linie zwischen den Enden des Bogens, gibt es nichts zum Herumdrehen, und blockMesh macht die Kante gerade. Geben Sie die Achse im [Kanteneditor](reference.md#edit_edge-window) senkrecht zur Kante an, oder machen Sie die Kante mit [Gerade](reference.md#command-mesh-edge_straight) absichtlich gerade.

<a id="report-check-arc_full_turn"></a>
### Ein Bogen dreht einen vollen Kreis oder mehr

Eine Kante läuft von einem Punkt zu einem anderen, also läuft ein Bogen, der 360° oder mehr dreht, unterwegs an seinem eigenen Ende vorbei. Geben Sie ihm einen Winkel unter 360°, oder teilen Sie die Kurve auf zwei Kanten auf.

<a id="report-check-arc_point_on_line"></a>
### Der Punkt, durch den ein Bogen geht, liegt auf der geraden Linie zwischen seinen Enden

Drei Punkte auf einer Linie haben keinen Kreis durch sich, also bricht blockMesh mit "lies on the line of edge" ab. Das geschieht, wenn der Punkt eines Bogens auf die Linie verschoben wurde, oder die Enden so verschoben wurden, dass die Linie durch ihn läuft.

Verschieben Sie die Raute des Bogens mit [Verschieben](reference.md#command-transform-move) (`M`) von der Linie weg, setzen Sie im [Kanteneditor](reference.md#edit_edge-window) einen Radius, oder machen Sie die Kante mit [Gerade](reference.md#command-mesh-edge_straight) gerade.

<a id="report-check-arc_zero_axis"></a>
### Ein durch Winkel und Achse gegebener Bogen hat eine Achse der Länge null

Eine Achse der Länge null gibt keine Richtung zum Drehen vor, also lässt sich der Bogen nicht bauen. Geben Sie im [Kanteneditor](reference.md#edit_edge-window) eine Achse mit Länge ein, oder geben Sie den Bogen stattdessen durch einen Punkt darauf an.

<a id="report-check-block_name_invalid"></a>
### Der Name eines Blocks ist kein einzelnes Wort, oder ein anderer Block hat ihn

Blöcke können im Dictionary Namen tragen. Ein Name muss ein Wort sein, und keine zwei Blöcke dürfen einen teilen; ein unbrauchbarer Name wird aus der Datei ausgelassen. Sonst ändert sich nichts: Der Block wird wie zuvor geschrieben, ohne seinen Namen.

<a id="report-check-block_not_writable"></a>
### Ein Block verwendet einen Punkt, den es nicht mehr gibt

Der Block verweist auf einen Punkt, den es nicht mehr gibt, also kann er nicht geschrieben werden und wird aus der Datei ausgelassen. Löschen Sie den Block mit [Löschen](reference.md#command-edit-delete) (`Delete`) und bauen Sie ihn aus vorhandenen Punkten neu.

<a id="report-check-block_zone_invalid"></a>
### Der Regionsname eines Blocks ist kein einzelnes Wort

Die [Region](glossary.md#glossary-cell_zone) eines Blocks wird der Name einer Zellzone, muss also ein Wort sein. Der unbrauchbare Name wird aus der Datei ausgelassen. Geben Sie dem Block im [Blockeditor](reference.md#edit_block-window) oder mit [Region](reference.md#command-mesh-assign_region) (`Shift+P`) eine richtige Region.

<a id="report-check-broken_block"></a>
### Ein Block hat eine Kante, Fläche oder einen Punkt verloren und wird aus seinen Ecken geschrieben

Etwas, das der Block verwendete, wurde entfernt, ohne dass der Block neu gebaut wurde. Der Block wird weiterhin geschrieben, aus seinen acht Eckpunkten, also ist die Datei in Ordnung; in der Ansicht fehlt ihm aber vielleicht eine Kante oder Fläche. Bauen Sie die fehlenden Teile neu, oder löschen Sie den Block und erstellen Sie ihn erneut.

<a id="report-check-broken_face"></a>
### Eine Fläche hat eine Kante oder einen Punkt verloren

Etwas, das die Fläche verwendete, wurde entfernt. Bauen Sie die fehlende Kante neu, oder löschen Sie die Fläche und erstellen Sie sie mit [Fläche](reference.md#command-create-face) (`Alt+F`) erneut.

<a id="report-check-cell_size_jump"></a>
### Zellen ändern ihre Größe stark, wo zwei Blöcke sich treffen

Die Zellen jedes Blocks können gleichmäßig sein, aber wo zwei Blöcke sich treffen, können die Zellen auf einer Seite viel größer sein als auf der anderen. Die meisten Löser verlieren an einem solchen Sprung Genauigkeit.

Gradieren Sie die Zellen des größeren Blocks zur gemeinsamen Fläche hin, sodass sie bei der Größe ihrer Nachbarn beginnen, oder geben Sie dem größeren Block mehr Zellen. Beides wird im [Blockeditor](reference.md#edit_block-window) gesetzt.

<a id="report-check-couple_name_invalid"></a>
### Eine nicht-konforme Kopplung hat einen leeren, doppelten oder unbrauchbaren Namen

Jede Kopplung wird ein Eintrag von `createNonConformalCouplesDict`, und ihr Name wird Teil der Patch-Namen `<name>_on_<patch>`. Er muss ein einzelnes Wort sein, das keine andere Kopplung verwendet. Benennen Sie sie im [Fenster Nicht-konforme Kopplungen](reference.md#couples-window) um.

<a id="report-check-couple_patch_coupled"></a>
### Eine Seite einer nicht-konformen Kopplung hat bereits einen gekoppelten Typ

createNonConformalCouples fügt seine eigenen gekoppelten Patches neben den zwei ursprünglichen hinzu, die normalerweise einfach `patch` oder `wall` sind. Ein ursprünglicher, der bereits `cyclic` oder gemappt ist, würde doppelt gekoppelt. Geben Sie ihm im [Patch-Editor](reference.md#patch_editor-window) den Typ `patch` oder `wall`.

<a id="report-check-couple_patch_missing"></a>
### Eine nicht-konforme Kopplung nennt einen Patch, den es nicht gibt

createNonConformalCouples bricht ab, wenn es einen zu koppelnden Patch nicht findet. Der Patch wurde vielleicht außerhalb von gui4blockMesh umbenannt oder gelöscht. Wählen Sie für diese Seite im [Fenster Nicht-konforme Kopplungen](reference.md#couples-window) einen vorhandenen Patch, oder entfernen Sie die Kopplung.

<a id="report-check-couple_with_itself"></a>
### Eine nicht-konforme Kopplung hat auf beiden Seiten denselben Patch

Eine Kopplung verbindet zwei verschiedene Patches. Wählen Sie im [Fenster Nicht-konforme Kopplungen](reference.md#couples-window) für eine Seite einen anderen Patch.

<a id="report-check-couple_zero_axis"></a>
### Eine nicht-konforme Kopplung dreht um eine Achse der Länge null

Eine rotationale Transformation braucht eine Achse, um die sie dreht. Geben Sie im [Fenster Nicht-konforme Kopplungen](reference.md#couples-window) eine Achse mit Länge ein, oder lassen Sie sie aus der Geometrie ermitteln.

<a id="report-check-couples_written"></a>
### Der Export hat die nicht-konformen Kopplungen für createNonConformalCouples geschrieben

blockMesh baut die zwei Seiten jeder Kopplung als einfache Patches. Um sie zu koppeln, führen Sie nach blockMesh createNonConformalCouples aus; es liest das neben das blockMeshDict geschriebene Dictionary. Die Felder des Case brauchen außerdem `#includeEtc "caseDicts/setConstraintTypes"`, damit die neuen Patches ihre Bedingungen bekommen. Siehe das [Fenster Nicht-konforme Kopplungen](reference.md#couples-window).

<a id="report-check-curve_is_a_point"></a>
### Eine gekrümmte Kante hat keine Länge

Die Enden und alle Punkte dieser gekrümmten Kante liegen an derselben Stelle. Machen Sie eine Linie daraus oder rücken Sie ihre Enden auseinander.

<a id="report-check-curve_of_no_block"></a>
### Eine gekrümmte Kante gehört zu keinem Block

blockMesh bricht an einer gekrümmten Kante ab, die keine Kante eines Blocks ist. Der Export schreibt diese deshalb als Kommentar, den nur dieses Programm liest, oder lässt sie aus, wenn Kommentare abgeschaltet sind. Das geschieht, wenn die Blöcke an der Kante gelöscht wurden, oder solange eine Kante vor ihrem Block gezeichnet ist. Bauen Sie den Block, der sie benutzt, oder löschen Sie die Kante.

<a id="report-check-curve_points_coincide"></a>
### Zwei benachbarte Punkte einer gekrümmten Kante liegen aufeinander

Eine Kurve, die zweimal hintereinander durch dieselbe Stelle geht, hat dort keine Richtung, was ihr einen Knick oder eine Schleife geben kann. Verschieben Sie einen der Punkte, oder entfernen Sie ihn im [Kanteneditor](reference.md#edit_edge-window).

<a id="report-check-curve_turns_back"></a>
### Eine gekrümmte Kante kehrt an einem ihrer Punkte in sich zurück

Die Punkte der Kurve sind wahrscheinlich in falscher Reihenfolge, sodass sie an einem Punkt vorbeiläuft und zurückkommt. Zellen entlang einer solchen Kante falten sich. Prüfen Sie die Reihenfolge der Punkte im [Kanteneditor](reference.md#edit_edge-window), oder verteilen Sie sie gleichmäßig entlang der Kurve.

<a id="report-check-cyclic_cells_do_not_meet"></a>
### Die Zellen auf den beiden Seiten eines cyclic-Paars liegen sich nicht gegenüber

Ein `cyclic`-Paar koppelt die erste Zellfläche des einen Patches mit der ersten des anderen, und so weiter. Beide Seiten brauchen also die gleichen Netzpunkte, nur verschoben oder gedreht: gleich viele Zellen, die gleiche Gradierung und die gleichen Kurven auf entsprechenden Kanten. Bearbeiten Sie die Kanten einer Seite im [Kanteneditor](reference.md#edit_edge-window), oder machen Sie eine Seite mit [Linear](reference.md#command-mesh-linear_pattern) aus der anderen.

<a id="report-check-cyclic_face_count_mismatch"></a>
### Zwei cyclic-Patches haben verschieden viele Netzflächen

Ein `cyclic`-Patch koppelt jede seiner Flächen an eine Fläche seines Nachbarn, also brauchen beide Seiten gleich viele Netzflächen: Die Blockflächen auf jeder Seite müssen in gleich viele Zellen geteilt sein. Vergleichen Sie die [Zellanzahlen](glossary.md#glossary-cell_count) der Blöcke auf beiden Seiten im [Blockeditor](reference.md#edit_block-window) und gleichen Sie sie an. Können die Flächen nicht übereinstimmen, koppeln Sie die Seiten stattdessen nicht-konform.

<a id="report-check-cyclic_geometry_mismatch"></a>
### Die Transformation eines cyclic-Paars trägt eine Seite nicht auf die andere

OpenFOAM 14 prüft, dass die Transformation zwischen einem cyclic-Paar den Mittelpunkt eines Patches auf den Mittelpunkt des anderen trägt, innerhalb der Längenskala des Patches mal der Abgleichtoleranz. Hier verfehlt sie es, also bricht OpenFOAM ab.

Entweder haben die Flächen der zwei Patches nicht dieselbe Form, oder die Transformation ist falsch. Verwenden Sie im [Patch-Editor](reference.md#patch_editor-window) "Aus der Geometrie ermitteln", oder prüfen Sie Achse, Mittelpunkt, Winkel oder Abstand. Stellen Sie sicher, dass jeder Patch die gemeinten Flächen enthält.

<a id="report-check-diagonal_collapse"></a>
### Ein Block lässt eine Ecke auf die gegenüberliegende Ecke einer Fläche zusammenfallen

Ein Block kann eine Kante zusammenfallen lassen, um einen Keil zu bilden, indem zwei benachbarte Ecken denselben Punkt bekommen. Eine Ecke auf die diagonal gegenüberliegende Ecke einer Fläche fallen zu lassen faltet die Fläche und ergibt keine brauchbaren Zellen. Schieben Sie einen der zwei Punkte weg, oder bauen Sie den Block mit [Block](reference.md#command-create-block) (`Alt+B`) aus den richtigen Ecken neu.

<a id="report-check-duplicate_point"></a>
### Zwei Punkte liegen an derselben Stelle, also sind die Blöcke darauf nicht verbunden

Blöcke sind nur über gemeinsame Punkte verbunden. Zwei Punkte an derselben Stelle sehen verbunden aus, sind es aber nicht: Die Flächen zwischen ihren Blöcken werden übereinander liegende Randflächen.

Sollen sie verbunden sein, führen Sie sie mit [Punkte zusammenführen…](reference.md#command-mesh-merge_points) zusammen. Sollen sie getrennt bleiben, wie an einem Interface, legen Sie die Flächen dazwischen in Patches.

<a id="report-check-duplicate_point_on_patch"></a>
### Zwei Punkte liegen an derselben Stelle auf Patch-Flächen, wie an einem Interface

Die Punkte bleiben absichtlich getrennt: Ihre Flächen sind in Patches, so wie ein Interface zwischen zwei Teilen gebaut wird, etwa nach [Trennen (Interface)…](reference.md#command-mesh-split). Sollen die Teile ein Netz sein, führen Sie die Punkte mit [Punkte zusammenführen…](reference.md#command-mesh-merge_points) zusammen.

<a id="report-check-external_geometry_units"></a>
### Eine Geometrieoberfläche behält ihre eigenen Einheiten und wird nicht umgerechnet

Die [Skalierung](glossary.md#glossary-scale) des Dictionarys gilt für seine Punkte, nicht für Oberflächendateien. Exportieren Sie mit einer anderen Skalierung, als das Dictionary hatte, ändert das Netz seine Größe, die Oberfläche aber nicht, und Projektionen landen an der falschen Stelle. Behalten Sie die Skalierung, oder skalieren Sie die Oberflächendatei passend um.

<a id="report-check-face_in_two_patches"></a>
### Eine Randfläche steht in zwei Patches

Jede Randfläche gehört zu einem [Patch](glossary.md#glossary-patch), und blockMesh scheitert an einer Fläche, die schon zu einem anderen gehört. Wählen Sie die Fläche und legen Sie sie mit [Patch](reference.md#command-mesh-assign_patch) (`P`) in den einen Patch, den sie haben soll.

<a id="report-check-face_not_used_by_block"></a>
### Eine projizierte oder überstrichene Fläche gehört zu keinem Block

blockMesh kennt nur Flächen von Blöcken. Diese trägt eine Projektion oder einen Sweep, hat aber keinen Block; der Export schreibt sie deshalb als Kommentar, den nur dieses Programm liest, oder lässt sie aus, wenn Kommentare abgeschaltet sind. Bauen Sie den Block, den sie begrenzen soll, oder löschen Sie die Fläche.

<a id="report-check-face_of_many_blocks"></a>
### Mehr als zwei Blöcke haben dieselbe Fläche

Eine Fläche liegt zwischen zwei Blöcken oder außen an einem. Ein dritter Block an ihr überschneidet sich mit einem der anderen. Entfernen Sie den überzähligen Block oder bauen Sie ihn auf einer anderen Fläche auf.

<a id="report-check-grading_ratio_invalid"></a>
### Eine Gradierung hat ein Expansionsverhältnis von null, weniger, oder keine Zahl

Ein [Expansionsverhältnis](glossary.md#glossary-expansion_ratio) ist die letzte Zelle über der ersten, muss also eine positive Zahl sein; OpenFOAM 14 nimmt keine negative. Geben Sie der Richtung im [Blockeditor](reference.md#edit_block-window) ein positives Verhältnis; eine dort eingegebene negative Zahl ergibt ihren Kehrwert.

<a id="report-check-grading_segment_empty"></a>
### Ein Gradierungssegment bekommt keine Zellen

Jedes [Segment](glossary.md#glossary-grading_segment) bekommt seinen Anteil an den Zellen, gerundet. Bei wenigen Zellen oder einem kleinen Zellanteil kann das auf keine abrunden, und blockMesh kann das Segment nicht setzen. Geben Sie der Richtung mehr Zellen, erhöhen Sie den Zellanteil des Segments, oder entfernen Sie das Segment im [Blockeditor](reference.md#edit_block-window).

<a id="report-check-grading_segment_invalid"></a>
### Ein Gradierungssegment hat einen Anteil oder ein Verhältnis, das keine positive Zahl ist

Ein Segment sind drei positive Zahlen: sein Anteil an der Länge, sein Anteil an den Zellen und sein Expansionsverhältnis. Korrigieren Sie das Segment im [Blockeditor](reference.md#edit_block-window).

<a id="report-check-high_aspect_ratio"></a>
### Zellen, die weit länger als breit sind

checkMesh lehnt ein Netz ab, dessen Zellen mehr als 1000-mal länger als breit sind, und die meisten Löser verlieren schon vorher an Genauigkeit. Solche Zellen entstehen meist durch starke Gradierung zu einer Wand in einem Block, der in der anderen Richtung lang ist. Gradieren Sie flacher oder geben Sie dem Block im [Blockeditor](reference.md#edit_block-window) mehr Zellen entlang seiner langen Seite. Eine Richtung mit nur einer Zelle, die Dicke eines 2D-Netzes, zählt nicht mit, wie auch bei checkMesh.

<a id="report-check-incompatible_transforms"></a>
### Zwei gekoppelte Patches haben Transformationen, die nicht zusammenpassen

Die zwei Seiten eines gekoppelten Paars müssen übereinstimmen: Die Transformation jeder Seite muss die Umkehrung der anderen sein, mit entgegengesetztem Winkel oder Abstand. OpenFOAM 14 bricht mit "incompatible transforms" ab. Setzen Sie im [Patch-Editor](reference.md#patch_editor-window) eine Seite und verwenden Sie "Beide Seiten koppeln", um der anderen die Umkehrung zu geben.

<a id="report-check-inside_out_block"></a>
### Die Ecken eines Blocks sind linkshändig geordnet, also ist er umgestülpt

blockMesh braucht die Ecken jedes [Blocks](glossary.md#glossary-block) in rechtshändiger Reihenfolge: Die Flächen müssen nach außen zeigen. Ein Block, gebaut aus Punkten, die in falscher Reihenfolge gewählt oder gespiegelt wurden, kann umgestülpt enden.

[Punkte neu ordnen](reference.md#command-mesh-reorder_vertices) dreht ihn richtig herum, ohne etwas zu bewegen, und seine Zellanzahlen und Gradierung gehen mit ihren Richtungen.

<a id="report-check-internal_face_in_patch"></a>
### Eine Fläche zwischen zwei Blöcken steht in einem Patch

Patches enthalten nur Randflächen. Eine Fläche zwischen zwei Blöcken liegt im Netz, und blockMesh scheitert, wenn ein Patch sie aufführt. Nehmen Sie die Fläche mit [Zuweisung aufheben (in einem Zuweisen-Fenster)](reference.md#command-assign-unassign) (`U`) im Fenster Patch zuweisen aus ihrem Patch.

<a id="report-check-mapped_face_count_mismatch"></a>
### Ein mapped-Patch und der Patch, von dem er mappt, haben verschieden viele Flächen

Ohne Eintrag `method` nimmt OpenFOAM 14 ein mapped-Paar als konform an, Fläche für Fläche. Bei verschiedenen Flächenzahlen kann das nicht stimmen. Gleichen Sie die Zellanzahlen auf beiden Seiten an, oder geben Sie dem Patch `method intersection` für nicht-konforme Seiten.

<a id="report-check-mapped_internal_no_offset"></a>
### Ein mappedInternal-Patch tastet an seinen eigenen Flächen ab

`mappedInternal` nimmt Werte aus den Zellen in einem Versatz von seinen Flächen. Ohne Versatz tastet er dort ab, wo er schon ist, was selten gemeint ist. Die Normalen zeigen aus dem Netz heraus, also geben Sie einen negativen Abstand an, um innen abzutasten. Setzen Sie ihn im [Patch-Editor](reference.md#patch_editor-window).

<a id="report-check-merge_pair_apart"></a>
### Zwei Patches, die blockMesh zusammenführen soll, berühren sich nicht

`mergePatchPairs` verbindet Blöcke, deren Flächen aufeinander liegen, aber andere Zellen haben. Diese beiden Patches liegen zu weit auseinander oder nebeneinander. Schieben Sie die Blöcke zusammen, oder nehmen Sie das Paar aus dem Dictionary.

<a id="report-check-merge_pair_unknown_patch"></a>
### mergePatchPairs nennt einen Patch, den es nicht gibt

`mergePatchPairs` des Dictionarys nennt Patch-Paare, die blockMesh zusammennähen soll. Ein Name, den kein Patch hat, lässt blockMesh abbrechen. Der Patch wurde vielleicht umbenannt oder gelöscht; geben Sie einem Patch wieder diesen Namen, oder bearbeiten Sie den Eintrag `mergePatchPairs` des Dictionarys.

<a id="report-check-neighbour_is_itself"></a>
### Ein gekoppelter Patch nennt sich selbst als Nachbarn

Ein gekoppelter Patch nimmt Werte von einem anderen Patch. OpenFOAM 14 bricht ab, wenn er sich selbst nennt. Wählen Sie im [Patch-Editor](reference.md#patch_editor-window) den richtigen Nachbarn.

<a id="report-check-neighbour_missing"></a>
### Ein gekoppelter Patch nennt einen Nachbarn, den es nicht gibt

Der Nachbar wurde vielleicht umbenannt oder gelöscht. Wählen Sie im [Patch-Editor](reference.md#patch_editor-window) einen vorhandenen Patch als Nachbarn, oder geben Sie dem Patch einen einfachen Typ.

<a id="report-check-neighbour_names_other"></a>
### Der Nachbar eines gekoppelten Patches nennt einen dritten Patch als seinen Nachbarn

Die zwei Seiten eines gekoppelten Paars sollten einander nennen. Hier nennt die eine die andere, diese aber einen dritten Patch. OpenFOAM 14 warnt nur, aber es ist fast immer ein Fehler. Verwenden Sie "Beide Seiten koppeln" im [Patch-Editor](reference.md#patch_editor-window).

<a id="report-check-neighbour_type_differs"></a>
### Der Nachbar eines cyclic-Patches ist nicht cyclic

Die zwei Seiten eines `cyclic`-Paars müssen beide cyclic sein und jeweils die andere nennen; sonst bricht OpenFOAM 14 ab. Verwenden Sie im [Patch-Editor](reference.md#patch_editor-window) "Beide Seiten koppeln", um dem Nachbarn den passenden Typ zu geben.

<a id="report-check-neighbour_type_uncoupled"></a>
### Der Nachbar eines gekoppelten Patches hat einen einfachen Typ

Beide Seiten eines gekoppelten Paars haben normalerweise denselben Typ. Geben Sie dem Nachbarn mit "Beide Seiten koppeln" im [Patch-Editor](reference.md#patch_editor-window) den passenden Typ.

<a id="report-check-no_blocks"></a>
### Es gibt keinen Block zu schreiben

blockMesh braucht mindestens einen [Block](glossary.md#glossary-block). Punkte, Kanten und Flächen allein ergeben kein Netz. Bauen Sie einen Block mit [Block](reference.md#command-create-block) (`Alt+B`), lassen Sie einen mit [Extrudieren](reference.md#command-create-extrude) (`E`) aus einer Fläche wachsen, oder beginnen Sie mit einer [Vorlage](reference.md#templates-window).

<a id="report-check-patch_face_not_writable"></a>
### Eine Fläche eines Patches gehört zu keinem Block, der geschrieben werden kann

Ein Patch kann nur Flächen von Blöcken aufführen. Diese Fläche hat keinen Block, oder nur einen, der ausgelassen wird, also wird sie aus dem Patch ausgelassen. Löschen Sie die Fläche, oder bauen Sie den Block, den sie begrenzen soll.

<a id="report-check-patch_name_invalid"></a>
### Ein Patch-Name ist kein einzelnes Wort

Ein Patch-Name wird ein Dictionary-Schlüsselwort, muss also ein Wort sein: keine Leerzeichen, Anführungszeichen, Klammern, `;`, `,`, `/`, `$` oder `#`, und keine Zahl. Benennen Sie den Patch im [Patch-Editor](reference.md#patch_editor-window) um.

<a id="report-check-point_name_invalid"></a>
### Der Name eines Punktes ist kein einzelnes Wort, oder ein anderer Punkt hat ihn

Punkte können im Dictionary Namen tragen. Ein unbrauchbarer Name wird ausgelassen, und der Punkt wird stattdessen mit seiner Nummer geschrieben. Sonst ändert sich nichts.

<a id="report-check-shared_edge_cells"></a>
### Zwei Blöcke geben einer gemeinsamen Kante verschiedene Zellanzahlen

Die Zellen benachbarter Blöcke müssen sich Punkt für Punkt treffen, also muss jeder Block, der eine Kante verwendet, sie in gleich viele Zellen teilen. Sonst scheitert blockMesh mit inkonsistenten Punktlagen.

Setzen Sie die Anzahl einmal im [Blockeditor](reference.md#edit_block-window): Eine dort gesetzte Anzahl geht auf jeden Block über, der entlang dieser Richtung verbunden ist.

<a id="report-check-shared_edge_grading"></a>
### Zwei Blöcke gradieren eine gemeinsame Kante verschieden

Wie die Zellanzahl muss die [Gradierung](glossary.md#glossary-grading) einer Kante in jedem Block, der sie verwendet, gleich sein, sonst treffen sich die Punkte entlang ihr nicht, und blockMesh scheitert. Setzen Sie die Gradierung im [Blockeditor](reference.md#edit_block-window) oder im [Kanteneditor](reference.md#edit_edge-window); beide übertragen sie auf die Blöcke, die die Kante teilen.

<a id="report-check-steep_grading"></a>
### Zellen in einem Block wachsen schnell von einer zur nächsten

Die Gradierung lässt benachbarte Zellen sich in der Größe mehr unterscheiden, als die Prüfungen erlauben. Die meisten Löser verlieren Genauigkeit, wo Zellen schnell ihre Größe ändern. Geben Sie der Richtung im [Blockeditor](reference.md#edit_block-window) mehr Zellen, ein kleineres [Expansionsverhältnis](glossary.md#glossary-expansion_ratio), oder [Segmente](glossary.md#glossary-grading_segment), die nur nahe der Wand verfeinern.

<a id="report-check-sweep_face_collapsed"></a>
### Eine Sweep-Fläche hat weniger als vier Punkte

Eine `sweep`-Fläche lässt sich nur mit vier Ecken vernetzen. Geben Sie der Fläche vier verschiedene Punkte.

<a id="report-check-sweep_fraction_outside"></a>
### Der Drehanteil einer Sweep-Fläche liegt außerhalb von 0 bis 1

Eine `sweep`-Fläche schiebt ein Paar ihrer Kanten zum anderen, und ihr Drehanteil sagt, wie weit sich die geschobenen Kanten drehen, um einer Biegung des Pfades zu folgen: 0 gar nicht, 1 ganz. blockMesh bricht bei jedem Wert außerhalb von 0 bis 1 ab. Korrigieren Sie ihn im Dictionary.

<a id="report-check-symmetry_plane_not_planar"></a>
### Eine Symmetrieebene, die nicht eben ist

blockMesh verlangt, dass alle Flächen eines `symmetryPlane`-Patches in einer Ebene liegen, und bricht sonst mit „not planar“ ab; meist liegt der Patch auf zwei Seiten des Gebiets. Teilen Sie ihn mit dem [Fenster Patch zuweisen](reference.md#patch_editor-assign_patch_window) in einen Patch je Ebene, oder geben Sie ihm den Typ `symmetry`, der jede Form erlaubt.

<a id="report-check-too_many_cells"></a>
### Das Netz hat mehr Punkte, als OpenFOAM nummerieren kann

OpenFOAM nummeriert Punkte und Zellen mit 32 Bit, also bis 2147483647, und blockMesh zählt die Punkte jedes Blocks, bevor es die gemeinsamen zusammenführt. Suchen Sie eine vertippte [Zellanzahl](glossary.md#glossary-cell_count) in dem Block, den die Meldung nennt, im [Blockeditor](reference.md#edit_block-window).

<a id="report-check-twisted_block"></a>
### Einige Ecken eines Blocks sind linkshändig: Der Block ist verdreht

Die Ecken eines Blocks sollten alle rechtshändig sein. Hier sind einige linkshändig, meist weil Punkte so weit verschoben wurden, dass sich der Block über sich selbst faltet, und Zellen dort können umgestülpt herauskommen. Schieben Sie die Punkte zurück, sodass jede Fläche ungefähr eben bleibt und der Block sich nicht selbst kreuzt.

<a id="report-check-twisted_block_reported"></a>
### Ein Block ist so verdreht, dass blockMesh daran abbricht

Einige Flächen des Blocks zeigen nach innen: Von ihnen aus gesehen liegen alle anderen Flächen außen. blockMesh bricht an einem solchen Block ab, außer `checkBlockFaceOrientation` ist ausgeschaltet. Verschieben Sie die Punkte so, dass sich der Block nicht über sich selbst faltet, oder drehen Sie ihn mit [Punkte neu ordnen](reference.md#command-mesh-reorder_vertices) richtig herum, wenn seine Ecken einfach in falscher Reihenfolge stehen.

<a id="report-check-two_dimensional_cells"></a>
### Ein Block zwischen zwei empty- oder wedge-Flächen hat mehr als eine Zelle quer

Ein 2D-Netz ist zwischen seinen `empty`- oder `wedge`-Flächen eine Zelle dick. Setzen Sie die [Zellanzahl](glossary.md#glossary-cell_count) quer dazu im [Blockeditor](reference.md#edit_block-window) auf 1, oder geben Sie den Flächen einen anderen [Typ](glossary.md#glossary-patch_type), wenn das Netz 3D sein soll.

<a id="report-check-unassigned_faces_to_default_faces"></a>
### Randflächen ohne Patch kommen in den Patch defaultFaces von blockMesh

blockMesh sammelt Randflächen, die kein Patch nennt, im [Standard-Patch](glossary.md#glossary-default_patch), hier `defaultFaces` vom Typ `empty`. Das ist richtig für Vorder- und Rückseite eines 2D-Netzes, aber Flächen eines 3D-Netzes brauchen einen echten Patch mit Randbedingungen. Legen Sie sie mit [Patch](reference.md#command-mesh-assign_patch) (`P`) in Patches.

<a id="report-check-unassigned_faces_to_default_patch"></a>
### Randflächen ohne Patch kommen in den Standard-Patch

Diese Flächen landen im [Standard-Patch](glossary.md#glossary-default_patch) des Dictionarys. Ist das gewollt, ist nichts zu tun; sonst legen Sie sie mit [Patch](reference.md#command-mesh-assign_patch) (`P`) in Patches.

<a id="report-check-unknown_geometry"></a>
### Eine Projektion nennt Geometrie, die das Dictionary nicht definiert

`project` nennt eine Oberfläche der [Geometrie](glossary.md#glossary-geometry) des Dictionarys, und blockMesh bricht ab, wenn es keine dieses Namens gibt. Projizieren Sie mit [Auf Geometrie projizieren…](reference.md#command-mesh-edge_project) auf eine vorhandene Oberfläche, fügen Sie die Oberfläche im [Geometriefenster](reference.md#geometry-window) hinzu, oder machen Sie das Element wieder einfach.

<a id="report-check-unused_point"></a>
### Ein Punkt gehört zu keinem Block

blockMesh übergeht Punkte, die kein Block verwendet. Das ist harmlos, aber vielleicht von einer Bearbeitung übrig geblieben. Löschen Sie ihn mit [Löschen](reference.md#command-edit-delete) (`Delete`), wenn er nicht gebraucht wird.

<a id="report-check-wedge_in_coordinate_plane"></a>
### Ein wedge-Patch liegt genau in einer Koordinatenebene

Die beiden `wedge`-Patches müssen gleichmäßig zu beiden Seiten einer Koordinatenebene liegen. Dieser liegt in ihr, wie es geschieht, wenn ein Keil von der Ebene aus statt um sie herum gezeichnet wird. Drehen Sie alle Blöcke mit dem Werkzeug Drehen um den halben Keilwinkel um die Achse zurück.

<a id="report-check-wedge_not_flat"></a>
### Ein wedge-Patch ist keine Ebene

Alle Flächen eines `wedge`-Patches müssen in einer Ebene durch die Achse liegen. Bringen Sie die abweichenden Punkte darauf zurück, etwa indem Sie sie auf eine Bezugsebene setzen.

<a id="report-check-wedge_oblique"></a>
### Ein wedge-Patch liegt an keiner Koordinatenebene an

OpenFOAM bestimmt die Achse eines achsensymmetrischen Netzes aus seinen `wedge`-Patches. Jeder muss bis auf wenige Grad an der xy-, xz- oder yz-Ebene liegen. Drehen Sie alle Blöcke mit dem Werkzeug Drehen.

<a id="report-check-zero_rotation_axis"></a>
### Ein gekoppelter Patch dreht um eine Achse der Länge null

Eine rotationale Transformation braucht eine Achse, um die sie dreht. Geben Sie im [Patch-Editor](reference.md#patch_editor-window) eine Achse mit Länge ein, oder verwenden Sie "Aus der Geometrie ermitteln".

## Erstellen

<a id="report-create-closed_automatically"></a>
### Flächen oder Blöcke entstanden von selbst

Automatisches Schließen ist an: Eine Kante, die eine Schleife schließt, ergab ihre Fläche, und eine Fläche, die eine Hülle schließt, ergab ihren Block. Schalten Sie es mit [Flächen und Blöcke automatisch schließen](reference.md#command-create-join_automatically) aus, oder nehmen Sie sie mit Rückgängig zurück.

<a id="report-create-create_block_mixed_pick"></a>
### Block erstellen arbeitet mit Punkten oder mit Flächen, nicht mit beiden

Wählen Sie nur die acht Ecken, oder nur die Flächen.

<a id="report-create-create_face_mixed_pick"></a>
### Fläche erstellen arbeitet mit Punkten oder mit Kanten, nicht mit beiden

Wählen Sie nur die Ecken, oder nur die Kanten.

<a id="report-create-edge_without_length"></a>
### Die Kante hat keine Länge

Ihre zwei Enden liegen an derselben Stelle, also hätte ein Quadrat darauf keine Größe. Verschieben Sie ein Ende, oder führen Sie die zwei Punkte zusammen.

<a id="report-create-edges_not_one_face"></a>
### Die gewählten Kanten verzweigen sich oder zerfallen

Sie bilden keine Schleife oder Kette, also gibt es keine einzelne Fläche zu erstellen. Wählen Sie nur die Kanten einer Fläche.

<a id="report-create-face_corner_count"></a>
### Die Kanten laufen nicht um drei oder vier Ecken

Eine Fläche hat drei oder vier Ecken. Wählen Sie Kanten, die eine Schleife aus drei oder vier bilden, oder eine offene Kette, die eine weitere Kante schließt.

<a id="report-create-on_a_line"></a>
### Die Punkte liegen auf einer Linie

Punkte auf einer Linie umschließen keinen Flächeninhalt, also ergeben sie keine Fläche. Wählen Sie Punkte, die eine Fläche aufspannen.

<a id="report-create-shared_faces_left_out"></a>
### Flächen, die zwei Blöcke teilen, wurden bei der Extrusion ausgelassen

Eine Fläche zwischen zwei Blöcken hat kein Außen, in das sie wachsen kann. Die anderen Flächen wurden extrudiert.

## Kanten

<a id="report-edges-arc_not_converted"></a>
### Der Bogen lässt sich so nicht bauen, also wurde er nicht umgewandelt

Sein Punkt liegt auf der Linie zwischen seinen Enden, oder seine Achse ist null. Korrigieren Sie den Bogen zuerst im [Kanteneditor](reference.md#edit_edge-window).

<a id="report-edges-no_geometry"></a>
### Es gibt keine Geometrie, auf die projiziert werden kann

Projektion braucht Oberflächen in `geometry` des Dictionarys. Fügen Sie zuerst eine im [Geometriefenster](reference.md#geometry-window) hinzu.

<a id="report-edges-no_matching_edges"></a>
### Es gab keine passenden Kanten zu ändern

Die Kante gehört zu keinem Block und hat daher keine Blockrichtung, oder die anderen Kanten ihrer Richtung haben ihre Form bereits.

<a id="report-edges-radius_too_small"></a>
### Der Radius ist kleiner als die halbe Länge der Kante

Kein Kreis mit diesem Radius geht durch beide Enden. Der kleinstmögliche Radius ist der halbe Abstand zwischen ihnen, ein Halbkreis.

<a id="report-edges-shape_needs_point"></a>
### Eine Kurve braucht mindestens einen Punkt zwischen ihren Enden

Splines, Polylinien und B-Splines werden durch Punkte entlang ihnen angegeben. Fügen Sie einen im [Kanteneditor](reference.md#edit_edge-window) hinzu, oder machen Sie die Kante gerade.

## Namen

<a id="report-edit-not_a_single_word"></a>
### Ein Name ist kein einzelnes Wort

Namen von Patches, Regionen, Gruppen und Kopplungen werden zu Dictionary-Schlüsselwörtern und müssen daher ein Wort sein: keine Leerzeichen, Anführungszeichen, Klammern, `;`, `,`, `/`, `$` oder `#`, und keine Zahl.

## Exportieren

<a id="report-export-companions_failed"></a>
### Die Dictionarys neben dem blockMeshDict konnten nicht geschrieben werden

Das blockMeshDict selbst wurde geschrieben, ein dazugehöriges Dictionary aber nicht, etwa das für [nicht-konforme Kopplungen](reference.md#couples-window). Führen Sie das Hilfsprogramm, das es braucht, erst nach einem erneut erfolgreichen Export aus.

## Extrudieren

<a id="report-extrude-no_proper_block"></a>
### Diese Flächen zu extrudieren ergibt keinen richtigen Block

Der neue Block wäre flach, verdreht oder umgestülpt, wie es bei stark gebogenen Flächen vorkommt. Extrudieren Sie weniger oder flachere Flächen.

<a id="report-extrude-nothing_to_extrude"></a>
### Es gibt nichts zu extrudieren

Extrudieren lässt Blöcke aus Randflächen oder losen Flächen wachsen. Eine Fläche, die zwei Blöcke teilen, liegt im Inneren des Netzes und hat kein Außen, in das sie wachsen kann. Wählen Sie äußere Flächen, mit dem Flächenfilter ([Flächen](reference.md#command-selection-filter_faces) (`3`)).

## Geometrie

<a id="report-geometry-file_note"></a>
### Eine Oberflächendatei wurde gelesen, mit einem Hinweis

Die Datei konnte angezeigt werden, aber der Hinweis nennt etwas, das für OpenFOAM 14 zählt:

- Eine OBJ-Datei, die Flächenecken vom Ende rückwärts zählt (negative Zahlen): gui4blockMesh liest sie, OpenFOAM 14 nicht. Speichern Sie sie erneut mit einfachen Eckennummern, oder als STL.

- Eine binäre STL-Datei, deren Kopf mit `solid` beginnt: OpenFOAM 14 hält jede so beginnende Datei für Text-STL und scheitert daran. Speichern Sie sie als Text-STL, oder ändern Sie ihren Kopf.

<a id="report-geometry-found_elsewhere"></a>
### Eine Oberflächendatei liegt in einem Ordner, in dem OpenFOAM 14 nicht sucht

OpenFOAM 14 liest Oberflächendateien aus `constant/geometry`, wenn dieser Ordner existiert, und aus `constant/triSurface` nur, wenn nicht. Die Datei liegt im anderen Ordner, also wird blockMesh sie nicht finden, auch wenn gui4blockMesh sie zeigt. Verschieben Sie die Datei in den Ordner, den OpenFOAM 14 verwendet.

<a id="report-geometry-geometry_unreadable"></a>
### Das Lesen der Geometrie ist als Ganzes gescheitert

Keine Oberfläche wird angezeigt, aber die Einträge `geometry` des Dictionarys bleiben erhalten und werden unverändert zurückgeschrieben. Öffnen Sie das Dictionary erneut, um es noch einmal zu versuchen.

<a id="report-geometry-not_added"></a>
### Die Oberflächendatei konnte nicht hinzugefügt werden

Die Meldung nennt den Grund: Sie ist keine STL- oder OBJ-Datei, oder eine andere Datei gleichen Namens liegt bereits im Geometrieordner des Case. Benennen Sie eine der beiden Dateien um, und fügen Sie sie dann erneut im [Geometriefenster](reference.md#geometry-window) hinzu.

<a id="report-geometry-not_added_copy_failed"></a>
### Die Oberflächendatei konnte nicht in den Case kopiert werden

Dateien von außerhalb des Case werden in seinen Geometrieordner kopiert, damit blockMesh sie findet. Das Kopieren scheiterte aus dem genannten Grund, oft fehlende Schreibrechte im Case-Ordner. Nichts wurde hinzugefügt.

<a id="report-geometry-not_shown"></a>
### Eine Geometrieoberfläche konnte nicht angezeigt werden

Die Meldung nennt den Grund: eine Datei, die nicht gefunden oder gelesen werden kann, eine Form mit fehlenden oder unmöglichen Werten (ein Radius von 0, `min` über `max`), oder ein Dateiformat, das gui4blockMesh nicht liest. Der Eintrag selbst bleibt erhalten und wird unverändert zurückgeschrieben. Braucht blockMesh die Oberfläche für eine Projektion, korrigieren Sie den Eintrag oder die Datei, bevor Sie es ausführen.

## Rückgängig

<a id="report-history-undo_failed"></a>
### Ein Rückgängig oder Wiederherstellen schlug fehl, und der Verlauf ging verloren

Das Modell ist wie vor dem Versuch, und nichts von Ihrer Arbeit ist verloren, aber die Schritte zum Rückgängigmachen oder Wiederherstellen wurden gelöscht. Exportieren Sie, um den jetzigen Stand zu behalten, und bearbeiten Sie von dort aus weiter.

## Ein Dictionary lesen

<a id="report-import-beside_unreadable"></a>
### Eine Datei neben dem Dictionary konnte nicht gelesen werden

Die Meldung nennt die Datei und den Grund. Was sie enthält, wird nicht gezeigt. Prüfen Sie die Datei, etwa ihre Rechte, oder entfernen Sie sie, wenn sie nicht gebraucht wird.

<a id="report-import-block_point_missing"></a>
### Ein Block nennt einen Punkt, den es nicht gibt

Der Block wurde übersprungen. Prüfen Sie seine Punktnummern: Sie zählen ab 0 und müssen unter der Zahl der Punkte in `vertices` liegen.

<a id="report-import-block_shape_unsupported"></a>
### Ein Block hat eine andere Form als hex

blockMesh-Blöcke sind Hexaeder, geschrieben `hex`. Der Eintrag wurde übersprungen.

<a id="report-import-block_unreadable"></a>
### Ein Blockeintrag konnte nicht gelesen werden

Seine Ecken, Zellanzahlen oder seine Gradierung sind fehlerhaft, also wurde der Block übersprungen. Prüfen Sie den Eintrag in einem Texteditor: `hex (8 Punktnummern)`, ein optionaler Regionsname, `(nx ny nz)`, dann die Gradierung.

<a id="report-import-boundary_entry_malformed"></a>
### Ein Eintrag von boundary ist nicht als name { … } geschrieben

Jeder Patch in `boundary` ist ein Name, gefolgt von einem Dictionary in geschweiften Klammern. Dieser Eintrag wurde übersprungen.

<a id="report-import-comment_point_missing"></a>
### Ein gui4blockMesh-Kommentar nennt einen Punkt, den es nicht gibt

gui4blockMesh legt eigene Daten, etwa Beziehungen, in Kommentaren ab. Dieser nennt einen Punkt, den das Dictionary nicht mehr hat, etwa weil die Datei von Hand bearbeitet wurde, also wurde er übersprungen. Sonst ist nichts betroffen.

<a id="report-import-comments-skipped"></a>
### Ein gui4blockMesh-Kommentar konnte nicht gelesen werden und wurde übersprungen

gui4blockMesh legt seine eigenen Daten, etwa [Beziehungen](glossary.md#glossary-relation) und Sperren, in Kommentaren ab, die mit `// gui4blockMesh` beginnen. Dieser nennt etwas, das es nicht mehr gibt, oder wurde von Hand geändert. Nur diese Beziehung oder Sperre geht verloren; das Netz ist nicht betroffen.

<a id="report-import-count_decimal"></a>
### Eine Zellanzahl ist eine Dezimalzahl

blockMesh nimmt nur ganze Zahlen als Zellanzahl. In `#calc` ist ein Ergebnis dezimal, sobald eine Zahl darin einen Dezimalpunkt hat: Mit `n 3.0;` ist `$n*2` die Dezimalzahl 6. Die Anzahl wurde gerundet, und ein Export schreibt sie als ganze Zahl.

<a id="report-import-couples_dict_unreadable"></a>
### Das Dictionary der nicht-konformen Kopplungen konnte nicht gelesen werden

Seine Kopplungen werden nicht gezeigt, und ein Export würde die Datei mit den Kopplungen ersetzen, die gui4blockMesh kennt, womöglich keinen. Beheben Sie die Datei vor dem Export, oder richten Sie die Kopplungen im [Fenster Nicht-konforme Kopplungen](reference.md#couples-window) neu ein.

<a id="report-import-couples_read_kept"></a>
### Einige nicht-konforme Kopplungen bleiben wie geschrieben

Kopplungen zwischen Netzregionen oder mit Patch-Feldern lassen sich im [Fenster Nicht-konforme Kopplungen](reference.md#couples-window) nicht bearbeiten. Sie bleiben erhalten und werden so zurückgeschrieben.

<a id="report-import-crossed_faces_entry"></a>
### Ein Eintrag in faces nennt die Ecken einer Blockfläche in überkreuzter Reihenfolge

Die Ecken laufen nicht um die Fläche herum. Die Fläche wurde über ihre Punkte gefunden und wird in der Reihenfolge des Blocks geschrieben, die blockMesh gleich behandelt. Nichts ist zu tun.

<a id="report-import-crossed_patch_face"></a>
### Eine Fläche eines Patches nennt ihre Ecken in überkreuzter Reihenfolge

Die Fläche wurde über ihre Punkte gefunden und wird in der Reihenfolge des Blocks geschrieben, die blockMesh gleich behandelt. Nichts ist zu tun.

<a id="report-import-edge_ends_invalid"></a>
### Eine Kante hat keine gültigen Endpunkte

Die Kante wurde übersprungen, also bleibt diese Kante gerade.

<a id="report-import-edge_malformed"></a>
### Ein Kanteneintrag ist fehlerhaft

Die Kante wurde übersprungen, also bleibt sie gerade. Prüfen Sie den Eintrag in einem Texteditor.

<a id="report-import-edge_point_missing"></a>
### Eine Kante nennt einen Punkt, den es nicht gibt

Die Kante wurde übersprungen, also bleibt diese Kante gerade. Prüfen Sie die Punktnummern in der Liste `edges`: Sie zählen ab 0.

<a id="report-import-edge_repeated"></a>
### Zwei gekrümmte Kanten zwischen denselben Punkten

Zwischen zwei Punkten kann es nur eine Kante geben: blockMesh bricht bei der zweiten gekrümmten Kante mit „is a duplicate of curved edge“ ab, und ein Block könnte ohnehin nur einer von beiden folgen. Die erste bleibt, und die Datei, die von hier geschrieben wird, hat nur sie. Wo beide Kurven gebraucht werden, wie auf den zwei Seiten eines Profils, setzen Sie einen Punkt auf eine von ihnen, damit sie nicht mehr beide Enden teilen.

<a id="report-import-edge_type_unsupported"></a>
### Eine Kante hat einen Typ, den gui4blockMesh nicht unterstützt

gui4blockMesh liest `arc`, `spline`, `polyLine`, `BSpline`, `project` und `projectCurve`. Die Kante wurde übersprungen, also bleibt sie gerade.

<a id="report-import-entry_kept"></a>
### Ein Eintrag, den gui4blockMesh nicht abbildet, bleibt, wie er ist

gui4blockMesh kann diesen Eintrag nicht bearbeiten, aber er geht nicht verloren: Der Export schreibt ihn unverändert zurück.

<a id="report-import-esi_offset_mode"></a>
### Ein mapped-Patch verwendet `offsetMode`, aus ESI-OpenFOAM

OpenFOAM 14 versetzt nur `mappedInternal`-Patches, entlang der Normalen oder einer Richtung. Der Eintrag bleibt wie geschrieben; richten Sie den Patch im [Patch-Editor](reference.md#patch_editor-window) ein, wenn OpenFOAM 14 ihn verwenden soll.

<a id="report-import-esi_sample_mode"></a>
### Ein mapped-Patch verwendet `sampleMode`, aus ESI-OpenFOAM

Die Datei wurde für ESI-OpenFOAM (openfoam.com) geschrieben. OpenFOAM 14 liest diesen Eintrag als `method`, das matching, nearest, intersection oder inverseDistance nimmt. Der Eintrag bleibt wie geschrieben; prüfen Sie, dass sein Wert einer davon ist, bevor Sie den Case ausführen.

<a id="report-import-esi_transform_automatic"></a>
### Ein gekoppelter Patch verwendet die Transformationssyntax von ESI-OpenFOAM; als automatisch gelesen

OpenFOAM 14 (Foundation) kennt die Transformationen none, rotational und translational. Der Patch wurde als automatisch gelesen, was OpenFOAM aus den Flächen ermittelt. Prüfen Sie die Transformation im [Patch-Editor](reference.md#patch_editor-window).

<a id="report-import-esi_transform_none"></a>
### Ein gekoppelter Patch verwendet die Transformationssyntax von ESI-OpenFOAM; als none gelesen

OpenFOAM 14 (Foundation) kennt die Transformationen none, rotational und translational. Der Patch wurde als none gelesen. Prüfen Sie die Transformation im [Patch-Editor](reference.md#patch_editor-window).

<a id="report-import-eval_evaluated"></a>
### Die Datei verwendet `#eval`, das OpenFOAM 14 nicht lesen kann

`#eval` und seine Kurzform `${{ }}` stammen aus den openfoam.com-Versionen, und OpenFOAM 14 bricht daran ab. gui4blockMesh hat sie ausgewertet, also schreibt ein Export einfache Zahlen, die OpenFOAM 14 lesen kann.

<a id="report-import-exclusive_keywords"></a>
### Einander ausschließende Schlüsselwörter sind beide angegeben

Nur eines der Schlüsselwörter darf angegeben sein, wie bei `convertToMeters`, `scale` und `units`. Das in der Meldung genannte wurde verwendet. Entfernen Sie die anderen aus der Datei.

<a id="report-import-extruded_region_missing"></a>
### Ein mappedExtrudedWall-Patch sagt nicht, welche Seite extrudiert ist

`mappedExtrudedWall` braucht `isExtrudedRegion yes` oder `no`. Setzen Sie es im [Patch-Editor](reference.md#patch_editor-window).

<a id="report-import-face_degenerate"></a>
### Ein Eintrag in faces hat zu wenige verschiedene Punkte

Eine Fläche braucht mindestens drei verschiedene Punkte; diese hat sie nicht, also wurde sie übersprungen.

<a id="report-import-face_entry_malformed"></a>
### Ein Eintrag in faces ist fehlerhaft oder einer nicht unterstützten Art

Der Eintrag wurde übersprungen. Prüfen Sie ihn in einem Texteditor.

<a id="report-import-face_point_missing"></a>
### Ein Eintrag in faces nennt einen Punkt, den es nicht gibt

Der Eintrag wurde übersprungen. Prüfen Sie seine Punktnummern in der Liste `faces`.

<a id="report-import-faces_incomplete"></a>
### Die Liste faces endet mit einem unvollständigen Eintrag

Der letzte Eintrag wurde übersprungen. Prüfen Sie das Ende der Liste `faces` auf eine fehlende Klammer.

<a id="report-import-foreign_type"></a>
### Ein Patch hat einen Typ, den OpenFOAM 14 nicht hat

Der Typ stammt aus einer anderen OpenFOAM-Version; die Meldung sagt, was OpenFOAM 14 stattdessen verwendet. Der Patch bleibt wie geschrieben, sodass die Datei bleibt, wie sie war, aber OpenFOAM 14 läuft damit nicht. Geben Sie dem Patch im [Patch-Editor](reference.md#patch_editor-window) den Typ, den die Meldung vorschlägt.

<a id="report-import-geometry_kept"></a>
### Ein Geometrieeintrag bleibt wie geschrieben

gui4blockMesh bildet diese Art von Oberfläche nicht ab, behält aber den Eintrag und schreibt ihn unverändert zurück, sodass Projektionen darauf in blockMesh weiter funktionieren.

<a id="report-import-geometry_kept_unshown"></a>
### Ein Geometrieeintrag bleibt erhalten, kann aber nicht angezeigt werden

gui4blockMesh kann diese Art von Oberfläche nicht zeichnen, also wird, was auf sie projiziert wird, ohne die Projektion gezeichnet. Der Eintrag wird unverändert zurückgeschrieben, und blockMesh projiziert weiter darauf.

<a id="report-import-geometry_nested"></a>
### Ein Geometrieeintrag enthält eigene Dictionarys

Nur seine einfachen Einträge `key value;` bleiben erhalten; die verschachtelten gehen beim Export der Datei verloren. Prüfen Sie den Geometrieeintrag vor dem Export.

<a id="report-import-legacy_patch_malformed"></a>
### Ein Eintrag der älteren Liste patches ist fehlerhaft

Der Eintrag wurde übersprungen. In der älteren Form ist jeder Patch sein Typ, sein Name und seine Flächen.

<a id="report-import-macros-calc_failed"></a>
### Ein Ausdruck in #calc oder #eval konnte nicht ausgerechnet werden

Die Meldung zeigt den Ausdruck und warum er scheiterte, etwa eine nicht definierte Variable oder eine Division durch null. Sein Wert fehlt; korrigieren Sie den Ausdruck in einem Texteditor.

<a id="report-import-macros-directive_ignored"></a>
### Eine #-Direktive wird nicht unterstützt und wurde übergangen

gui4blockMesh wertet `#include`, `#calc` und die anderen gängigen Direktiven aus. Diese kennt es nicht, also fehlt, was sie getan hätte. Ersetzen Sie sie durch einfache Werte, oder prüfen Sie das Ergebnis nach dem Öffnen.

<a id="report-import-macros-include_failed"></a>
### Eine eingebundene Datei konnte nicht gelesen werden

Die Meldung nennt den Grund. Was die Datei hinzugefügt hätte, fehlt.

<a id="report-import-macros-include_not_found"></a>
### Eine eingebundene Datei wurde nicht gefunden

Ein relativer `#include`-Pfad wird aus dem Ordner des Dictionarys gelesen; ein Pfad kann auch mit `<case>`, `<system>` oder `<constant>` beginnen, oder mit einer Umgebungsvariablen wie `$FOAM_CASE`. Was die Datei hinzugefügt hätte, fehlt. Prüfen Sie den Pfad.

<a id="report-import-macros-include_too_deep"></a>
### Einbindungen sind zu tief verschachtelt

Dateien binden Dateien ein, die Dateien einbinden, zu viele Ebenen tief, oder im Kreis. Prüfen Sie die Kette der `#include`s.

<a id="report-import-macros-includes_itself"></a>
### Eine Datei bindet sich selbst ein

Das würde nie enden, also wurde das Einbinden übersprungen. Entfernen Sie es.

<a id="report-import-macros-too_much_put_in"></a>
### Die Variablen enthalten einander so oft, dass die Datei endlos wächst

Eine Variable, die eine andere zweimal enthält, verdoppelt sie, und eine Kette solcher Variablen füllt bald den Speicher. Sehen Sie sich die Variable an, die die Meldung nennt, und woraus sie besteht.

<a id="report-import-macros-undefined"></a>
### Ein Makrowort ist nicht definiert

Der Wert, für den es steht, fehlt. Prüfen Sie seine Schreibweise, oder das `#include`, das es definieren sollte.

<a id="report-import-macros-unexpanded"></a>
### Ein Makrowort wird nicht unterstützt und blieb, wie es ist

gui4blockMesh kann es nicht auflösen, also wird der Eintrag, in dem es steht, vielleicht nicht richtig gelesen. Ersetzen Sie es durch einen einfachen Wert.

<a id="report-import-macros-unit_not_converted"></a>
### Eine $Variable hat eine Einheit, die gui4blockMesh nicht umrechnet

gui4blockMesh rechnet `[deg]`, `[rad]` und Dimensionssätze um. Geben Sie den Wert stattdessen als einfache Zahl an.

<a id="report-import-macros-variable_not_single"></a>
### Eine als Zahl verwendete $Variable enthält mehr als einen Wert

Die Stelle, an der sie verwendet wird, braucht eine einzelne Zahl, aber die Variable enthält eine Liste oder ein Dictionary.

<a id="report-import-macros-variable_undefined"></a>
### Eine $Variable ist nicht definiert

Variablen müssen vor ihrer Verwendung definiert sein, in dieser Datei oder einer eingebundenen. Prüfen Sie die Schreibweise und die Reihenfolge.

<a id="report-import-mapped_internal_offset_missing"></a>
### Ein mappedInternal-Patch hat keinen Abstand und keinen Versatz

`mappedInternal` nimmt Werte aus den Zellen in einem Versatz von seinen Flächen, braucht also `distance` oder `offset`. Geben Sie eines im [Patch-Editor](reference.md#patch_editor-window) an; die Normalen zeigen aus dem Netz heraus, also ist ein Abstand ins Netz hinein negativ.

<a id="report-import-no_vertices"></a>
### Das Dictionary hat keine vertices

Jeder Block wird aus Punkten gebaut, die unter `vertices` stehen. Ohne sie lässt sich nichts als Netz lesen. Prüfen Sie, dass dies ein blockMeshDict ist.

<a id="report-import-not_a_list"></a>
### Ein Eintrag, der eine Liste sein sollte, ist keine

Einträge wie `vertices`, `blocks` und `edges` sind Listen in runden Klammern. Dieser ist keine, also wurde er übersprungen. Prüfen Sie seine Klammern in einem Texteditor.

<a id="report-import-old_cyclic_odd"></a>
### Ein cyclic-Patch alter Art hat eine ungerade Zahl von Flächen

Ältere Dateien schrieben beide Seiten eines cyclic als einen Patch, mit je der Hälfte seiner Flächen. Bei einer ungeraden Zahl von Flächen gibt es keine zwei Hälften, also wurde der Patch als einfacher `patch` gelesen. Teilen Sie ihn selbst in zwei Patches und koppeln Sie sie im [Patch-Editor](reference.md#patch_editor-window).

<a id="report-import-old_cyclic_split"></a>
### Ein cyclic-Patch alter Art wurde in seine zwei Hälften geteilt

blockMesh von OpenFOAM 14 lehnt einen als ein Patch geschriebenen cyclic ab, also wurde er geteilt: Die erste Hälfte seiner Flächen wurde ein Patch und die zweite der andere, gekoppelt als cyclic-Paar. Prüfen Sie, dass die Hälften die zwei gemeinten Seiten sind.

<a id="report-import-older_mapping_keywords"></a>
### Ein mapped-Patch verwendet ältere Schlüsselwörter

OpenFOAM 14 liest sie noch, und der Export schreibt die heutigen. Nichts ist zu tun.

<a id="report-import-older_separation_keyword"></a>
### Ein gekoppelter Patch verwendet das ältere Schlüsselwort `separationVector`

OpenFOAM 14 liest `separationVector` noch, und der Export schreibt das heutige Schlüsselwort, `separation`. Nichts ist zu tun.

<a id="report-import-older_transform_keyword"></a>
### Ein gekoppelter Patch verwendet das ältere Schlüsselwort `transform`

Ältere OpenFOAM-Versionen schrieben die Art der Transformation als `transform`. OpenFOAM 14 liest es noch, und der Export schreibt das heutige Schlüsselwort, `transformType`. Nichts ist zu tun.

<a id="report-import-parametric_evaluated"></a>
### Variablen und Berechnungen in der Datei wurden ausgerechnet

gui4blockMesh arbeitet mit Zahlen, also wurden `$variables`, `#calc`, `#include` und Ähnliches beim Lesen der Datei ausgewertet. Ein Export schreibt die Ergebnisse als einfache Zahlen; die ersetzte Datei wird mit ihren Variablen als Sicherung aufbewahrt.

<a id="report-import-parametric_evaluated_listed"></a>
### Variablen und Berechnungen wurden ausgerechnet, und einige werden nicht zurückgeschrieben

Wie bei anderen Variablen schreibt der Export einfache Zahlen. Die in der Meldung genannten Variablen stehen gar nicht in der exportierten Datei. Behalten Sie die Sicherung, wenn Sie sie noch brauchen.

<a id="report-import-parametric_evaluated_listed_more"></a>
### Variablen und Berechnungen wurden ausgerechnet, und einige werden nicht zurückgeschrieben

Wie bei anderen Variablen schreibt der Export einfache Zahlen, und die in der Meldung genannten Variablen stehen nicht in der exportierten Datei. Behalten Sie die Sicherung, wenn Sie sie noch brauchen.

<a id="report-import-patch_collapsed_faces"></a>
### Ein Patch führt Flächen auf, die zu einer Linie oder einem Punkt zusammenfallen

Bei einem Keil fallen die Flächen entlang der Achse zusammen. Sie bleiben erhalten und werden so zurückgeschrieben; blockMesh kommt damit zurecht.

<a id="report-import-patch_entries_kept"></a>
### Ein Patch hat Einträge, die gui4blockMesh nicht abbildet

Sie gehen nicht verloren: Der Export schreibt sie unverändert zurück.

<a id="report-import-patch_face_malformed"></a>
### Eine Fläche eines Patches ist fehlerhaft

Die Fläche wurde übersprungen und kommt zum Standard-Patch. Prüfen Sie die Liste `faces` des Patches in einem Texteditor.

<a id="report-import-patch_face_missing"></a>
### Eine Fläche eines Patches nennt einen Punkt oder Block, den es nicht gibt

Die Fläche wurde übersprungen, also kommt sie zum [Standard-Patch](glossary.md#glossary-default_patch). Weisen Sie sie mit [Patch](reference.md#command-mesh-assign_patch) (`P`) erneut zu.

<a id="report-import-patch_face_unmatched"></a>
### Eine Fläche eines Patches passt zu keiner Fläche eines Blocks

Ein Patch kann nur Flächen von Blöcken aufführen. Diese vier Punkte sind keine Blockfläche, also wurde die Fläche übersprungen. Weisen Sie die gemeinte Blockfläche mit [Patch](reference.md#command-mesh-assign_patch) (`P`) zu.

<a id="report-import-patch_faces_unreadable"></a>
### Ein Patch hat keine lesbare Liste faces

Der Patch wurde ohne Flächen gelesen, also kommen seine Flächen zum [Standard-Patch](glossary.md#glossary-default_patch). Weisen Sie sie mit [Patch](reference.md#command-mesh-assign_patch) (`P`) erneut zu.

<a id="report-import-patches_converted"></a>
### Die ältere Liste `patches` wurde als `boundary` gelesen

OpenFOAM 14 nennt `patches` veraltet. Die Patches wurden wie üblich gelesen, und der Export schreibt sie in der heutigen Form `boundary`. Nichts ist zu tun.

<a id="report-import-plain_density"></a>
### Ein Block gibt seine Zellanzahlen in der älteren einfachen Form an

Ältere Dateien schrieben die Zellanzahlen als drei einfache Zahlen. Sie wurden wie üblich gelesen, und der Export schreibt sie in Klammern, `(nx ny nz)`. Nichts ist zu tun.

<a id="report-import-point_unreadable"></a>
### Ein Punkt ist nicht als drei Zahlen geschrieben

Ein Punkt wird `(x y z)` geschrieben. Dieser ließ sich nicht lesen, also wurde er in den Ursprung gelegt, und die Blöcke, die ihn verwenden, sind falsch, bis er korrigiert ist. Geben Sie seine Position mit ausgewähltem Punkt im Werkzeugdialog ein, oder korrigieren Sie die Datei.

<a id="report-import-rotation_unreadable"></a>
### Einem rotationalen Patch fehlt eine lesbare Achse oder ein lesbarer Mittelpunkt

Eine rotationale Transformation braucht `rotationAxis` und `rotationCentre`. Ohne sie wurde der Patch mit automatischer Transformation gelesen, die OpenFOAM aus den Flächen ermittelt. Prüfen Sie die Transformation im [Patch-Editor](reference.md#patch_editor-window), oder verwenden Sie "Aus der Geometrie ermitteln".

<a id="report-import-step_skipped"></a>
### Ein Schritt beim Lesen des Dictionarys scheiterte und wurde übersprungen

Der Rest des Dictionarys wurde gelesen, aber was dieser Schritt liest, fehlt; die Meldung nennt den Schritt und den Grund. Beheben Sie den genannten Teil der Datei in einem Texteditor und öffnen Sie sie erneut.

<a id="report-import-syntax-at_position"></a>
### Das Dictionary hat an der genannten Zeile und Spalte einen Syntaxfehler

Die Datei verletzt dort die Dictionary-Syntax: ein fehlendes `;`, eine nicht geschlossene Klammer, geschweifte Klammer, Zeichenkette oder ein Kommentar, oder ein Wort, wo keines hingehört. Öffnen Sie die Datei an dieser Zeile in einem Texteditor; der Fehler liegt oft kurz davor. OpenFOAM würde auch daran abbrechen.

<a id="report-import-syntax-unexpected_end"></a>
### Das Dictionary endet mitten in einem Eintrag

Etwas wurde geöffnet und nie geschlossen: eine Klammer, eine geschweifte Klammer, eine Zeichenkette oder ein Kommentar. Suchen Sie die Öffnung ohne Gegenstück.

<a id="report-import-syntax-unterminated_comment"></a>
### Ein Kommentar `/*` wird nie geschlossen

Alles danach wurde als Kommentar gelesen. Schließen Sie ihn mit `*/`.

<a id="report-import-syntax-unterminated_string"></a>
### Eine Zeichenkette in Anführungszeichen wird nie geschlossen

Fügen Sie das schließende `"` hinzu.

<a id="report-import-type_made_after_blockmesh"></a>
### Ein Patch hat einen Typ, den ein Hilfsprogramm nach blockMesh erzeugt

Manche Patch-Typen erzeugt ein Hilfsprogramm nach blockMesh, nicht blockMesh selbst; die Meldung nennt das Hilfsprogramm. blockMesh kann sie nicht aus einem blockMeshDict bauen. Geben Sie dem Patch einen einfachen Typ (`patch` oder `wall`) und lassen Sie das Hilfsprogramm ihn in den gekoppelten verwandeln, etwa mit einer [nicht-konformen Kopplung](reference.md#couples-window).

<a id="report-import-unknown_transform"></a>
### Ein gekoppelter Patch hat eine Transformation, die OpenFOAM 14 nicht kennt

OpenFOAM 14 kennt die Transformationen none, rotational und translational. Der Patch wurde stattdessen mit automatischer Transformation gelesen. Setzen Sie die gemeinte Transformation im [Patch-Editor](reference.md#patch_editor-window).

## Tasten

<a id="report-keys-key_clash"></a>
### Eine Taste ist mit mehreren Befehlen belegt

Nur der genannte Befehl wird ausgeführt. Ändern Sie eine der Tasten auf der Seite Tasten der [Einstellungen](reference.md#preferences-window).

<a id="report-keys-unknown_action"></a>
### Die eigene Tastenbelegung nennt einen Befehl, den es nicht gibt

Sie stammt vielleicht aus einer anderen Version von gui4blockMesh. Die Zeile wird übersprungen; die anderen Tasten funktionieren. Setzen Sie die Tasten auf der Seite Tasten der [Einstellungen](reference.md#preferences-window) neu, um eine saubere Tastenbelegung zu schreiben.

<a id="report-keys-unknown_key"></a>
### Die eigene Tastenbelegung nennt einen Tastennamen, den gui4blockMesh nicht kennt

Die Belegung wird übersprungen. Setzen Sie die Taste auf der Seite Tasten der [Einstellungen](reference.md#preferences-window) neu.

## Patches

<a id="report-patches-both_patches_need_faces"></a>
### Die Transformation zu ermitteln braucht Flächen in beiden Patches

Die Transformation wird aus den Flächen der beiden Patches ermittelt. Weisen Sie beiden Flächen von Blöcken zu und ermitteln Sie sie dann erneut, oder geben Sie die Transformation im [Patch-Editor](reference.md#patch_editor-window) ein.

<a id="report-patches-faces_without_patch"></a>
### Die Flächen sind noch in keinem Patch

Gruppen enthalten Patches, also müssen Flächen in einem [Patch](glossary.md#glossary-patch) sein, bevor ihre Patches einer Gruppe beitreten können. Weisen Sie sie zuerst mit [Patch](reference.md#command-mesh-assign_patch) (`P`) zu.

<a id="report-patches-kept_entries_lost"></a>
### Ein Patch hat aus der Datei behaltene Einträge verloren

gui4blockMesh behält Patch-Einträge, die es nicht abbildet, aber nur für den Typ, für den sie geschrieben wurden. Der Typ des Patches hat sich geändert, also entfielen sie. Rückgängig bringt sie zurück.

<a id="report-patches-name_taken"></a>
### Ein anderer Patch hat diesen Namen

Patch-Namen müssen eindeutig sein. Wählen Sie einen anderen Namen, oder legen Sie die Flächen in den vorhandenen Patch.

<a id="report-patches-type_needs_neighbour"></a>
### Ein gekoppelter Patch-Typ braucht seinen Nachbar-Patch

`cyclic`, `cyclicSlip` und die mapped-Typen nehmen ihre Werte von einem anderen Patch. Wählen Sie den Nachbarn im [Patch-Editor](reference.md#patch_editor-window), bevor Sie anwenden.

<a id="report-patches-unassigned_already"></a>
### Die gewählten Flächen sind bereits in keinem Patch

Sie kommen zum [Standard-Patch](glossary.md#glossary-default_patch). Nichts hat sich geändert.

<a id="report-patches-uncoupled"></a>
### Ein Patch ist nicht mehr gekoppelt und hat jetzt einen einfachen Typ

Sein Nachbar bekam einen anderen Typ oder wurde mit einem anderen Patch gekoppelt, also bekam diese Seite einen einfachen Typ. Koppeln Sie ihn im [Patch-Editor](reference.md#patch_editor-window) erneut, wenn Sie das nicht wollten.

## Das Programm

<a id="report-program-autosave_not_removed"></a>
### Eine alte automatische Sicherung konnte nicht entfernt werden

Die Arbeit ist exportiert, also geht nichts verloren. Beim nächsten Öffnen des Dictionarys wird die alte Arbeit vielleicht wieder angeboten; verwerfen Sie sie.

<a id="report-program-autosave_not_saved"></a>
### Die automatische Sicherung konnte nicht geschrieben werden

Nicht exportierte Arbeit ist nicht geschützt, bis die nächste automatische Sicherung gelingt. Exportieren Sie zur Sicherheit, und prüfen Sie, dass `~/.gui4blockMesh` beschreibbar ist. Siehe den [Wiederherstellungsdialog](reference.md#recovery-window).

<a id="report-program-autosave_unreadable"></a>
### Die automatische Sicherung konnte nicht gelesen werden

Sie war beschädigt und wurde beiseitegelegt, also gibt es nichts wiederherzustellen. Das Dictionary wurde so geöffnet, wie es aus der Datei gelesen wurde.

<a id="report-program-dictionary_changed_outside"></a>
### Das Dictionary wurde anderswo geändert, seit Sie es zuletzt offen hatten

gui4blockMesh führt zu jedem Dictionary eigene Aufzeichnungen, etwa die Ansicht, in der Sie es verlassen haben. Da sich die Datei außerhalb von gui4blockMesh geändert hat, passen diese vielleicht nicht mehr, also wurden sie nicht verwendet. Das Dictionary selbst wurde wie üblich gelesen.

<a id="report-program-edit_failed"></a>
### Eine Bearbeitung konnte nicht ausgeführt werden

Etwas im Netz stand im Weg; die Meldung nennt den Grund. Nichts wurde geändert, das Netz ist also wie zuvor.

<a id="report-program-export_impossible"></a>
### Nichts konnte exportiert werden

Die Meldung nennt den Grund: kein vollständiger Block, oder eine Einheit oder ein scale, die nicht geschrieben werden können. Nichts wurde geschrieben. Beheben Sie das Genannte, und exportieren Sie erneut.

<a id="report-program-file_not_opened"></a>
### Ein Dictionary konnte nicht geöffnet werden

Die Meldung nennt den Grund, meist einen Syntaxfehler mit Zeile und Spalte. Beheben Sie ihn in einem Texteditor und öffnen Sie die Datei erneut.

<a id="report-program-file_unreadable"></a>
### Eine Datei konnte nicht gelesen werden

Die Meldung nennt den Grund, etwa eine fehlende Datei oder fehlende Rechte. Prüfen Sie den Pfad.

<a id="report-program-key_clash"></a>
### Eine Taste ist mit mehreren Befehlen belegt

Nur einer davon wird ausgeführt, der in der Meldung genannte. Ändern Sie die Tasten auf der Seite Tasten der [Einstellungen](reference.md#preferences-window).

<a id="report-program-model_unchecked"></a>
### Das Modell konnte nicht geprüft werden

Die Prüfungen konnten aus dem genannten Grund nicht laufen, also fehlen der Meldungsleiste vielleicht Probleme. Bearbeiten und Exportieren funktionieren weiter.

<a id="report-program-no_dictionary_in_case"></a>
### Der Case-Ordner enthält kein blockMeshDict

gui4blockMesh sucht in `system/`, in `system/<region>/` und in `constant/polyMesh/`. Prüfen Sie, dass Sie den Case-Ordner selbst gewählt haben, oder beginnen Sie mit [Neues blockMeshDict…](reference.md#command-file-new_dictionary) (`Ctrl+N`) ein neues Dictionary.

<a id="report-program-project_settings_not_saved"></a>
### Die Einstellungen des Projekts konnten nicht gespeichert werden

Sie gelten, bis das Dictionary geschlossen wird. Prüfen Sie, dass `~/.gui4blockMesh` beschreibbar ist.

<a id="report-program-project_state_not_saved"></a>
### Die Ansicht dieses Dictionarys konnte nicht gespeichert werden

Beim nächsten Mal öffnet sich das Dictionary mit der Standardansicht. Prüfen Sie, dass `~/.gui4blockMesh` beschreibbar ist.

<a id="report-program-project_state_unreadable"></a>
### Die gespeicherte Ansicht dieses Dictionarys konnte nicht gelesen werden

Das Dictionary wurde wie üblich geöffnet, nur ohne die Ansicht, in der Sie es verlassen haben.

<a id="report-program-recent_not_loaded"></a>
### Die Liste der zuletzt geöffneten Dictionarys konnte nicht geladen werden

Der Startbildschirm beginnt mit einer leeren Liste; Dictionarys zu öffnen füllt sie wieder.

<a id="report-program-recent_not_saved"></a>
### Die Liste der zuletzt geöffneten Dictionarys konnte nicht gespeichert werden

Der Startbildschirm führt das Dictionary beim nächsten Mal vielleicht nicht auf. Prüfen Sie, dass `~/.gui4blockMesh` beschreibbar ist.

<a id="report-program-relation_not_held"></a>
### Eine Beziehung ist gerade nicht erfüllt

Die [Beziehung](glossary.md#glossary-relation) war nach der letzten Änderung nicht erfüllt, etwa direkt nachdem sie aus der Datei gelesen wurde. Die nächste Bearbeitung in ihrer Nähe erfüllt sie, oder verwenden Sie Lösen im [Fenster Beziehungen und Sperren](reference.md#relations-window).

<a id="report-program-settings_not_loaded"></a>
### Ihre Einstellungen konnten nicht geladen werden

gui4blockMesh startete mit seinen Standardwerten. War die Einstellungsdatei unter `~/.gui4blockMesh` beschädigt, wurde sie beiseitegelegt; Ihre Einstellungen erneut zu setzen schreibt eine neue.

<a id="report-program-settings_not_saved"></a>
### Ihre Einstellungen konnten nicht gespeichert werden

Sie gelten, bis gui4blockMesh geschlossen wird, gehen danach aber verloren. Prüfen Sie, dass `~/.gui4blockMesh` beschreibbar ist.

<a id="report-program-write_failed"></a>
### Die Datei konnte nicht geschrieben werden

Oft ist der Ordner schreibgeschützt, der Datenträger voll, oder ein anderes Programm hält die Datei. Nichts wurde geändert: Die alte Datei ist noch da. Beheben Sie die Ursache, oder wählen Sie im [Exportdialog](reference.md#export-window) eine andere Datei.

## Beziehungen und Sperren

<a id="report-relations-broke_to_edit"></a>
### Beziehungen wurden für eine Bearbeitung aufgehoben

Die Bearbeitung konnte sie nicht erhalten, und die Einstellungen sagen, in diesem Fall Beziehungen aufzuheben. Die aufgehobenen Beziehungen werden genannt und entfernt. Rückgängig bringt sie mit der zurückgenommenen Bearbeitung zurück.

<a id="report-relations-corners_moved"></a>
### Beziehungen haben Blockecken verschoben

Um die [Beziehungen](glossary.md#glossary-relation) erfüllt zu halten, wurden die genannten Ecken mit Ihrer Bearbeitung verschoben. Rückgängig nimmt alles in einem Schritt zurück.

<a id="report-relations-kind_takes_pick_first"></a>
### Eine Beziehung braucht zuerst eine andere Auswahl

Jede Art von Beziehung nimmt bestimmte Elemente, etwa zwei gerade Kanten oder einen Bogen und einen Punkt; die Meldung sagt, welche. Wählen Sie diese, und fügen Sie dann die Beziehung hinzu.

<a id="report-relations-points_kept_place"></a>
### Gesperrte Punkte behielten ihren Platz

Die Bearbeitung hätte [gesperrte](glossary.md#glossary-lock) Punkte verschoben, also wurden ihre gesperrten Koordinaten zurückgesetzt. Entsperren Sie sie mit [Entsperren](reference.md#command-mesh-unlock), wenn sie sich bewegen sollen.

<a id="report-relations-refused"></a>
### Eine Bearbeitung wurde abgelehnt, weil sie eine Beziehung brechen würde

Jede Bearbeitung hält die [Beziehungen](glossary.md#glossary-relation) erfüllt. Diese konnte es nicht, also hat sich nichts geändert; der Grund nennt die Beziehung im Weg. Bearbeiten Sie das andere Element der Beziehung, entfernen oder ändern Sie die Beziehung im [Fenster Beziehungen und Sperren](reference.md#relations-window), oder lassen Sie Bearbeitungen Beziehungen aufheben: siehe die nächste Erklärung.

<a id="report-relations-refused_alt_hint"></a>
### Eine Bearbeitung wurde abgelehnt; Alt halten, um die Beziehungen im Weg aufzuheben

Nichts hat sich geändert. Führen Sie die Bearbeitung erneut aus, während Sie Alt halten: Die Beziehungen im Weg werden dann aufgehoben und genannt, und die Bearbeitung wird ausgeführt.

<a id="report-relations-refused_setting_hint"></a>
### Eine Bearbeitung wurde abgelehnt; die Einstellungen können eine gehaltene Taste Beziehungen aufheben lassen

Nichts hat sich geändert, weil die Bearbeitung eine Beziehung brechen würde. Auf der Seite Bearbeiten der [Einstellungen](reference.md#preferences-window) lässt sich "Bearbeitungen, die Beziehungen widersprechen" so einstellen, dass das Halten von Alt stattdessen die Beziehungen im Weg aufhebt.

<a id="report-relations-removed_no_longer_fit"></a>
### Beziehungen wurden entfernt, weil sich ihre Elemente geändert haben

Eine Beziehung braucht Elemente einer bestimmten Art, etwa gerade Kanten oder Bögen. Nach der Bearbeitung waren diese es nicht mehr, also wurden die Beziehungen entfernt. Rückgängig bringt sie zurück.

<a id="report-relations-stopped_where_allowed"></a>
### Ein Ziehen hielt dort an, wo die Beziehungen es erlauben

Die Auswahl bewegte sich so weit, wie sie konnte, ohne eine Beziehung zu brechen, und hielt dort an. Ziehen Sie ein anderes Element, oder ändern Sie die Beziehung, die es hält.

<a id="report-relations-stops_edit"></a>
### Eine Beziehung verhindert diese Bearbeitung

Die genannten Beziehungen müssten brechen, damit die Bearbeitung geschieht, also wurde sie nicht ausgeführt. Ändern oder entfernen Sie sie im [Fenster Beziehungen und Sperren](reference.md#relations-window).

<a id="report-relations-swapped_roles"></a>
### Eine neue Beziehung wurde andersherum hinzugefügt: Das Element, das sich nicht bewegen kann, bleibt

Wenn eine Beziehung hinzugefügt wird, bleibt normalerweise das zuerst gewählte Element, und die anderen folgen. Hier war ein folgendes gesperrt oder verankert, oder die Beziehung ließ sich so herum nicht erfüllen, also wurden die Rollen beim Hinzufügen getauscht: Das Element, das sich nicht bewegen kann, bleibt, und die erste Auswahl folgt. Tauschen im [Fenster Beziehungen und Sperren](reference.md#relations-window) dreht sie wieder um, wo das geht.

## Muster und Punkte zusammenführen

<a id="report-replicate-not_merged"></a>
### Die Punkte wurden nicht zusammengeführt

Ein Zusammenführen, das einen Block flacher als einen Keil zusammenfallen ließe, wird abgelehnt: Zwei Ecken eines Blocks dürfen sich treffen, aber nicht mehr. Nichts hat sich geändert. Führen Sie weniger Punkte zusammen, oder löschen Sie zuerst den Block.

<a id="report-replicate-not_replicated"></a>
### Nichts wurde kopiert

Der Grund sagt, warum. Meist würde eine Kopie genau auf einem schon vorhandenen Block landen; prüfen Sie den Abstand oder den Winkel, oder verwenden Sie "eine Instanz auseinander". Ist das zu Kopierende nach einem Rückgängig weg, wählen Sie es erneut.

<a id="report-replicate-nothing_to_merge"></a>
### Keine zwei der ausgewählten Punkte liegen so nah wie die Toleranz

Nichts hat sich geändert. Erhöhen Sie die Toleranz im [Fenster Punkte zusammenführen](reference.md#merge_points-window), oder führen Sie stattdessen alle zu einem zusammen.

<a id="report-replicate-replicate_source_gone"></a>
### Was kopiert werden sollte, existiert nicht mehr

Es wurde rückgängig gemacht oder gelöscht, während das Fenster Muster offen war. Wählen Sie es erneut.

## Trennen

<a id="report-split-blocks_crossed"></a>
### Die Ebene schneidet Blöcke falsch

Diese Blöcke werden in der Warnfarbe gezeichnet. Siehe [warum das Netz nicht getrennt wurde](#report-split-not_split).

<a id="report-split-merging_blocks_split"></a>
### Trennen ist aus, solange zusammenfallende Punkte zusammengeführt werden

Trennen lässt Punkte der beiden Seiten übereinander liegen, und "Zusammenfallende Punkte zusammenführen" würde sie beim nächsten Verschieben wieder verschweißen. Schalten Sie es zuerst auf der Seite Bearbeiten der [Einstellungen](reference.md#preferences-window) aus.

<a id="report-split-not_split"></a>
### Das Netz wurde nicht getrennt

Der Grund sagt, warum:

- Die Ebene schneidet Blöcke so, dass die Teile keine Hexaeder wären: Sie muss die vier Kanten einer Richtung jedes Blocks schneiden, den sie trifft. Verschieben oder drehen Sie die Ebene, oder schneiden Sie die Blöcke zuerst mit [Unterteilen](reference.md#command-mesh-subdivide) (`Ctrl+R`).

- Zwischen den beiden Seiten liegt keine Fläche: Die Ebene verfehlt das Netz oder berührt nur seine Außenseite.

Nichts hat sich geändert; die Blöcke im Weg sind ausgewählt.

## Unterteilen und verbinden

<a id="report-subdivide-not_joined"></a>
### Zwei Blöcke ließen sich nicht verbinden

Verbinden braucht zwei Blöcke, die eine Fläche mit vier Ecken teilen, in derselben [Region](glossary.md#glossary-cell_zone) liegen und zusammen ein einwandfreies Hexaeder ergeben, und die Punkte der gemeinsamen Fläche dürfen zu nichts anderem gehören. Der Grund nennt, was fehlt. Eine Seite, deren Flächen in zwei verschiedenen Patches liegen, lässt sich ebenfalls nicht verbinden: Weisen Sie sie zuerst einem Patch zu.

<a id="report-subdivide-not_subdivided"></a>
### Ein Schnitt ließ sich nicht ausführen

Ein Schnitt läuft als Ring durch jeden Block entlang von ihm, damit die Nachbarn weiter zusammenpassen. Der Grund sagt, wo das scheitert:

- Der Ring trifft eine Kante oder einen Block, den er schon an anderer Stelle schneidet, oder würde einen Block in zwei Richtungen schneiden: Die Blöcke sind so angeordnet, dass der Ring auf sich selbst zurückkommt. Schneiden Sie anderswo, oder schneiden Sie die Blöcke in einer anderen Richtung.

- Die Kante gehört zu keinem Block: Nur Blockkanten können geschnitten werden.

- Eine Fläche, die der Ring nur auf einer Seite kreuzt: Eine lose Fläche liegt an den Blöcken. Löschen Sie sie, oder bauen Sie ihren Block.

Nichts hat sich geändert.

<a id="report-subdivide-pick_two_blocks"></a>
### Verbinden braucht genau zwei gewählte Blöcke

Wählen Sie die zwei Blöcke, mit dem Blockfilter ([Blöcke](reference.md#command-selection-filter_blocks) (`4`)), und verbinden Sie sie dann.

## Vorlagen

<a id="report-templates-not_created"></a>
### Ein neues Dictionary wurde nicht erstellt

Der Grund wird genannt: Die Vorlage ließ sich aus den Maßen nicht bauen, oder die Datei konnte nicht geschrieben werden. Nichts wurde geschrieben.

<a id="report-templates-not_created_exists"></a>
### Ein neues Dictionary wurde nicht erstellt: Die Datei existiert bereits

Eine Vorlage überschreibt nie eine Datei. Wählen Sie einen anderen Ordner oder Namen, oder öffnen Sie die vorhandene Datei.

<a id="report-templates-not_inserted"></a>
### Eine Vorlage wurde nicht eingefügt

Der Grund wird genannt, meist Maße, die keinen richtigen Block ergeben, etwa ein Innenradius über dem äußeren. Nichts hat sich geändert.

## Werkzeuge

<a id="report-tools-scale_factor_minimum"></a>
### Skalierungsfaktoren gehen nicht unter ein Minimum

Ein Faktor von 0 würde die Auswahl zusammenfallen lassen, und ein negativer würde sie spiegeln und umstülpen. Zum Spiegeln verwenden Sie [Spiegeln](reference.md#command-mesh-mirror).

## Bewegen

<a id="report-transform-lasso_not_built"></a>
### Die Lasso-Auswahl ist noch nicht gebaut

Die Taste ist dafür reserviert. Verwenden Sie solange das Rahmenwerkzeug, [Rahmen](reference.md#command-tool-box) (`B`).

<a id="report-transform-points_merged_on_landing"></a>
### Verschobene Punkte landeten auf anderen Punkten und wurden zusammengeführt

"Zusammenfallende Punkte zusammenführen" ist in den [Einstellungen](reference.md#preferences-window) an, also werden Punkte, die genau auf anderen landen, zu einem. Rückgängig nimmt es zurück.

<a id="report-transform-points_not_merged"></a>
### Verschobene Punkte landeten auf anderen, konnten aber nicht zusammengeführt werden

Der Grund wird genannt, etwa ein Block, der zu weit zusammenfallen würde. Die Punkte bleiben übereinander, nicht zusammengeführt; schieben Sie sie auseinander, oder führen Sie sie mit [Punkte zusammenführen…](reference.md#command-mesh-merge_points) zusammen.

<a id="report-transform-points_stayed_on_geometry"></a>
### Auf Geometrie projizierte Punkte blieben darauf

Ein projizierter Punkt gehört zu seiner Oberfläche, also nimmt ihn das Verschieben der Auswahl nicht von ihr herunter. Um ihn frei zu bewegen, entfernen Sie zuerst seine Projektion.
