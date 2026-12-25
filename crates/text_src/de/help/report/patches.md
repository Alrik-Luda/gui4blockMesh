# Erklärungen der Patch-Meldungen

## faces_without_patch
tip: Die Flächen sind noch in keinem Patch

Gruppen enthalten Patches, also müssen Flächen in einem [[help::glossary::PATCH|Patch]] sein,
bevor ihre Patches einer Gruppe beitreten können. Weisen Sie sie zuerst mit
[[help::command::mesh::ASSIGN_PATCH]] zu.

## unassigned_already
tip: Die gewählten Flächen sind bereits in keinem Patch

Sie kommen zum [[help::glossary::DEFAULT_PATCH|Standard-Patch]]. Nichts hat sich geändert.

## both_patches_need_faces
tip: Die Transformation zu ermitteln braucht Flächen in beiden Patches

Die Transformation wird aus den Flächen der beiden Patches ermittelt. Weisen Sie beiden
Flächen von Blöcken zu und ermitteln Sie sie dann erneut, oder geben Sie die Transformation
im [[help::patch_editor::WINDOW|Patch-Editor]] ein.

## type_needs_neighbour
tip: Ein gekoppelter Patch-Typ braucht seinen Nachbar-Patch

`cyclic`, `cyclicSlip` und die mapped-Typen nehmen ihre Werte von einem anderen Patch. Wählen
Sie den Nachbarn im [[help::patch_editor::WINDOW|Patch-Editor]], bevor Sie anwenden.

## uncoupled
tip: Ein Patch ist nicht mehr gekoppelt und hat jetzt einen einfachen Typ

Sein Nachbar bekam einen anderen Typ oder wurde mit einem anderen Patch gekoppelt, also
bekam diese Seite einen einfachen Typ. Koppeln Sie ihn im
[[help::patch_editor::WINDOW|Patch-Editor]] erneut, wenn Sie das nicht wollten.

## kept_entries_lost
tip: Ein Patch hat aus der Datei behaltene Einträge verloren

gui4blockMesh behält Patch-Einträge, die es nicht abbildet, aber nur für den Typ, für den sie
geschrieben wurden. Der Typ des Patches hat sich geändert, also entfielen sie. Rückgängig
bringt sie zurück.

## name_taken
tip: Ein anderer Patch hat diesen Namen

Patch-Namen müssen eindeutig sein. Wählen Sie einen anderen Namen, oder legen Sie die Flächen
in den vorhandenen Patch.
