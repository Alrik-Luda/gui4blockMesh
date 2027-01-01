# Erklärungen der Prüfmeldungen

Warum die Prüfung meldet, was sie meldet, und wie es zu beheben ist. Jeder Eintrag ist nach
seiner Meldung in `report/check.md` benannt (`report::check::INSIDE_OUT_BLOCK` wird von
`help::report::check::INSIDE_OUT_BLOCK` erklärt). Die Fehler kommen zuerst: woran blockMesh,
oder das Hilfsprogramm danach, abbricht.

## arc_angle_not_positive
tip: Ein durch Winkel und Achse gegebener Bogen hat einen Winkel von 0° oder weniger

OpenFOAM 14 baut einen durch Winkel und Achse gegebenen Bogen nur für einen Winkel über 0°.
In welche Richtung er dreht, ergibt sich aus der Achse: Um andersherum zu drehen, lassen Sie
den Winkel positiv und kehren die Achse um.

Öffnen Sie die Kante im [[help::edit_edge::WINDOW|Kanteneditor]] und geben Sie ihr einen
positiven Winkel mit der entgegengesetzten Achse, oder stellen Sie auf "ein Punkt darauf"
um.

## arc_point_on_line
tip: Der Punkt, durch den ein Bogen geht, liegt auf der geraden Linie zwischen seinen Enden

Drei Punkte auf einer Linie haben keinen Kreis durch sich, also bricht blockMesh mit "lies
on the line of edge" ab. Das geschieht, wenn der Punkt eines Bogens auf die Linie verschoben
wurde, oder die Enden so verschoben wurden, dass die Linie durch ihn läuft.

Verschieben Sie die Raute des Bogens mit [[help::command::transform::MOVE]] von der Linie
weg, setzen Sie im [[help::edit_edge::WINDOW|Kanteneditor]] einen Radius, oder machen Sie
die Kante mit [[help::command::mesh::EDGE_STRAIGHT]] gerade.

## arc_zero_axis
tip: Ein durch Winkel und Achse gegebener Bogen hat eine Achse der Länge null

Eine Achse der Länge null gibt keine Richtung zum Drehen vor, also lässt sich der Bogen nicht
bauen. Geben Sie im [[help::edit_edge::WINDOW|Kanteneditor]] eine Achse mit Länge ein, oder
geben Sie den Bogen stattdessen durch einen Punkt darauf an.

## block_not_writable
tip: Ein Block verwendet einen Punkt, den es nicht mehr gibt

Der Block verweist auf einen Punkt, den es nicht mehr gibt, also kann er nicht geschrieben
werden und wird aus der Datei ausgelassen. Löschen Sie den Block mit
[[help::command::edit::DELETE]] und bauen Sie ihn aus vorhandenen Punkten neu.

## couple_name_invalid
tip: Eine nicht-konforme Kopplung hat einen leeren, doppelten oder unbrauchbaren Namen

Jede Kopplung wird ein Eintrag von `createNonConformalCouplesDict`, und ihr Name wird Teil
der Patch-Namen `<name>_on_<patch>`. Er muss ein einzelnes Wort sein, das keine andere
Kopplung verwendet. Benennen Sie sie im [[help::couples::WINDOW|Fenster Nicht-konforme
Kopplungen]] um.

## couple_patch_coupled
tip: Eine Seite einer nicht-konformen Kopplung hat bereits einen gekoppelten Typ

createNonConformalCouples fügt seine eigenen gekoppelten Patches neben den zwei
ursprünglichen hinzu, die normalerweise einfach `patch` oder `wall` sind. Ein ursprünglicher,
der bereits `cyclic` oder gemappt ist, würde doppelt gekoppelt. Geben Sie ihm im
[[help::patch_editor::WINDOW|Patch-Editor]] den Typ `patch` oder `wall`.

## couple_patch_missing
tip: Eine nicht-konforme Kopplung nennt einen Patch, den es nicht gibt

createNonConformalCouples bricht ab, wenn es einen zu koppelnden Patch nicht findet. Der
Patch wurde vielleicht außerhalb von gui4blockMesh umbenannt oder gelöscht. Wählen Sie für
diese Seite im [[help::couples::WINDOW|Fenster Nicht-konforme Kopplungen]] einen vorhandenen
Patch, oder entfernen Sie die Kopplung.

## couple_with_itself
tip: Eine nicht-konforme Kopplung hat auf beiden Seiten denselben Patch

