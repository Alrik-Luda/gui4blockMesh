# Erklärungen der Importmeldungen

Warum das Lesen eines Dictionarys meldete, was es meldete, und was dagegen zu tun ist. Jeder
Eintrag ist nach seiner Meldung in `report/import.md` benannt.

## older_transform_keyword
tip: Ein gekoppelter Patch verwendet das ältere Schlüsselwort `transform`

Ältere OpenFOAM-Versionen schrieben die Art der Transformation als `transform`. OpenFOAM 14
liest es noch, und der Export schreibt das heutige Schlüsselwort, `transformType`. Nichts ist
zu tun.

## rotation_unreadable
tip: Einem rotationalen Patch fehlt eine lesbare Achse oder ein lesbarer Mittelpunkt

Eine rotationale Transformation braucht `rotationAxis` und `rotationCentre`. Ohne sie wurde
der Patch mit automatischer Transformation gelesen, die OpenFOAM aus den Flächen ermittelt.
Prüfen Sie die Transformation im [[help::patch_editor::WINDOW|Patch-Editor]], oder verwenden
Sie "Aus der Geometrie ermitteln".

## older_separation_keyword
tip: Ein gekoppelter Patch verwendet das ältere Schlüsselwort `separationVector`

OpenFOAM 14 liest `separationVector` noch, und der Export schreibt das heutige Schlüsselwort,
`separation`. Nichts ist zu tun.

## unknown_transform
tip: Ein gekoppelter Patch hat eine Transformation, die OpenFOAM 14 nicht kennt

OpenFOAM 14 kennt die Transformationen none, rotational und translational. Der Patch wurde
stattdessen mit automatischer Transformation gelesen. Setzen Sie die gemeinte Transformation
im [[help::patch_editor::WINDOW|Patch-Editor]].

## older_mapping_keywords
tip: Ein mapped-Patch verwendet ältere Schlüsselwörter

OpenFOAM 14 liest sie noch, und der Export schreibt die heutigen. Nichts ist zu tun.

## esi_sample_mode
tip: Ein mapped-Patch verwendet `sampleMode`, aus ESI-OpenFOAM

Die Datei wurde für ESI-OpenFOAM (openfoam.com) geschrieben. OpenFOAM 14 liest diesen Eintrag
als `method`, das matching, nearest, intersection oder inverseDistance nimmt. Der Eintrag
bleibt wie geschrieben; prüfen Sie, dass sein Wert einer davon ist, bevor Sie den Case
ausführen.

## esi_offset_mode
tip: Ein mapped-Patch verwendet `offsetMode`, aus ESI-OpenFOAM

OpenFOAM 14 versetzt nur `mappedInternal`-Patches, entlang der Normalen oder einer Richtung.
Der Eintrag bleibt wie geschrieben; richten Sie den Patch im
[[help::patch_editor::WINDOW|Patch-Editor]] ein, wenn OpenFOAM 14 ihn verwenden soll.

## mapped_internal_offset_missing
tip: Ein mappedInternal-Patch hat keinen Abstand und keinen Versatz

`mappedInternal` nimmt Werte aus den Zellen in einem Versatz von seinen Flächen, braucht also
`distance` oder `offset`. Geben Sie eines im [[help::patch_editor::WINDOW|Patch-Editor]] an;
die Normalen zeigen aus dem Netz heraus, also ist ein Abstand ins Netz hinein negativ.

## extruded_region_missing
tip: Ein mappedExtrudedWall-Patch sagt nicht, welche Seite extrudiert ist

`mappedExtrudedWall` braucht `isExtrudedRegion yes` oder `no`. Setzen Sie es im
[[help::patch_editor::WINDOW|Patch-Editor]].

## foreign_type
tip: Ein Patch hat einen Typ, den OpenFOAM 14 nicht hat

Der Typ stammt aus einer anderen OpenFOAM-Version; die Meldung sagt, was OpenFOAM 14
stattdessen verwendet. Der Patch bleibt wie geschrieben, sodass die Datei bleibt, wie sie
war, aber OpenFOAM 14 läuft damit nicht. Geben Sie dem Patch im
[[help::patch_editor::WINDOW|Patch-Editor]] den Typ, den die Meldung vorschlägt.

