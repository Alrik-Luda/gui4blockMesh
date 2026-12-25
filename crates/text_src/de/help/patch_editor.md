# Patch-Editor

Tipps, Hinweise und Dokumentation des Patch-Editors und der Fenster Patch zuweisen und Region
zuweisen.

## couple_both_sides
tip: Der Nachbar bekommt denselben Typ, der diesen Patch nennt, mit der umgekehrten Transformation; ein früherer Partner wird freigegeben
hint: Ohne dies geben Sie dem Nachbarn selbst einen passenden Typ: OpenFOAM 14 bricht ab, wenn der Nachbar eines cyclic nicht cyclic ist oder die zwei Transformationen nicht übereinstimmen.

## work_out
tip: Füllt die Transformation aus, die OpenFOAM 14 aus den Flächen der zwei Patches findet (eine gegebene Achse und ein gegebener Mittelpunkt bleiben)
hint: OpenFOAM prüft, dass die Transformation den Mittelpunkt einer Seite auf den Mittelpunkt der anderen trägt. Die Prüfungen hier tun dasselbe vor dem Export.

## work_out_disabled
tip: Wählen Sie zuerst den Nachbar-Patch in diesem Netz

## neighbour_region
tip: neighbourRegion: die Region, aus der die Werte kommen; leer für dieses Netz
hint: Eine Netzregion eines Mehrregionen-Case, etwa der Festkörper neben diesem Fluid. Ihr Patch wird dann unter "Patch dieser Region" gewählt.

## type_patch
tip: Ein einfacher Rand: Einlässe, Auslässe, offene Seiten.

## type_wall
tip: Eine Wand (Wandfunktionen und Wandabstand verwenden sie).

## type_empty
tip: Vorder- und Rückseite eines 2D-Netzes (eine Zelle quer).
hint: Geben Sie ihm jede Fläche parallel zur Strömungsebene, auf beiden Seiten; das Netz ist dazwischen eine Zelle dick.

## type_symmetry_plane
title: symmetryPlane
tip: Eine ebene Symmetrieebene.

## type_symmetry
tip: Symmetrie auf einer Oberfläche, die nicht eben sein muss.

## type_wedge
tip: Die Seiten eines achsensymmetrischen Keils (eine Zelle quer).
hint: Zwei wedge-Patches, je einer auf jeder Seite einer dünnen Scheibe von einigen Grad um die Achse; das Netz ist darum eine Zelle dick.

## type_cyclic
tip: Koppelt seine Flächen eins zu eins mit denen des Nachbar-Patches, über eine Transformation: periodische Seiten, oder ein zusammenfallendes Interface für einen Lüfter- oder Schikanensprung.
hint: Beide Patches brauchen dieselbe Zahl von Flächen. Mit automatischer Transformation ermittelt OpenFOAM die Drehung oder Verschiebung zwischen ihnen aus ihren Flächen.

## type_cyclic_slip
title: cyclicSlip
tip: Ein cyclic, dessen Punkte entlang des Interface gleiten, wenn sich das Netz bewegt.

## type_mapped
tip: Nimmt Werte von einem anderen Patch (hier oder in einer anderen Region), etwa ein rückgeführter Einlass.
hint: Nennen Sie den Nachbar-Patch, und seine Region, wenn er in einem anderen Netz liegt.

## type_mapped_wall
title: mappedWall
tip: Eine Wand, die Werte mit einem anderen Patch austauscht: gekoppelte Wände zwischen Regionen oder die zwei Seiten einer thermischen Schikane.

## type_mapped_internal
title: mappedInternal
tip: Nimmt Werte aus den Zellen in einem Versatz von seinen Flächen, etwa ein ausgebildeter Einlass.

## type_mapped_extruded_wall
title: mappedExtrudedWall
tip: Eine Wand, gekoppelt mit einer aus ihr extrudierten Region (ein Film oder eine thermische Schikanenregion).

## type_other
tip: Jedes andere Typwort von OpenFOAM 14, wie eingegeben geschrieben.

## window
title: Patch-Editor
tip: Name, Typ und Gruppen eines Patches
needs: Das Patch und, wenn Sie den Namen ändern, einen freien; ein gekoppelter Typ braucht
  auch das Partnerpatch. Der Schritt braucht das Patch.

Der Patch-Editor ändert einen [[help::glossary::PATCH|Patch]]: seinen Namen, seinen
[[help::glossary::PATCH_TYPE|Typ]] und die Gruppen, zu denen er gehört. Öffnen Sie ihn aus der
Legende: Rechtsklick auf eine Patch-Zeile und Bearbeiten… wählen. Für den
[[help::glossary::DEFAULT_PATCH|Standard-Patch]] setzt er den Namen und Typ, den Flächen ohne
Patch bekommen. Dasselbe Menü löscht einen Patch; seine Flächen kommen dann zum
Standard-Patch.

