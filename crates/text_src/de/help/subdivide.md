# Werkzeug Unterteilen

Tipps, Hinweise und Dokumentation des Werkzeugs Unterteilen.

## cut_needs_edge
tip: Eine Kante wählen (der Linienfilter hilft)

## window
title: Werkzeug Unterteilen
tip: Einen Ring von Blöcken in zwei schneiden, in einem Verhältnis entlang ihrer Kanten

Unterteilen schneidet [[help::glossary::BLOCK|Blöcke]] in zwei. Schalten Sie das Werkzeug
mit [[help::command::mesh::SUBDIVIDE]] ein und zeigen Sie dann auf eine Kante eines Blocks:
Ein Ring zeigt, wo der Schnitt verlaufen würde. Klicken Sie, um dort zu schneiden, oder
drücken Sie auf die Kante und ziehen Sie entlang, um den Ring vor dem Loslassen zu
verschieben.

Ein Schnitt hält nicht an einem Block an. Er läuft als Ring durch jeden Block, der eine
geschnittene Kante teilt, über alle vier Kanten dieser
[[help::glossary::BLOCK_DIRECTION|Richtung]], bis er den Rand erreicht oder sich schließt.
blockMesh braucht das: Ein Block, der ohne seinen Nachbarn geschnitten wird, ließe dem
Nachbarn eine Fläche, wo er jetzt zwei hat. Ein Ring, der eine Kante zweimal an
verschiedenen Stellen schneiden würde oder einen Block in zwei Richtungen, wird abgelehnt.

Jeder geschnittene Block behält seine Zellen: Sie werden an der Zellgrenze geteilt, die dem
Schnitt am nächsten liegt, und die [[help::glossary::GRADING|Gradierung]] wird so geteilt,
dass die Zellen am Schnitt ihre Größe behalten. Gekrümmte Kanten werden entlang ihrer Kurve
geschnitten und behalten ihre Form, und die gekreuzten Flächen übernehmen den Patch der
Fläche, aus der sie kommen.

Das Fenster kann mehr als einen Schnitt setzen, gleichmäßig verteilt, und eine gewählte
Kante bei einem eingegebenen Anteil ihrer Länge schneiden. Jeder Schnitt ist ein einzelner
Schritt zum Rückgängigmachen und wählt die neuen Punkte, sodass ein
Transformationswerkzeug den Ring sofort verschieben kann. [[help::command::mesh::JOIN_BLOCKS]]
macht einen Schnitt rückgängig.
