# Erklärungen der Transformationsmeldungen

## points_stayed_on_geometry
tip: Auf Geometrie projizierte Punkte blieben darauf

Ein projizierter Punkt gehört zu seiner Oberfläche, also nimmt ihn das Verschieben der
Auswahl nicht von ihr herunter. Um ihn frei zu bewegen, entfernen Sie zuerst seine
Projektion.

## points_merged_on_landing
tip: Verschobene Punkte landeten auf anderen Punkten und wurden zusammengeführt

"Zusammenfallende Punkte zusammenführen" ist in den
[[help::preferences::WINDOW|Einstellungen]] an, also werden Punkte, die genau auf anderen
landen, zu einem. Rückgängig nimmt es zurück.

## points_not_merged
tip: Verschobene Punkte landeten auf anderen, konnten aber nicht zusammengeführt werden

Der Grund wird genannt, etwa ein Block, der zu weit zusammenfallen würde. Die Punkte bleiben
übereinander, nicht zusammengeführt; schieben Sie sie auseinander, oder führen Sie sie mit
[[help::command::mesh::MERGE_POINTS]] zusammen.

## lasso_not_built
tip: Die Lasso-Auswahl ist noch nicht gebaut

Die Taste ist dafür reserviert. Verwenden Sie solange das Rahmenwerkzeug,
[[help::command::tool::BOX]].