Eine Kopplung verbindet zwei verschiedene Patches. Wählen Sie im
[[help::couples::WINDOW|Fenster Nicht-konforme Kopplungen]] für eine Seite einen anderen
Patch.

## couple_zero_axis
tip: Eine nicht-konforme Kopplung dreht um eine Achse der Länge null

Eine rotationale Transformation braucht eine Achse, um die sie dreht. Geben Sie im
[[help::couples::WINDOW|Fenster Nicht-konforme Kopplungen]] eine Achse mit Länge ein, oder
lassen Sie sie aus der Geometrie ermitteln.

## cyclic_face_count_mismatch
tip: Zwei cyclic-Patches haben verschieden viele Netzflächen

Ein `cyclic`-Patch koppelt jede seiner Flächen an eine Fläche seines Nachbarn, also brauchen
beide Seiten gleich viele Netzflächen: Die Blockflächen auf jeder Seite müssen in gleich
viele Zellen geteilt sein. Vergleichen Sie die [[help::glossary::CELL_COUNT|Zellanzahlen]]
der Blöcke auf beiden Seiten im [[help::edit_block::WINDOW|Blockeditor]] und gleichen Sie
sie an. Können die Flächen nicht übereinstimmen, koppeln Sie die Seiten stattdessen
nicht-konform.

## cyclic_geometry_mismatch
tip: Die Transformation eines cyclic-Paars trägt eine Seite nicht auf die andere

OpenFOAM 14 prüft, dass die Transformation zwischen einem cyclic-Paar den Mittelpunkt eines
Patches auf den Mittelpunkt des anderen trägt, innerhalb der Längenskala des Patches mal der
Abgleichtoleranz. Hier verfehlt sie es, also bricht OpenFOAM ab.

Entweder haben die Flächen der zwei Patches nicht dieselbe Form, oder die Transformation ist
falsch. Verwenden Sie im [[help::patch_editor::WINDOW|Patch-Editor]] "Aus der Geometrie
ermitteln", oder prüfen Sie Achse, Mittelpunkt, Winkel oder Abstand. Stellen Sie sicher, dass
jeder Patch die gemeinten Flächen enthält.

## diagonal_collapse
tip: Ein Block lässt eine Ecke auf die gegenüberliegende Ecke einer Fläche zusammenfallen

Ein Block kann eine Kante zusammenfallen lassen, um einen Keil zu bilden, indem zwei
benachbarte Ecken denselben Punkt bekommen. Eine Ecke auf die diagonal gegenüberliegende
Ecke einer Fläche fallen zu lassen faltet die Fläche und ergibt keine brauchbaren Zellen.
Schieben Sie einen der zwei Punkte weg, oder bauen Sie den Block mit
[[help::command::create::BLOCK]] aus den richtigen Ecken neu.

## face_in_two_patches
tip: Eine Randfläche steht in zwei Patches

Jede Randfläche gehört zu einem [[help::glossary::PATCH|Patch]], und blockMesh scheitert an
einer Fläche, die schon zu einem anderen gehört. Wählen Sie die Fläche und legen Sie sie mit
[[help::command::mesh::ASSIGN_PATCH]] in den einen Patch, den sie haben soll.

## grading_ratio_invalid
tip: Eine Gradierung hat ein Expansionsverhältnis von null, weniger, oder keine Zahl

Ein [[help::glossary::EXPANSION_RATIO|Expansionsverhältnis]] ist die letzte Zelle über der
ersten, muss also eine positive Zahl sein; OpenFOAM 14 nimmt keine negative. Geben Sie der
Richtung im [[help::edit_block::WINDOW|Blockeditor]] ein positives Verhältnis; eine dort
eingegebene negative Zahl ergibt ihren Kehrwert.

## grading_segment_empty
tip: Ein Gradierungssegment bekommt keine Zellen

Jedes [[help::glossary::GRADING_SEGMENT|Segment]] bekommt seinen Anteil an den Zellen,
gerundet. Bei wenigen Zellen oder einem kleinen Zellanteil kann das auf keine abrunden, und
blockMesh kann das Segment nicht setzen. Geben Sie der Richtung mehr Zellen, erhöhen Sie den
Zellanteil des Segments, oder entfernen Sie das Segment im
[[help::edit_block::WINDOW|Blockeditor]].