Ein Name muss ein einzelnes Wort sein, und kein anderer Patch darf ihn haben.

[[help::glossary::COUPLED_PATCH|Gekoppelte und gemappte Typen]] brauchen mehr als das
Typwort. `cyclic` und `cyclicSlip` nennen ihren Nachbar-Patch und die Transformation zwischen
den zwei Seiten: automatisch, keine, rotational oder translational. "Aus der Geometrie
ermitteln" füllt die Drehung oder Verschiebung aus, die OpenFOAM 14 aus den Flächen finden
würde. "Beide Seiten koppeln" gibt dem Nachbarn im selben Schritt den passenden Typ, der
diesen Patch nennt, mit der umgekehrten Transformation. Die mapped-Typen nennen die Region
und den Patch, aus denen ihre Werte kommen; `mappedInternal` tastet die Zellen in einem
Abstand entlang der Normalen oder in einem Versatz ab, und `mappedExtrudedWall` sagt, welche
Seite die extrudierte Region ist.

Längen werden in der Anzeigeeinheit eingegeben. Anwenden macht alles zu einem einzelnen
Schritt zum Rückgängigmachen.

## new_group_window
title: Neue Gruppe
tip: Eine neue Gruppe für die Patches benennen, für die es geöffnet wurde

Patches können zu Gruppen gehören (`inGroups`), sodass ein Case Randbedingungen für die
ganze Gruppe auf einmal setzen kann statt Patch für Patch. Dieses Fenster benennt eine neue
Gruppe für die Patches, für die es geöffnet wurde: aus einer Patch-Zeile der Legende, oder
aus dem Rechtsklickmenü auf Flächen im Fenster Patch zuweisen, wo es die Patches der
gewählten Flächen nimmt.

Ein Gruppenname ist ein Wort: Geben Sie mehr ein, wird das erste Wort genommen. Zuweisen
macht es zu einem einzelnen Schritt zum Rückgängigmachen.

## assign_patch_window
title: Patch zuweisen
tip: Die gewählten Flächen in einen Patch legen

Patch zuweisen legt Rand-[[help::glossary::FACE|Flächen]] in
[[help::glossary::PATCH|Patches]]. Öffnen Sie es mit [[help::command::mesh::ASSIGN_PATCH]]:
Der Auswahlfilter wechselt auf Flächen, und das Fenster bleibt offen, während Sie Flächen wie
üblich wählen, per Klick oder mit einem Rahmen.

Wählen Sie das Ziel: einen vorhandenen Patch, oder "Neuer Patch…", der nach einem Namen,
einem [[help::glossary::PATCH_TYPE|Typ]] und Gruppen fragt. [[help::command::assign::ASSIGN]]
legt alle gewählten Flächen in das Ziel. [[help::command::assign::UNASSIGN]] nimmt sie aus
ihren Patches, sodass sie zum [[help::glossary::DEFAULT_PATCH|Standard-Patch]] kommen.
[[help::command::assign::NEW]] beginnt einen neuen Patch in seinem Namensfeld.

Flächen zwischen zwei Blöcken liegen im Netz und können zu keinem Patch gehören: Das Fenster
zählt sie und lässt sie aus. Ein Rechtsklick auf eine Fläche bietet dieselben Aktionen als
Menü und legt außerdem die Patches der gewählten Flächen in eine Gruppe.

Jede Zuweisung ist ein einzelner Schritt zum Rückgängigmachen, und die Prüfungen laufen
sofort. [[help::command::mesh::ASSIGN_PATCH]] schließt das Fenster wieder.

## assign_region_window
title: Region zuweisen
tip: Die gewählten Blöcke in eine Region legen

Region zuweisen legt [[help::glossary::BLOCK|Blöcke]] in
[[help::glossary::CELL_ZONE|Regionen]]; blockMesh schreibt jede Region als Zellzone. Öffnen
Sie es mit [[help::command::mesh::ASSIGN_REGION]]: Der Auswahlfilter wechselt auf Blöcke, und
das Fenster bleibt offen, während Sie Blöcke wie üblich wählen.

Wählen Sie das Ziel: eine vorhandene Region, oder "Neue Region…" mit einem Namen aus einem
Wort. [[help::command::assign::ASSIGN]] legt alle gewählten Blöcke hinein, und
[[help::command::assign::UNASSIGN]] nimmt sie heraus, sodass sie zu keiner Region gehören.
[[help::command::assign::NEW]] beginnt eine neue Region in ihrem Namensfeld.

Die Regionszeile des Blockeditors tut dasselbe für einen Block. Jede Zuweisung ist ein
einzelner Schritt zum Rückgängigmachen. [[help::command::mesh::ASSIGN_REGION]] schließt das
Fenster wieder.