## type_made_after_blockmesh
tip: Ein Patch hat einen Typ, den ein Hilfsprogramm nach blockMesh erzeugt

Manche Patch-Typen erzeugt ein Hilfsprogramm nach blockMesh, nicht blockMesh selbst; die
Meldung nennt das Hilfsprogramm. blockMesh kann sie nicht aus einem blockMeshDict bauen. Geben
Sie dem Patch einen einfachen Typ (`patch` oder `wall`) und lassen Sie das Hilfsprogramm ihn
in den gekoppelten verwandeln, etwa mit einer
[[help::couples::WINDOW|nicht-konformen Kopplung]].

## old_cyclic_odd
tip: Ein cyclic-Patch alter Art hat eine ungerade Zahl von Flächen

Ältere Dateien schrieben beide Seiten eines cyclic als einen Patch, mit je der Hälfte seiner
Flächen. Bei einer ungeraden Zahl von Flächen gibt es keine zwei Hälften, also wurde der Patch
als einfacher `patch` gelesen. Teilen Sie ihn selbst in zwei Patches und koppeln Sie sie im
[[help::patch_editor::WINDOW|Patch-Editor]].

## old_cyclic_split
tip: Ein cyclic-Patch alter Art wurde in seine zwei Hälften geteilt

blockMesh von OpenFOAM 14 lehnt einen als ein Patch geschriebenen cyclic ab, also wurde er
geteilt: Die erste Hälfte seiner Flächen wurde ein Patch und die zweite der andere, gekoppelt
als cyclic-Paar. Prüfen Sie, dass die Hälften die zwei gemeinten Seiten sind.

## step_skipped
tip: Ein Schritt beim Lesen des Dictionarys scheiterte und wurde übersprungen

Der Rest des Dictionarys wurde gelesen, aber was dieser Schritt liest, fehlt; die Meldung
nennt den Schritt und den Grund. Beheben Sie den genannten Teil der Datei in einem
Texteditor und öffnen Sie sie erneut.

## entry_kept
tip: Ein Eintrag, den gui4blockMesh nicht abbildet, bleibt, wie er ist

gui4blockMesh kann diesen Eintrag nicht bearbeiten, aber er geht nicht verloren: Der Export
schreibt ihn unverändert zurück.

## beside_unreadable
tip: Eine Datei neben dem Dictionary konnte nicht gelesen werden

Die Meldung nennt die Datei und den Grund. Was sie enthält, wird nicht gezeigt. Prüfen Sie
die Datei, etwa ihre Rechte, oder entfernen Sie sie, wenn sie nicht gebraucht wird.

## comment_point_missing
tip: Ein gui4blockMesh-Kommentar nennt einen Punkt, den es nicht gibt

gui4blockMesh legt eigene Daten, etwa Beziehungen, in Kommentaren ab. Dieser nennt einen
Punkt, den das Dictionary nicht mehr hat, etwa weil die Datei von Hand bearbeitet wurde, also
wurde er übersprungen. Sonst ist nichts betroffen.

## exclusive_keywords
tip: Einander ausschließende Schlüsselwörter sind beide angegeben

Nur eines der Schlüsselwörter darf angegeben sein, wie bei `convertToMeters`, `scale` und
`units`. Das in der Meldung genannte wurde verwendet. Entfernen Sie die anderen aus der
Datei.

## no_vertices
tip: Das Dictionary hat keine vertices

Jeder Block wird aus Punkten gebaut, die unter `vertices` stehen. Ohne sie lässt sich nichts
als Netz lesen. Prüfen Sie, dass dies ein blockMeshDict ist.

## edge_point_missing
tip: Eine Kante nennt einen Punkt, den es nicht gibt

Die Kante wurde übersprungen, also bleibt diese Kante gerade. Prüfen Sie die Punktnummern in
der Liste `edges`: Sie zählen ab 0.