## grading_segment_invalid
tip: Ein Gradierungssegment hat einen Anteil oder ein Verhältnis, das keine positive Zahl ist

Ein Segment sind drei positive Zahlen: sein Anteil an der Länge, sein Anteil an den Zellen
und sein Expansionsverhältnis. Korrigieren Sie das Segment im
[[help::edit_block::WINDOW|Blockeditor]].

## incompatible_transforms
tip: Zwei gekoppelte Patches haben Transformationen, die nicht zusammenpassen

Die zwei Seiten eines gekoppelten Paars müssen übereinstimmen: Die Transformation jeder Seite
muss die Umkehrung der anderen sein, mit entgegengesetztem Winkel oder Abstand. OpenFOAM 14
bricht mit "incompatible transforms" ab. Setzen Sie im
[[help::patch_editor::WINDOW|Patch-Editor]] eine Seite und verwenden Sie "Beide Seiten
koppeln", um der anderen die Umkehrung zu geben.

## inside_out_block
tip: Die Ecken eines Blocks sind linkshändig geordnet, also ist er umgestülpt

blockMesh braucht die Ecken jedes [[help::glossary::BLOCK|Blocks]] in rechtshändiger
Reihenfolge: Die Flächen müssen nach außen zeigen. Ein Block, gebaut aus Punkten, die in
falscher Reihenfolge gewählt oder gespiegelt wurden, kann umgestülpt enden.

[[help::command::mesh::REORDER_VERTICES]] dreht ihn richtig herum, ohne etwas zu bewegen, und
seine Zellanzahlen und Gradierung gehen mit ihren Richtungen.

## internal_face_in_patch
tip: Eine Fläche zwischen zwei Blöcken steht in einem Patch

Patches enthalten nur Randflächen. Eine Fläche zwischen zwei Blöcken liegt im Netz, und
blockMesh scheitert, wenn ein Patch sie aufführt. Nehmen Sie die Fläche mit
[[help::command::assign::UNASSIGN]] im Fenster Patch zuweisen aus ihrem Patch.

## merge_pair_unknown_patch
tip: mergePatchPairs nennt einen Patch, den es nicht gibt

`mergePatchPairs` des Dictionarys nennt Patch-Paare, die blockMesh zusammennähen soll. Ein
Name, den kein Patch hat, lässt blockMesh abbrechen. Der Patch wurde vielleicht umbenannt
oder gelöscht; geben Sie einem Patch wieder diesen Namen, oder bearbeiten Sie den Eintrag
`mergePatchPairs` des Dictionarys.

## neighbour_is_itself
tip: Ein gekoppelter Patch nennt sich selbst als Nachbarn

Ein gekoppelter Patch nimmt Werte von einem anderen Patch. OpenFOAM 14 bricht ab, wenn er
sich selbst nennt. Wählen Sie im [[help::patch_editor::WINDOW|Patch-Editor]] den richtigen
Nachbarn.

## neighbour_missing
tip: Ein gekoppelter Patch nennt einen Nachbarn, den es nicht gibt

Der Nachbar wurde vielleicht umbenannt oder gelöscht. Wählen Sie im
[[help::patch_editor::WINDOW|Patch-Editor]] einen vorhandenen Patch als Nachbarn, oder geben
Sie dem Patch einen einfachen Typ.

## neighbour_type_differs
tip: Der Nachbar eines cyclic-Patches ist nicht cyclic

Die zwei Seiten eines `cyclic`-Paars müssen beide cyclic sein und jeweils die andere nennen;
sonst bricht OpenFOAM 14 ab. Verwenden Sie im [[help::patch_editor::WINDOW|Patch-Editor]]
"Beide Seiten koppeln", um dem Nachbarn den passenden Typ zu geben.

## no_blocks
tip: Es gibt keinen Block zu schreiben

blockMesh braucht mindestens einen [[help::glossary::BLOCK|Block]]. Punkte, Kanten und
Flächen allein ergeben kein Netz. Bauen Sie einen Block mit
[[help::command::create::BLOCK]], lassen Sie einen mit [[help::command::create::EXTRUDE]] aus
einer Fläche wachsen, oder beginnen Sie mit einer [[help::templates::WINDOW|Vorlage]].

## patch_face_not_writable
tip: Eine Fläche eines Patches gehört zu keinem Block, der geschrieben werden kann

