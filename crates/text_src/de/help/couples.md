# Nicht-konforme Kopplungen

Tipps, Hinweise und Dokumentation der nicht-konformen Kopplungen.

## name
tip: createNonConformalCouples nennt die gekoppelten Patches <name>_on_<patch>
hint: Ein Wort, das keine andere Kopplung verwendet.

## window
title: Nicht-konforme Kopplungen
tip: Patches verbinden, deren Flächen nicht übereinstimmen, nachdem blockMesh gelaufen ist

Nicht-konforme Kopplungen verbinden zwei [[help::glossary::PATCH|Patches]], deren Flächen
nicht übereinstimmen müssen, etwa das gleitende Interface um ein rotierendes Teil. OpenFOAM
14 tut dies nicht in blockMesh. blockMesh baut die zwei Seiten als einfache `patch` oder
`wall`, und das Hilfsprogramm createNonConformalCouples koppelt sie danach, aus
`createNonConformalCouplesDict`. Der Export schreibt dieses Dictionary neben das
blockMeshDict. Öffnen Sie das Fenster mit [[help::command::mesh::NON_CONFORMAL_COUPLES]].

Das Fenster führt die Kopplungen auf und bearbeitet jeweils eine: ihren Namen, den Owner-
und den Nachbar-Patch und die Transformation, die den Nachbarn auf den Owner trägt, die
keine, rotational oder translational sein oder aus der Geometrie ermittelt werden kann. Jedes
Hinzufügen, Anwenden oder Entfernen ist ein einzelner Schritt zum Rückgängigmachen.
Kopplungen, die das Fenster nicht bearbeiten kann, etwa solche zwischen Netzregionen oder
mit Patch-Feldern, bleiben wie geschrieben und werden gezählt.

Für eine Kopplung namens `<name>` fügt das Hilfsprogramm die Patches `<name>_on_<owner>` und
`<name>_on_<neighbour>` hinzu. Die Felder des Case bekommen ihre Bedingungen aus
`#includeEtc "caseDicts/setConstraintTypes"`. [[help::command::mesh::SPLIT]] kann ein solches
Patch-Paar mit seiner Kopplung in einem Zug erzeugen.
