# Import

Befunde beim Lesen eines Dictionarys.

## older_transform_keyword
Patch `{patch}` verwendet das ältere Schlüsselwort `transform`; OpenFOAM 14 liest es, und der
Export schreibt `transformType`.

## rotation_unreadable
Patch `{patch}` ist rotational, hat aber kein lesbares `rotationAxis` oder `rotationCentre`;
OpenFOAM 14 braucht beide. Er wurde als automatisch gelesen.

## older_separation_keyword
Patch `{patch}` verwendet das ältere Schlüsselwort `separationVector`; OpenFOAM 14 liest es,
und der Export schreibt `separation`.

## unknown_transform
Patch `{patch}` hat die unbekannte Transformation `{other}`; OpenFOAM 14 kennt none,
rotational und translational. Er wurde als automatisch gelesen.

## older_mapping_keywords
Patch `{patch}` verwendet die älteren {keywords}; OpenFOAM 14 liest sie, und der Export
schreibt die heutigen Schlüsselwörter.

## esi_sample_mode
Patch `{patch}` hat `sampleMode {mode}` (ESI-OpenFOAM); OpenFOAM 14 liest es als `method`,
das matching, nearest, intersection oder inverseDistance nimmt. Es bleibt wie geschrieben.

## esi_offset_mode
Patch `{patch}` hat `offsetMode {mode}` (ESI-OpenFOAM); OpenFOAM 14 versetzt nur
mappedInternal-Patches, mit normal oder direction. Es bleibt wie geschrieben.

## mapped_internal_offset_missing
Patch `{patch}` (mappedInternal) braucht entweder `distance` oder `offset` (oder `offsetMode`,
um zu sagen, welches); er bleibt wie geschrieben.

## extruded_region_missing
Patch `{patch}` (mappedExtrudedWall) braucht `isExtrudedRegion yes` oder `no`; er bleibt wie
geschrieben.

## foreign_type
Patch `{patch}` hat den Typ `{type_word}`, den OpenFOAM 14 (Foundation) nicht hat:
{instead}. Er bleibt wie geschrieben.

## type_made_after_blockmesh
Patch `{patch}` hat den Typ `{type_word}`, den {utility} nach blockMesh erzeugt; blockMesh
kann ihn nicht aus einem blockMeshDict bauen. Er bleibt wie geschrieben.

## old_cyclic_odd
Der cyclic alter Art `{name}` hat eine ungerade Zahl von Flächen und kann nicht in zwei
Hälften geteilt werden; er wurde als Typ patch gelesen.

## old_cyclic_split
Der cyclic alter Art `{name}` (den blockMesh von OpenFOAM 14 ablehnt) wurde in
`{first_half}` und `{second_half}` geteilt, die erste und zweite Hälfte seiner Flächen.

## step_skipped
{label} wurde übersprungen: {error}.

## entry_kept
Der Eintrag `{keyword}` wird von gui4blockMesh nicht abgebildet; er bleibt erhalten und wird
unverändert zurückgeschrieben.

## relations_read
{relations} und {locks} wurden aus gui4blockMesh-Kommentaren gelesen.

## beside_unreadable
`{name}` neben dem Dictionary konnte nicht gelesen werden: {reason}.

## comment_point_missing
`{line}` nennt einen Punkt, der nicht existiert oder nicht gelesen werden kann; er wurde
übersprungen.

## loose_geometry_read
{loose_edges} und {loose_faces}, die kein Block verwendet, wurden aus gui4blockMesh-Kommentaren
gelesen.

## exclusive_keywords
{present} schließen einander aus; `{used}` wird verwendet.

## no_vertices
Das Dictionary hat keine `vertices`.

## edge_point_missing
Eine Kante verweist auf einen Punkt, der nicht existiert; sie wurde übersprungen.

## block_point_missing
Block {position} verweist auf einen Punkt, der nicht existiert; er wurde übersprungen.

## face_point_missing
Ein Eintrag in `faces` verweist auf einen Punkt, der nicht existiert; er wurde übersprungen.

## face_degenerate
Ein Eintrag in `faces` ist entartet; übersprungen.

## patches_converted
Die veraltete Liste `patches` wurde in `boundary` umgewandelt.

## patch_face_missing
Eine Fläche von Patch `{patch}` verweist auf einen Punkt oder Block, der nicht existiert;
sie wurde übersprungen.

## patch_face_unmatched
Eine Fläche von Patch `{patch}` passt zu keiner Blockfläche; sie wurde übersprungen.

## patch_collapsed_faces
Patch `{patch}` nennt {faces}, die zu einer Linie oder einem Punkt zusammengefallen sind (wie
auf einer Keilachse); sie bleiben erhalten und werden so zurückgeschrieben.

## patch_entries_kept
Patch `{patch}` hat Einträge, die gui4blockMesh nicht abbildet; sie bleiben erhalten und
werden unverändert zurückgeschrieben.

## couples_read
`{file}` mit dem Dictionary gelesen: {couples}.

## couples_read_kept
`{file}` mit dem Dictionary gelesen: {couples}, und {kept} wie geschrieben behalten (zwischen
Regionen oder mit Patch-Feldern).

## couples_dict_unreadable
`{file}` konnte nicht gelesen werden ({error}); sie wird ausgelassen, und ein Export würde sie
ersetzen.

## not_a_list
`{entry}` ist keine Liste und wurde übersprungen.

## point_unreadable
Punkt {point} ist nicht `(x y z)`; er wurde in den Ursprung gelegt, also ist das Netz falsch,
bis er korrigiert ist.

## block_shape_unsupported
Die Blockform `{shape}` wird nicht unterstützt (nur `hex`); der Eintrag wurde übersprungen.