Ein Patch kann nur Flächen von Blöcken aufführen. Diese Fläche hat keinen Block, oder nur
einen, der ausgelassen wird, also wird sie aus dem Patch ausgelassen. Löschen Sie die
Fläche, oder bauen Sie den Block, den sie begrenzen soll.

## patch_name_invalid
tip: Ein Patch-Name ist kein einzelnes Wort

Ein Patch-Name wird ein Dictionary-Schlüsselwort, muss also ein Wort sein: keine
Leerzeichen, Anführungszeichen, Klammern, `;`, `,`, `/`, `$` oder `#`, und keine Zahl.
Benennen Sie den Patch im [[help::patch_editor::WINDOW|Patch-Editor]] um.

## shared_edge_cells
tip: Zwei Blöcke geben einer gemeinsamen Kante verschiedene Zellanzahlen

Die Zellen benachbarter Blöcke müssen sich Punkt für Punkt treffen, also muss jeder Block,
der eine Kante verwendet, sie in gleich viele Zellen teilen. Sonst scheitert blockMesh mit
inkonsistenten Punktlagen.

Setzen Sie die Anzahl einmal im [[help::edit_block::WINDOW|Blockeditor]]: Eine dort gesetzte
Anzahl geht auf jeden Block über, der entlang dieser Richtung verbunden ist.

## shared_edge_grading
tip: Zwei Blöcke gradieren eine gemeinsame Kante verschieden

Wie die Zellanzahl muss die [[help::glossary::GRADING|Gradierung]] einer Kante in jedem
Block, der sie verwendet, gleich sein, sonst treffen sich die Punkte entlang ihr nicht, und
blockMesh scheitert. Setzen Sie die Gradierung im [[help::edit_block::WINDOW|Blockeditor]]
oder im [[help::edit_edge::WINDOW|Kanteneditor]]; beide übertragen sie auf die Blöcke, die
die Kante teilen.

## sweep_face_collapsed
tip: Eine Sweep-Fläche hat weniger als vier Punkte

Eine `sweep`-Fläche lässt sich nur mit vier Ecken vernetzen. Geben Sie der Fläche vier
verschiedene Punkte.

## sweep_fraction_outside
tip: Der Drehanteil einer Sweep-Fläche liegt außerhalb von 0 bis 1

Eine `sweep`-Fläche schiebt ein Paar ihrer Kanten zum anderen, und ihr Drehanteil sagt, wie
weit sich die geschobenen Kanten drehen, um einer Biegung des Pfades zu folgen: 0 gar nicht,
1 ganz. blockMesh bricht bei jedem Wert außerhalb von 0 bis 1 ab. Korrigieren Sie ihn im
Dictionary.

## too_many_cells
tip: Das Netz hat mehr Punkte, als OpenFOAM nummerieren kann

OpenFOAM nummeriert Punkte und Zellen mit 32 Bit, also bis 2147483647, und blockMesh zählt die
Punkte jedes Blocks, bevor es die gemeinsamen zusammenführt. Suchen Sie eine vertippte
[[help::glossary::CELL_COUNT|Zellanzahl]] in dem Block, den die Meldung nennt, im
[[help::edit_block::WINDOW|Blockeditor]].

## two_dimensional_cells
tip: Ein Block zwischen zwei empty- oder wedge-Flächen hat mehr als eine Zelle quer

Ein 2D-Netz ist zwischen seinen `empty`- oder `wedge`-Flächen eine Zelle dick. Setzen Sie die
[[help::glossary::CELL_COUNT|Zellanzahl]] quer dazu im [[help::edit_block::WINDOW|Blockeditor]]
auf 1, oder geben Sie den Flächen einen anderen [[help::glossary::PATCH_TYPE|Typ]], wenn das
Netz 3D sein soll.

## unknown_geometry
tip: Eine Projektion nennt Geometrie, die das Dictionary nicht definiert

`project` nennt eine Oberfläche der [[help::glossary::GEOMETRY|Geometrie]] des Dictionarys,
und blockMesh bricht ab, wenn es keine dieses Namens gibt. Projizieren Sie mit
[[help::command::mesh::EDGE_PROJECT]] auf eine vorhandene Oberfläche, fügen Sie die
Oberfläche im [[help::geometry::WINDOW|Geometriefenster]] hinzu, oder machen Sie das Element
wieder einfach.

## zero_rotation_axis
tip: Ein gekoppelter Patch dreht um eine Achse der Länge null