## block_point_missing
tip: Ein Block nennt einen Punkt, den es nicht gibt

Der Block wurde übersprungen. Prüfen Sie seine Punktnummern: Sie zählen ab 0 und müssen
unter der Zahl der Punkte in `vertices` liegen.

## face_point_missing
tip: Ein Eintrag in faces nennt einen Punkt, den es nicht gibt

Der Eintrag wurde übersprungen. Prüfen Sie seine Punktnummern in der Liste `faces`.

## face_degenerate
tip: Ein Eintrag in faces hat zu wenige verschiedene Punkte

Eine Fläche braucht mindestens drei verschiedene Punkte; diese hat sie nicht, also wurde sie
übersprungen.

## patches_converted
tip: Die ältere Liste `patches` wurde als `boundary` gelesen

OpenFOAM 14 nennt `patches` veraltet. Die Patches wurden wie üblich gelesen, und der Export
schreibt sie in der heutigen Form `boundary`. Nichts ist zu tun.

## patch_face_missing
tip: Eine Fläche eines Patches nennt einen Punkt oder Block, den es nicht gibt

Die Fläche wurde übersprungen, also kommt sie zum
[[help::glossary::DEFAULT_PATCH|Standard-Patch]]. Weisen Sie sie mit
[[help::command::mesh::ASSIGN_PATCH]] erneut zu.

## patch_face_unmatched
tip: Eine Fläche eines Patches passt zu keiner Fläche eines Blocks

Ein Patch kann nur Flächen von Blöcken aufführen. Diese vier Punkte sind keine Blockfläche,
also wurde die Fläche übersprungen. Weisen Sie die gemeinte Blockfläche mit
[[help::command::mesh::ASSIGN_PATCH]] zu.

## patch_collapsed_faces
tip: Ein Patch führt Flächen auf, die zu einer Linie oder einem Punkt zusammenfallen

Bei einem Keil fallen die Flächen entlang der Achse zusammen. Sie bleiben erhalten und werden
so zurückgeschrieben; blockMesh kommt damit zurecht.

## patch_entries_kept
tip: Ein Patch hat Einträge, die gui4blockMesh nicht abbildet

Sie gehen nicht verloren: Der Export schreibt sie unverändert zurück.

## couples_read_kept
tip: Einige nicht-konforme Kopplungen bleiben wie geschrieben

Kopplungen zwischen Netzregionen oder mit Patch-Feldern lassen sich im
[[help::couples::WINDOW|Fenster Nicht-konforme Kopplungen]] nicht bearbeiten. Sie bleiben
erhalten und werden so zurückgeschrieben.

## couples_dict_unreadable
tip: Das Dictionary der nicht-konformen Kopplungen konnte nicht gelesen werden

Seine Kopplungen werden nicht gezeigt, und ein Export würde die Datei mit den Kopplungen
ersetzen, die gui4blockMesh kennt, womöglich keinen. Beheben Sie die Datei vor dem Export,
oder richten Sie die Kopplungen im [[help::couples::WINDOW|Fenster Nicht-konforme
Kopplungen]] neu ein.

## not_a_list
tip: Ein Eintrag, der eine Liste sein sollte, ist keine

Einträge wie `vertices`, `blocks` und `edges` sind Listen in runden Klammern. Dieser ist
keine, also wurde er übersprungen. Prüfen Sie seine Klammern in einem Texteditor.

## point_unreadable
tip: Ein Punkt ist nicht als drei Zahlen geschrieben

Ein Punkt wird `(x y z)` geschrieben. Dieser ließ sich nicht lesen, also wurde er in den
Ursprung gelegt, und die Blöcke, die ihn verwenden, sind falsch, bis er korrigiert ist. Geben
Sie seine Position mit ausgewähltem Punkt im Werkzeugdialog ein, oder korrigieren Sie die
Datei.

## block_shape_unsupported
tip: Ein Block hat eine andere Form als hex

blockMesh-Blöcke sind Hexaeder, geschrieben `hex`. Der Eintrag wurde übersprungen.

