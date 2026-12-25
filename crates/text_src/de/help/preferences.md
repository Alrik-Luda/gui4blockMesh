# Einstellungen

Tipps, Hinweise und Dokumentation der Einstellungen.

## apply_as_default
tip: Die Werte dieser Seite zu Ihren Standardwerten für jedes Projekt machen

## use_defaults
tip: Dieses Projekt folgt auf dieser Seite wieder Ihren Standardwerten

## source_mark_own
title: Herkunftsmarke: eigener Wert
tip: Der eigene Wert dieses Projekts gilt. Klicken, um stattdessen Ihren Standard zu verwenden.

## source_mark_own_same
title: Herkunftsmarke: eigener Wert, gleich dem Standard
tip: Der eigene Wert dieses Projekts gilt (gleich Ihrem Standard). Klicken, um Ihrem Standard zu folgen.

## source_mark_default
title: Herkunftsmarke: Standard
tip: Ihr Standard gilt. Ändern Sie den Wert, um den eigenen dieses Projekts zu setzen.

## display_unit
tip: Worin Sie überall sehen und eingeben; das Modell bleibt darunter in Metern
hint: "Wie im Dictionary" zeigt die eigene Einheit des Dictionarys, wenn es eine nennt (`units [mm];`), und sonst Meter: Ein bloßer Faktor wie `scale 0.1` nennt keine Einheit. Die Statusleiste sagt immer, welche Einheit gezeigt wird.

## write_back_unit
tip: Der scale, den das Dictionary beim Export bekommt

## significant_digits
tip: Behaltene Stellen jeder geschriebenen Koordinate, gezählt von der Größe des ganzen Modells, sodass kleine Geometrie in jeder Einheit ihre Einzelheiten behält und Rundungsreste (etwa 0.00000000000000287) als 0 geschrieben werden

## interface_size
tip: Die Größe der ganzen Oberfläche: Text, Menüs, Fenster, Leisten und die Legende der Regionen und Patches

## gizmo_size
tip: Eine Lupe für das Transformationsgizmo, die Ansichtsachsen, den Ansichtswürfel und die Ansichtskugel, und die Richtungsmarken

## close_automatically
tip: Eine neue Kante, die eine Schleife schließt, ergibt die Fläche, eine neue Fläche, die eine Hülle schließt, den Block

## merge_coincident_points
tip: Ein Punkt, der genau auf einen anderen fällt (wie beim Fangen mit Ctrl), wird mit dem schon vorhandenen zusammengeführt

## anchor_placed_points
tip: Ein Punkt, den Sie eingeben oder fangen, wird verankert: Beziehungen bewegen ihn nie, nur Sie. Verankern und lösen von Hand im Fenster Beziehungen

## check_while_dragging
tip: Aus: Die Prüfung läuft, wenn das Ziehen endet (schneller bei großen Modellen)

## typed_tool_values
tip: An: Ein im Dialog Verschieben, Drehen oder Skalieren eingegebener Wert gilt, wenn Sie sein Feld verlassen. Aus: Eingegebene Werte warten bis Anwenden, der nächsten Station für Tab nach dem letzten Feld

## cells_of_new_block
tip: Je Richtung, wo kein Nachbarblock entscheidet

## relation_conflicts
tip: Wenn die Beziehungen zwischen Kanten einer Bearbeitung nicht nachgeben können. Eine aufgehobene Beziehung wird entfernt (Rückgängig bringt sie zurück), und der Hinweis nennt sie. Sperren werden nie aufgehoben.

## face_aspect_ratio_limit
tip: Wie weit eine Flächeninhaltsbeziehung (fest, gleich oder Verhältnis) eine Fläche strecken darf, um ihren Flächeninhalt zu halten: die mittlere Länge eines Paars gegenüberliegender Seiten über die des anderen. Eine Bearbeitung, die eine Fläche weiter strecken würde, wird abgelehnt, und der Hinweis nennt die Fläche; eine Fläche, die schon über der Grenze liegt, darf so bleiben

## face_corner_angle_limit
tip: Wie weit eine Flächeninhaltsbeziehung eine Ecke einer Fläche schließen darf, um ihren Flächeninhalt zu halten. Eine Bearbeitung, die eine Ecke weiter schließen würde, wird abgelehnt, und der Hinweis nennt die Fläche; eine Fläche, die schon über der Grenze liegt, darf so bleiben

## window
title: Einstellungen
tip: Wie gui4blockMesh aussieht und arbeitet: Darstellung, Einheiten, Navigation, Tasten, Sprache

Das Einstellungsfenster legt fest, wie gui4blockMesh aussieht und arbeitet. Jede Änderung
gilt sofort. Öffnen Sie es mit [[help::command::edit::PREFERENCES]].

**Allgemein:** die Anzeigeeinheit, in der Sie sehen und eingeben, die Einheit, in der das
Dictionary geschrieben wird, die signifikanten Stellen geschriebener Koordinaten, der
OpenFOAM-Dialekt, die Sprache und wie viele Rückgängig-Schritte aufbewahrt werden.
**Darstellung:** das Farbschema (dunkel, hell, oder wie das System eingestellt ist; dunkel
und hell auch mit hohem Kontrast), die Größe der Gizmos, welche Seite der Ansicht die
Bedienelemente trägt, und Ansichtswürfel und 3D-Gizmo. **Navigation:** die Mausbelegung, wie
das Kreisen dreht, die Hochachse und animierte Ansichtswechsel. **Bearbeiten:** Flächen und
Blöcke automatisch schließen, zusammenfallende Punkte zusammenführen, platzierte Punkte
verankern, prüfen beim Ziehen, die Zellen eines neuen Blocks und was geschieht, wenn eine
Bearbeitung [[help::glossary::RELATION|Beziehungen]] widerspricht. **Tasten:** die
Tastenbelegung und die Tasten jedes Befehls.

Ihre Einstellungen gelten für jedes Projekt. Auf den Seiten Allgemein und Bearbeiten lässt
sich ein Wert auch nur für das geöffnete Projekt setzen; er wird in gui4blockMeshs eigenen
Aufzeichnungen zum Projekt unter `~/.gui4blockMesh` gehalten, nicht im Dictionary. Eine
Marke neben jeder Zeile sagt, wessen Wert gilt. "Als Standard übernehmen" macht die
Projektwerte einer Seite zu Ihren eigenen, und "Standardwerte verwenden" lässt das Projekt
wieder Ihren folgen. Darstellung, Navigation und Tasten sind immer Ihre eigenen.

Solange es nicht exportierte Änderungen gibt, werden sie im auf der Seite Allgemein
eingestellten Abstand automatisch gesichert, und noch einmal beim Schließen; siehe den
[[help::recovery::WINDOW|Wiederherstellungsdialog]].

## variables_on_export
tip: Das Dictionary mit seinen Variablen und Ausdrücken schreiben oder mit jedem Ausdruck zu einer Zahl ausgerechnet. Der Exportdialog beginnt damit und kann für einen einzelnen Export abweichen

## comments_on_export
tip: Die Schritte, Beziehungen, Sperren und lose Geometrie als Kommentare im Dictionary behalten oder ein sauberes ohne sie schreiben. Der Exportdialog beginnt damit und kann für einen einzelnen Export abweichen