Eine rotationale Transformation braucht eine Achse, um die sie dreht. Geben Sie im
[[help::patch_editor::WINDOW|Patch-Editor]] eine Achse mit Länge ein, oder verwenden Sie
"Aus der Geometrie ermitteln".

## arc_axis_along_edge
tip: Die Achse eines Bogens läuft entlang der Kante, also zeichnet blockMesh ihn gerade

Ein durch Winkel und Achse gegebener Bogen dreht um die Achse. Läuft die Achse entlang der
Linie zwischen den Enden des Bogens, gibt es nichts zum Herumdrehen, und blockMesh macht die
Kante gerade. Geben Sie die Achse im [[help::edit_edge::WINDOW|Kanteneditor]] senkrecht zur
Kante an, oder machen Sie die Kante mit [[help::command::mesh::EDGE_STRAIGHT]] absichtlich
gerade.

## arc_full_turn
tip: Ein Bogen dreht einen vollen Kreis oder mehr

Eine Kante läuft von einem Punkt zu einem anderen, also läuft ein Bogen, der 360° oder mehr
dreht, unterwegs an seinem eigenen Ende vorbei. Geben Sie ihm einen Winkel unter 360°, oder
teilen Sie die Kurve auf zwei Kanten auf.

## block_name_invalid
tip: Der Name eines Blocks ist kein einzelnes Wort, oder ein anderer Block hat ihn

Blöcke können im Dictionary Namen tragen. Ein Name muss ein Wort sein, und keine zwei Blöcke
dürfen einen teilen; ein unbrauchbarer Name wird aus der Datei ausgelassen. Sonst ändert sich
nichts: Der Block wird wie zuvor geschrieben, ohne seinen Namen.

## block_zone_invalid
tip: Der Regionsname eines Blocks ist kein einzelnes Wort

Die [[help::glossary::CELL_ZONE|Region]] eines Blocks wird der Name einer Zellzone, muss also
ein Wort sein. Der unbrauchbare Name wird aus der Datei ausgelassen. Geben Sie dem Block im
[[help::edit_block::WINDOW|Blockeditor]] oder mit [[help::command::mesh::ASSIGN_REGION]] eine
richtige Region.

## broken_block
tip: Ein Block hat eine Kante, Fläche oder einen Punkt verloren und wird aus seinen Ecken geschrieben

Etwas, das der Block verwendete, wurde entfernt, ohne dass der Block neu gebaut wurde. Der
Block wird weiterhin geschrieben, aus seinen acht Eckpunkten, also ist die Datei in Ordnung;
in der Ansicht fehlt ihm aber vielleicht eine Kante oder Fläche. Bauen Sie die fehlenden
Teile neu, oder löschen Sie den Block und erstellen Sie ihn erneut.

## broken_face
tip: Eine Fläche hat eine Kante oder einen Punkt verloren

Etwas, das die Fläche verwendete, wurde entfernt. Bauen Sie die fehlende Kante neu, oder
löschen Sie die Fläche und erstellen Sie sie mit [[help::command::create::FACE]] erneut.

## cell_size_jump
tip: Zellen ändern ihre Größe stark, wo zwei Blöcke sich treffen

Die Zellen jedes Blocks können gleichmäßig sein, aber wo zwei Blöcke sich treffen, können die
Zellen auf einer Seite viel größer sein als auf der anderen. Die meisten Löser verlieren an
einem solchen Sprung Genauigkeit.

Gradieren Sie die Zellen des größeren Blocks zur gemeinsamen Fläche hin, sodass sie bei der
Größe ihrer Nachbarn beginnen, oder geben Sie dem größeren Block mehr Zellen. Beides wird im
[[help::edit_block::WINDOW|Blockeditor]] gesetzt.

## couples_written
tip: Der Export hat die nicht-konformen Kopplungen für createNonConformalCouples geschrieben

blockMesh baut die zwei Seiten jeder Kopplung als einfache Patches. Um sie zu koppeln, führen
Sie nach blockMesh createNonConformalCouples aus; es liest das neben das blockMeshDict
geschriebene Dictionary. Die Felder des Case brauchen außerdem
`#includeEtc "caseDicts/setConstraintTypes"`, damit die neuen Patches ihre Bedingungen
bekommen. Siehe das [[help::couples::WINDOW|Fenster Nicht-konforme Kopplungen]].