## plain_density
tip: Ein Block gibt seine Zellanzahlen in der älteren einfachen Form an

Ältere Dateien schrieben die Zellanzahlen als drei einfache Zahlen. Sie wurden wie üblich
gelesen, und der Export schreibt sie in Klammern, `(nx ny nz)`. Nichts ist zu tun.

## count_decimal
tip: Eine Zellanzahl ist eine Dezimalzahl

blockMesh nimmt nur ganze Zahlen als Zellanzahl. In `#calc` ist ein Ergebnis dezimal, sobald
eine Zahl darin einen Dezimalpunkt hat: Mit `n 3.0;` ist `$n*2` die Dezimalzahl 6. Die Anzahl
wurde gerundet, und ein Export schreibt sie als ganze Zahl.

## block_unreadable
tip: Ein Blockeintrag konnte nicht gelesen werden

Seine Ecken, Zellanzahlen oder seine Gradierung sind fehlerhaft, also wurde der Block
übersprungen. Prüfen Sie den Eintrag in einem Texteditor: `hex (8 Punktnummern)`, ein
optionaler Regionsname, `(nx ny nz)`, dann die Gradierung.

## edge_ends_invalid
tip: Eine Kante hat keine gültigen Endpunkte

Die Kante wurde übersprungen, also bleibt diese Kante gerade.

## edge_type_unsupported
tip: Eine Kante hat einen Typ, den gui4blockMesh nicht unterstützt

gui4blockMesh liest `arc`, `spline`, `polyLine`, `BSpline`, `project` und `projectCurve`. Die
Kante wurde übersprungen, also bleibt sie gerade.

## edge_malformed
tip: Ein Kanteneintrag ist fehlerhaft

Die Kante wurde übersprungen, also bleibt sie gerade. Prüfen Sie den Eintrag in einem
Texteditor.

## face_entry_malformed
tip: Ein Eintrag in faces ist fehlerhaft oder einer nicht unterstützten Art

Der Eintrag wurde übersprungen. Prüfen Sie ihn in einem Texteditor.

## faces_incomplete
tip: Die Liste faces endet mit einem unvollständigen Eintrag

Der letzte Eintrag wurde übersprungen. Prüfen Sie das Ende der Liste `faces` auf eine
fehlende Klammer.

## patch_faces_unreadable
tip: Ein Patch hat keine lesbare Liste faces

Der Patch wurde ohne Flächen gelesen, also kommen seine Flächen zum
[[help::glossary::DEFAULT_PATCH|Standard-Patch]]. Weisen Sie sie mit
[[help::command::mesh::ASSIGN_PATCH]] erneut zu.

## patch_face_malformed
tip: Eine Fläche eines Patches ist fehlerhaft

Die Fläche wurde übersprungen und kommt zum Standard-Patch. Prüfen Sie die Liste `faces` des
Patches in einem Texteditor.

## boundary_entry_malformed
tip: Ein Eintrag von boundary ist nicht als name {{ … }} geschrieben

Jeder Patch in `boundary` ist ein Name, gefolgt von einem Dictionary in geschweiften
Klammern. Dieser Eintrag wurde übersprungen.

## legacy_patch_malformed
tip: Ein Eintrag der älteren Liste patches ist fehlerhaft

Der Eintrag wurde übersprungen. In der älteren Form ist jeder Patch sein Typ, sein Name und
seine Flächen.

## geometry_nested
tip: Ein Geometrieeintrag enthält eigene Dictionarys

Nur seine einfachen Einträge `key value;` bleiben erhalten; die verschachtelten gehen beim
Export der Datei verloren. Prüfen Sie den Geometrieeintrag vor dem Export.

## geometry_kept
tip: Ein Geometrieeintrag bleibt wie geschrieben

gui4blockMesh bildet diese Art von Oberfläche nicht ab, behält aber den Eintrag und schreibt
ihn unverändert zurück, sodass Projektionen darauf in blockMesh weiter funktionieren.

## geometry_kept_unshown
tip: Ein Geometrieeintrag bleibt erhalten, kann aber nicht angezeigt werden

