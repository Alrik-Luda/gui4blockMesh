# Seitenleiste

Hilfe zur Seitenleiste.

## window
title: Seitenleiste
tip: Die Legende, die Werkzeuge, der offene Dialog, Beziehungen und Sperren, das gewählte Element und das Inventar, neben der Ansicht

Die Seitenleiste enthält, von oben: die [[help::legend::WINDOW|Legende]] der Regionen und
Patches; den Abschnitt Werkzeug, mit den Werkzeugen in Familien, je eine Zeile (Auswählen:
Rahmen, Klick; Transformationsmodus: Geometrie, Bezugspunkt, ob eine Transformation die
gewählten Punkte bewegt oder nur den Bezugspunkt, um den sie dreht und skaliert;
Transformieren: Verschieben, Drehen, Skalieren; Form: Unterteilen, Extrudieren, Rotieren, die
Blöcke bauen oder teilen und keinen Bezugspunkt brauchen; Muster: Spiegeln, Linear, Polar;
Zuweisen: Patch, Region), den Auswahlmodus (Auto, Punkte, Linien, Flächen, Blöcke) und die
Optionen des benutzten Werkzeugs (den [[help::tool_dialog::WINDOW|Werkzeugdialog]],
Unterteilen, die Zuweisen-Dialoge); den offenen Dialog (Extrudieren, Rotieren,
Referenzgeometrie, Muster, Punkte zusammenführen, Trennen, Nicht-konforme Kopplungen, Kanten
projizieren, Patch bearbeiten, Geometrie, Vorlagen, Punkte neu ordnen, Neue Patch-Gruppe) und
[[help::relations::WINDOW|Beziehungen und Sperren]]; den Abschnitt Element; und das
[[help::inventory::WINDOW|Inventar]] des ganzen Modells, zugeklappt, bis Sie es öffnen.
Verlauf und Einstellungen bleiben eigene Fenster. Sie scrollt als eine Spalte, sodass ein
langer Dialog den Rest nach unten schiebt, statt das Modell zu verdecken. Ziehen Sie ihren
Rand, um sie breiter oder schmaler zu machen.

Der Abschnitt Element zeigt das eine gewählte Element (Punkt, Kante, Fläche oder Block).
Seine Maße nehmen eingegebene Werte sofort an, jeder ein Rückgängig-Schritt: die Position
eines Punktes; die Region eines Blocks, die Position seines Punktes 0 und seine Längen
entlang x1, x2 und x3 (eine eingegebene Länge verschiebt die fernen Ecken entlang der Kanten
des Blocks); mit Tab in ein Feld zu gehen wählt seinen Wert aus. Auch ein einzeln gewählter
Kontrollpunkt einer gekrümmten Kante zeigt seine Position, hier und in den Optionen des
Werkzeugs Verschieben. Die Enden, der Mittelpunkt
und die Länge einer Kante und die Mitte einer Fläche werden gezeigt. Darunter sitzt der
Editor des Elements: der [[help::edit_block::WINDOW|Blockeditor]],
[[help::edit_face::WINDOW|Flächeneditor]] oder [[help::edit_edge::WINDOW|Kanteneditor]], für
Zellen, Gradierung, den Patch einer Fläche und die Form einer Kante. Was Sie dort ändern,
wartet, in der Ansicht in der Vorschau, bis Anwenden; Abbrechen,
[[help::command::tool::SELECT]] oder die Wahl eines anderen Elements verwirft es. Darunter
führt Besteht aus auf, woraus das Element gebaut ist (die Flächen, Kanten und Punkte eines
Blocks), Teil von, wozu es gehört (die Kanten, Flächen, Blöcke, Patches und Regionen eines
Punktes), und Neben die Blöcke, die eine Fläche mit einem Block teilen. Listen mit drei oder
weniger Einträgen sind offen; die anderen öffnen sich auf Klick. Den Zeiger auf einem Eintrag
ruhen zu lassen hebt ihn in der Ansicht hervor, ein Klick wählt ihn, und Shift mit Klick
fügt ihn den gewählten Elementen hinzu. Mit mehreren gewählten Elementen bittet der
Abschnitt, eines zu wählen. Öffnet sich ein Dialog, scrollt die Leiste ihn in Sicht.

Es wird jeweils ein Dialog gezeigt: Einen anderen zu öffnen schließt den bisherigen und
verwirft seine Änderungen wie Abbrechen. Nur der Dialog Variablen bleibt neben den anderen
offen, bis er geschlossen wird. Jeder Dialog hat denselben Rahmen: seinen Titel
mit einem × zum Schließen, über einer Linie. Das × der Optionen eines Werkzeugs
(Verschieben, Drehen, Skalieren, Unterteilen, Zuweisen) verlässt das Werkzeug, wie ein Klick
auf seine leuchtende Schaltfläche; das × der anderen Dialoge schließt sie wie Abbrechen.
Dialoge sitzen über dem Abschnitt Element.

Die Leiste sitzt auf der Seite der Ansicht gegenüber ihren Bedienelementen (Ansichtswürfel,
Achsen und Werkzeuge): rechts, außer [[help::command::window::CONTROLS_ON_RIGHT]] legt die
Bedienelemente dorthin. [[help::command::window::SIDE_PANEL]] verbirgt sie; die Dialoge
schweben dann als Fenster, und die Legende und der Werkzeugdialog liegen über der Ansicht.

## close
tip: Schließen; die Optionen eines Werkzeugs schließen sich mit ihrem Werkzeug, also verlässt dies das Werkzeug