## curve_is_a_point
tip: Eine gekrümmte Kante hat keine Länge

Die Enden und alle Punkte dieser gekrümmten Kante liegen an derselben Stelle. Machen Sie eine
Linie daraus oder rücken Sie ihre Enden auseinander.

## curve_points_coincide
tip: Zwei benachbarte Punkte einer gekrümmten Kante liegen aufeinander

Eine Kurve, die zweimal hintereinander durch dieselbe Stelle geht, hat dort keine Richtung,
was ihr einen Knick oder eine Schleife geben kann. Verschieben Sie einen der Punkte, oder
entfernen Sie ihn im [[help::edit_edge::WINDOW|Kanteneditor]].

## cyclic_cells_do_not_meet
tip: Die Zellen auf den beiden Seiten eines cyclic-Paars liegen sich nicht gegenüber

Ein `cyclic`-Paar koppelt die erste Zellfläche des einen Patches mit der ersten des anderen,
und so weiter. Beide Seiten brauchen also die gleichen Netzpunkte, nur verschoben oder
gedreht: gleich viele Zellen, die gleiche Gradierung und die gleichen Kurven auf
entsprechenden Kanten. Bearbeiten Sie die Kanten einer Seite im
[[help::edit_edge::WINDOW|Kanteneditor]], oder machen Sie eine Seite mit
[[help::command::mesh::LINEAR_PATTERN]] aus der anderen.

## wedge_oblique
tip: Ein wedge-Patch liegt an keiner Koordinatenebene an

OpenFOAM bestimmt die Achse eines achsensymmetrischen Netzes aus seinen `wedge`-Patches.
Jeder muss bis auf wenige Grad an der xy-, xz- oder yz-Ebene liegen. Drehen Sie alle Blöcke
mit dem Werkzeug Drehen.

## wedge_in_coordinate_plane
tip: Ein wedge-Patch liegt genau in einer Koordinatenebene

Die beiden `wedge`-Patches müssen gleichmäßig zu beiden Seiten einer Koordinatenebene liegen.
Dieser liegt in ihr, wie es geschieht, wenn ein Keil von der Ebene aus statt um sie herum
gezeichnet wird. Drehen Sie alle Blöcke mit dem Werkzeug Drehen um den halben Keilwinkel um
die Achse zurück.

## face_of_many_blocks
tip: Mehr als zwei Blöcke haben dieselbe Fläche

Eine Fläche liegt zwischen zwei Blöcken oder außen an einem. Ein dritter Block an ihr
überschneidet sich mit einem der anderen. Entfernen Sie den überzähligen Block oder bauen Sie
ihn auf einer anderen Fläche auf.

## wedge_not_flat
tip: Ein wedge-Patch ist keine Ebene

Alle Flächen eines `wedge`-Patches müssen in einer Ebene durch die Achse liegen. Bringen Sie
die abweichenden Punkte darauf zurück, etwa indem Sie sie auf eine Bezugsebene setzen.

## merge_pair_apart
tip: Zwei Patches, die blockMesh zusammenführen soll, berühren sich nicht

`mergePatchPairs` verbindet Blöcke, deren Flächen aufeinander liegen, aber andere Zellen
haben. Diese beiden Patches liegen zu weit auseinander oder nebeneinander. Schieben Sie die
Blöcke zusammen, oder nehmen Sie das Paar aus dem Dictionary.

## curve_of_no_block
tip: Eine gekrümmte Kante gehört zu keinem Block

blockMesh bricht an einer gekrümmten Kante ab, die keine Kante eines Blocks ist. Der Export
schreibt diese deshalb als Kommentar, den nur dieses Programm liest, oder lässt sie aus, wenn
Kommentare abgeschaltet sind. Das geschieht, wenn die Blöcke an der Kante gelöscht wurden, oder
solange eine Kante vor ihrem Block gezeichnet ist. Bauen Sie den Block, der sie benutzt, oder
löschen Sie die Kante.

## curve_turns_back
tip: Eine gekrümmte Kante kehrt an einem ihrer Punkte in sich zurück

Die Punkte der Kurve sind wahrscheinlich in falscher Reihenfolge, sodass sie an einem Punkt
vorbeiläuft und zurückkommt. Zellen entlang einer solchen Kante falten sich. Prüfen Sie die
Reihenfolge der Punkte im [[help::edit_edge::WINDOW|Kanteneditor]], oder verteilen Sie sie
gleichmäßig entlang der Kurve.