## plain_density
Ein Block verwendet die veraltete einfache Dichte `nx ny nz`; sie wird beim Export als
`(nx ny nz)` geschrieben.

## count_decimal
Block {block} hat eine Zellanzahl, die eine Dezimalzahl ist, was blockMesh ablehnt; sie wurde
auf eine ganze Zahl gerundet.

## block_unreadable
Block {block} konnte nicht gelesen werden (Ecken, Zellanzahlen oder Gradierung fehlerhaft);
er wurde übersprungen.

## edge_ends_invalid
Kante `{keyword}` hat keine gültigen Endpunkte; übersprungen.

## edge_type_unsupported
Der Kantentyp `{keyword}` wird nicht unterstützt; übersprungen.

## edge_malformed
Kante `{keyword}` ist fehlerhaft; übersprungen.

## face_entry_malformed
Der Flächeneintrag `{keyword}` ist fehlerhaft oder nicht unterstützt; übersprungen.

## faces_incomplete
Die Liste `faces` endet mit einem unvollständigen Eintrag; er wurde übersprungen.

## patch_faces_unreadable
Patch `{patch}` hat keine lesbare Liste `faces`.

## patch_face_malformed
Eine Fläche von Patch `{patch}` ist fehlerhaft; übersprungen.

## boundary_entry_malformed
Ein Eintrag von `boundary` ist nicht `name {{ ... }}`; übersprungen.

## legacy_patch_malformed
Ein Eintrag der veralteten Liste `patches` ist fehlerhaft; übersprungen.

## geometry_nested
Das Geometrie-Unter-Dictionary `{keyword}` enthält eigene Unter-Dictionarys; nur seine
Einträge `key value;` bleiben erhalten.

## geometry_kept
Geometrie `{keyword}` vom Typ `{type_name}` bleibt wie geschrieben.

## geometry_kept_unshown
Geometrie `{keyword}` vom Typ `{type_name}` bleibt wie geschrieben und wird nicht angezeigt;
was auf sie projiziert wird, wird unprojiziert gezeichnet.

## parametric_evaluated
Parametrische Ausdrücke ($Variablen, #calc, #include, ...) wurden beim Import ausgewertet;
ein Export schreibt ihre Ergebnisse als einfache Zahlen, ohne die Variablen.

## parametric_evaluated_listed
Parametrische Ausdrücke ($Variablen, #calc, #include, ...) wurden beim Import ausgewertet;
ein Export schreibt ihre Ergebnisse als einfache Zahlen, ohne die Variablen. Nicht
zurückgeschrieben: {variables} ({names}).

## parametric_evaluated_listed_more
Parametrische Ausdrücke ($Variablen, #calc, #include, ...) wurden beim Import ausgewertet;
ein Export schreibt ihre Ergebnisse als einfache Zahlen, ohne die Variablen. Nicht
zurückgeschrieben: {variables} ({names} und {n_more} weitere).

## eval_evaluated
`#eval` und seine Kurzform `${{{{ }}}}` stammen aus den openfoam.com-Versionen; OpenFOAM 14
bricht daran ab (bei `#eval` mit "Unknown functionEntry 'eval'"), kann diese Datei also so
nicht lesen. gui4blockMesh hat sie ausgewertet, und ein Export schreibt einfache Zahlen, die
OpenFOAM 14 liest.

## crossed_faces_entry
Ein Eintrag in `faces` nennt die Ecken einer Blockfläche in überkreuzter Reihenfolge; er wird
über seine Punkte zugeordnet und in der Reihenfolge des Blocks geschrieben, die blockMesh
gleich behandelt.

## crossed_patch_face
Eine Fläche von Patch `{patch}` nennt die Ecken einer Blockfläche in überkreuzter
Reihenfolge; sie wird über ihre Punkte zugeordnet und in der Reihenfolge des Blocks
geschrieben, die blockMesh gleich behandelt.

## esi_transform_none
Patch `{patch}` hat `{keyword} {esi}`, das ist ESI-OpenFOAM-Syntax; OpenFOAM 14 (Foundation)
kennt none, rotational und translational. Er wurde als none gelesen.

## esi_transform_automatic
Patch `{patch}` hat `{keyword} {esi}`, das ist ESI-OpenFOAM-Syntax; OpenFOAM 14 (Foundation)
kennt none, rotational und translational. Er wurde als automatisch gelesen.

## instead_non_conformal
nicht-konforme Kopplung ersetzt ihn: Geben Sie beiden Seiten den Typ patch (oder wall) und
koppeln Sie sie nach blockMesh mit createNonConformalCouples

## instead_mapped
es ist der Name von ESI-OpenFOAM; OpenFOAM 14 hat mapped (von einem anderen Patch) und
mappedInternal (von den Zellen in einem Versatz)

## instead_mapped_mixed
es ist eine Randbedingung, kein Patch-Typ; verwenden Sie mapped oder mappedWall als Patch-Typ

## variables_read
count: n
one: {n} Variable gelesen. Sie wird oben in das Dictionary zurückgeschrieben und wieder verwendet, wo sie die Koordinate eines Punktes oder eine Zellanzahl angibt; anderswo wird ihr Wert geschrieben.
other: {n} Variablen gelesen. Sie werden oben in das Dictionary zurückgeschrieben und wieder verwendet, wo sie die Koordinate eines Punktes oder eine Zellanzahl angeben; anderswo werden ihre Werte geschrieben.

## edge_repeated
Eine zweite gekrümmte Kante zwischen den Punkten {first} und {second} wurde ausgelassen;
blockMesh erlaubt eine Kante zwischen zwei Punkten und lehnt die Datei sonst ab. Die erste
bleibt.