gui4blockMesh kann diese Art von Oberfläche nicht zeichnen, also wird, was auf sie projiziert
wird, ohne die Projektion gezeichnet. Der Eintrag wird unverändert zurückgeschrieben, und
blockMesh projiziert weiter darauf.

## parametric_evaluated
tip: Variablen und Berechnungen in der Datei wurden ausgerechnet

gui4blockMesh arbeitet mit Zahlen, also wurden `$variables`, `#calc`, `#include` und
Ähnliches beim Lesen der Datei ausgewertet. Ein Export schreibt die Ergebnisse als einfache
Zahlen; die ersetzte Datei wird mit ihren Variablen als Sicherung aufbewahrt.

## parametric_evaluated_listed
tip: Variablen und Berechnungen wurden ausgerechnet, und einige werden nicht zurückgeschrieben

Wie bei anderen Variablen schreibt der Export einfache Zahlen. Die in der Meldung genannten
Variablen stehen gar nicht in der exportierten Datei. Behalten Sie die Sicherung, wenn Sie
sie noch brauchen.

## parametric_evaluated_listed_more
tip: Variablen und Berechnungen wurden ausgerechnet, und einige werden nicht zurückgeschrieben

Wie bei anderen Variablen schreibt der Export einfache Zahlen, und die in der Meldung
genannten Variablen stehen nicht in der exportierten Datei. Behalten Sie die Sicherung, wenn
Sie sie noch brauchen.

## eval_evaluated
tip: Die Datei verwendet `#eval`, das OpenFOAM 14 nicht lesen kann

`#eval` und seine Kurzform `${{{{ }}}}` stammen aus den openfoam.com-Versionen, und
OpenFOAM 14 bricht daran ab. gui4blockMesh hat sie ausgewertet, also schreibt ein Export
einfache Zahlen, die OpenFOAM 14 lesen kann.

## crossed_faces_entry
tip: Ein Eintrag in faces nennt die Ecken einer Blockfläche in überkreuzter Reihenfolge

Die Ecken laufen nicht um die Fläche herum. Die Fläche wurde über ihre Punkte gefunden und
wird in der Reihenfolge des Blocks geschrieben, die blockMesh gleich behandelt. Nichts ist
zu tun.

## crossed_patch_face
tip: Eine Fläche eines Patches nennt ihre Ecken in überkreuzter Reihenfolge

Die Fläche wurde über ihre Punkte gefunden und wird in der Reihenfolge des Blocks
geschrieben, die blockMesh gleich behandelt. Nichts ist zu tun.

## esi_transform_none
tip: Ein gekoppelter Patch verwendet die Transformationssyntax von ESI-OpenFOAM; als none gelesen

OpenFOAM 14 (Foundation) kennt die Transformationen none, rotational und translational. Der
Patch wurde als none gelesen. Prüfen Sie die Transformation im
[[help::patch_editor::WINDOW|Patch-Editor]].

## esi_transform_automatic
tip: Ein gekoppelter Patch verwendet die Transformationssyntax von ESI-OpenFOAM; als automatisch gelesen

OpenFOAM 14 (Foundation) kennt die Transformationen none, rotational und translational. Der
Patch wurde als automatisch gelesen, was OpenFOAM aus den Flächen ermittelt. Prüfen Sie die
Transformation im [[help::patch_editor::WINDOW|Patch-Editor]].

## edge_repeated
tip: Zwei gekrümmte Kanten zwischen denselben Punkten

Zwischen zwei Punkten kann es nur eine Kante geben: blockMesh bricht bei der zweiten
gekrümmten Kante mit „is a duplicate of curved edge“ ab, und ein Block könnte ohnehin nur
einer von beiden folgen. Die erste bleibt, und die Datei, die von hier geschrieben wird, hat
nur sie. Wo beide Kurven gebraucht werden, wie auf den zwei Seiten eines Profils, setzen Sie
einen Punkt auf eine von ihnen, damit sie nicht mehr beide Enden teilen.