## duplicate_point
tip: Zwei Punkte liegen an derselben Stelle, also sind die Blöcke darauf nicht verbunden

Blöcke sind nur über gemeinsame Punkte verbunden. Zwei Punkte an derselben Stelle sehen
verbunden aus, sind es aber nicht: Die Flächen zwischen ihren Blöcken werden übereinander
liegende Randflächen.

Sollen sie verbunden sein, führen Sie sie mit [[help::command::mesh::MERGE_POINTS]]
zusammen. Sollen sie getrennt bleiben, wie an einem Interface, legen Sie die Flächen
dazwischen in Patches.

## duplicate_point_on_patch
tip: Zwei Punkte liegen an derselben Stelle auf Patch-Flächen, wie an einem Interface

Die Punkte bleiben absichtlich getrennt: Ihre Flächen sind in Patches, so wie ein Interface
zwischen zwei Teilen gebaut wird, etwa nach [[help::command::mesh::SPLIT]]. Sollen die Teile
ein Netz sein, führen Sie die Punkte mit [[help::command::mesh::MERGE_POINTS]] zusammen.

## external_geometry_units
tip: Eine Geometrieoberfläche behält ihre eigenen Einheiten und wird nicht umgerechnet

Die [[help::glossary::SCALE|Skalierung]] des Dictionarys gilt für seine Punkte, nicht für
Oberflächendateien. Exportieren Sie mit einer anderen Skalierung, als das Dictionary hatte,
ändert das Netz seine Größe, die Oberfläche aber nicht, und Projektionen landen an der
falschen Stelle. Behalten Sie die Skalierung, oder skalieren Sie die Oberflächendatei
passend um.

## face_not_used_by_block
tip: Eine projizierte oder überstrichene Fläche gehört zu keinem Block

blockMesh kennt nur Flächen von Blöcken. Diese trägt eine Projektion oder einen Sweep, hat aber
keinen Block; der Export schreibt sie deshalb als Kommentar, den nur dieses Programm liest,
oder lässt sie aus, wenn Kommentare abgeschaltet sind. Bauen Sie den Block, den sie begrenzen
soll, oder löschen Sie die Fläche.

## mapped_face_count_mismatch
tip: Ein mapped-Patch und der Patch, von dem er mappt, haben verschieden viele Flächen

Ohne Eintrag `method` nimmt OpenFOAM 14 ein mapped-Paar als konform an, Fläche für Fläche.
Bei verschiedenen Flächenzahlen kann das nicht stimmen. Gleichen Sie die Zellanzahlen auf
beiden Seiten an, oder geben Sie dem Patch `method intersection` für nicht-konforme Seiten.

## mapped_internal_no_offset
tip: Ein mappedInternal-Patch tastet an seinen eigenen Flächen ab

`mappedInternal` nimmt Werte aus den Zellen in einem Versatz von seinen Flächen. Ohne Versatz
tastet er dort ab, wo er schon ist, was selten gemeint ist. Die Normalen zeigen aus dem Netz
heraus, also geben Sie einen negativen Abstand an, um innen abzutasten. Setzen Sie ihn im
[[help::patch_editor::WINDOW|Patch-Editor]].

## neighbour_names_other
tip: Der Nachbar eines gekoppelten Patches nennt einen dritten Patch als seinen Nachbarn

Die zwei Seiten eines gekoppelten Paars sollten einander nennen. Hier nennt die eine die
andere, diese aber einen dritten Patch. OpenFOAM 14 warnt nur, aber es ist fast immer ein
Fehler. Verwenden Sie "Beide Seiten koppeln" im [[help::patch_editor::WINDOW|Patch-Editor]].

## neighbour_type_uncoupled
tip: Der Nachbar eines gekoppelten Patches hat einen einfachen Typ

Beide Seiten eines gekoppelten Paars haben normalerweise denselben Typ. Geben Sie dem
Nachbarn mit "Beide Seiten koppeln" im [[help::patch_editor::WINDOW|Patch-Editor]] den
passenden Typ.

## point_name_invalid
tip: Der Name eines Punktes ist kein einzelnes Wort, oder ein anderer Punkt hat ihn

Punkte können im Dictionary Namen tragen. Ein unbrauchbarer Name wird ausgelassen, und der
Punkt wird stattdessen mit seiner Nummer geschrieben. Sonst ändert sich nichts.

## steep_grading
tip: Zellen in einem Block wachsen schnell von einer zur nächsten

Die Gradierung lässt benachbarte Zellen sich in der Größe mehr unterscheiden, als die
Prüfungen erlauben. Die meisten Löser verlieren Genauigkeit, wo Zellen schnell ihre Größe
ändern. Geben Sie der Richtung im [[help::edit_block::WINDOW|Blockeditor]] mehr Zellen, ein
kleineres [[help::glossary::EXPANSION_RATIO|Expansionsverhältnis]], oder
[[help::glossary::GRADING_SEGMENT|Segmente]], die nur nahe der Wand verfeinern.

## twisted_block
tip: Einige Ecken eines Blocks sind linkshändig: Der Block ist verdreht

Die Ecken eines Blocks sollten alle rechtshändig sein. Hier sind einige linkshändig, meist
weil Punkte so weit verschoben wurden, dass sich der Block über sich selbst faltet, und Zellen
dort können umgestülpt herauskommen. Schieben Sie die Punkte zurück, sodass jede Fläche
ungefähr eben bleibt und der Block sich nicht selbst kreuzt.

## twisted_block_reported
tip: Ein Block ist so verdreht, dass blockMesh daran abbricht

Einige Flächen des Blocks zeigen nach innen: Von ihnen aus gesehen liegen alle anderen
Flächen außen. blockMesh bricht an einem solchen Block ab, außer `checkBlockFaceOrientation`
ist ausgeschaltet. Verschieben Sie die Punkte so,
dass sich der Block nicht über sich selbst faltet, oder drehen Sie ihn mit
[[help::command::mesh::REORDER_VERTICES]] richtig herum, wenn seine Ecken einfach in falscher
Reihenfolge stehen.

## unassigned_faces_to_default_faces
tip: Randflächen ohne Patch kommen in den Patch defaultFaces von blockMesh

blockMesh sammelt Randflächen, die kein Patch nennt, im
[[help::glossary::DEFAULT_PATCH|Standard-Patch]], hier `defaultFaces` vom Typ `empty`. Das ist
richtig für Vorder- und Rückseite eines 2D-Netzes, aber Flächen eines 3D-Netzes brauchen einen
echten Patch mit Randbedingungen. Legen Sie sie mit [[help::command::mesh::ASSIGN_PATCH]] in
Patches.

## unassigned_faces_to_default_patch
tip: Randflächen ohne Patch kommen in den Standard-Patch

Diese Flächen landen im [[help::glossary::DEFAULT_PATCH|Standard-Patch]] des Dictionarys. Ist
das gewollt, ist nichts zu tun; sonst legen Sie sie mit [[help::command::mesh::ASSIGN_PATCH]]
in Patches.

## unused_point
tip: Ein Punkt gehört zu keinem Block

blockMesh übergeht Punkte, die kein Block verwendet. Das ist harmlos, aber vielleicht von
einer Bearbeitung übrig geblieben. Löschen Sie ihn mit [[help::command::edit::DELETE]], wenn
er nicht gebraucht wird.

## symmetry_plane_not_planar
tip: Eine Symmetrieebene, die nicht eben ist

blockMesh verlangt, dass alle Flächen eines `symmetryPlane`-Patches in einer Ebene liegen,
und bricht sonst mit „not planar“ ab; meist liegt der Patch auf zwei Seiten des Gebiets.
Teilen Sie ihn mit dem [[help::patch_editor::ASSIGN_PATCH_WINDOW|Fenster Patch zuweisen]] in einen Patch je Ebene, oder geben Sie
ihm den Typ `symmetry`, der jede Form erlaubt.

## high_aspect_ratio
tip: Zellen, die weit länger als breit sind

checkMesh lehnt ein Netz ab, dessen Zellen mehr als 1000-mal länger als breit sind, und die
meisten Löser verlieren schon vorher an Genauigkeit. Solche Zellen entstehen meist durch
starke Gradierung zu einer Wand in einem Block, der in der anderen Richtung lang ist.
Gradieren Sie flacher oder geben Sie dem Block im [[help::edit_block::WINDOW|Blockeditor]]
mehr Zellen entlang seiner langen Seite. Eine Richtung mit nur einer Zelle, die Dicke eines
2D-Netzes, zählt nicht mit, wie auch bei checkMesh.
