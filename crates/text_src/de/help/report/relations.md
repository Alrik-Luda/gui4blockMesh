# Erklärungen der Beziehungsmeldungen

## refused
tip: Eine Bearbeitung wurde abgelehnt, weil sie eine Beziehung brechen würde

Jede Bearbeitung hält die [[help::glossary::RELATION|Beziehungen]] erfüllt. Diese konnte es
nicht, also hat sich nichts geändert; der Grund nennt die Beziehung im Weg. Bearbeiten Sie
das andere Element der Beziehung, entfernen oder ändern Sie die Beziehung im
[[help::relations::WINDOW|Fenster Beziehungen und Sperren]], oder lassen Sie Bearbeitungen
Beziehungen aufheben: siehe die nächste Erklärung.

## refused_setting_hint
tip: Eine Bearbeitung wurde abgelehnt; die Einstellungen können eine gehaltene Taste Beziehungen aufheben lassen

Nichts hat sich geändert, weil die Bearbeitung eine Beziehung brechen würde. Auf der Seite
Bearbeiten der [[help::preferences::WINDOW|Einstellungen]] lässt sich "Bearbeitungen, die
Beziehungen widersprechen" so einstellen, dass das Halten von Alt stattdessen die
Beziehungen im Weg aufhebt.

## refused_alt_hint
tip: Eine Bearbeitung wurde abgelehnt; Alt halten, um die Beziehungen im Weg aufzuheben

Nichts hat sich geändert. Führen Sie die Bearbeitung erneut aus, während Sie Alt halten: Die
Beziehungen im Weg werden dann aufgehoben und genannt, und die Bearbeitung wird ausgeführt.

## stops_edit
tip: Eine Beziehung verhindert diese Bearbeitung

Die genannten Beziehungen müssten brechen, damit die Bearbeitung geschieht, also wurde sie
nicht ausgeführt. Ändern oder entfernen Sie sie im
[[help::relations::WINDOW|Fenster Beziehungen und Sperren]].

## stopped_where_allowed
tip: Ein Ziehen hielt dort an, wo die Beziehungen es erlauben

Die Auswahl bewegte sich so weit, wie sie konnte, ohne eine Beziehung zu brechen, und hielt
dort an. Ziehen Sie ein anderes Element, oder ändern Sie die Beziehung, die es hält.

## broke_to_edit
tip: Beziehungen wurden für eine Bearbeitung aufgehoben

Die Bearbeitung konnte sie nicht erhalten, und die Einstellungen sagen, in diesem Fall
Beziehungen aufzuheben. Die aufgehobenen Beziehungen werden genannt und entfernt. Rückgängig
bringt sie mit der zurückgenommenen Bearbeitung zurück.

## removed_no_longer_fit
tip: Beziehungen wurden entfernt, weil sich ihre Elemente geändert haben

Eine Beziehung braucht Elemente einer bestimmten Art, etwa gerade Kanten oder Bögen. Nach
der Bearbeitung waren diese es nicht mehr, also wurden die Beziehungen entfernt. Rückgängig
bringt sie zurück.

## points_kept_place
tip: Gesperrte Punkte behielten ihren Platz

Die Bearbeitung hätte [[help::glossary::LOCK|gesperrte]] Punkte verschoben, also wurden ihre
gesperrten Koordinaten zurückgesetzt. Entsperren Sie sie mit [[help::command::mesh::UNLOCK]],
wenn sie sich bewegen sollen.

## swapped_roles
tip: Eine neue Beziehung wurde andersherum hinzugefügt: Das Element, das sich nicht bewegen kann, bleibt

Wenn eine Beziehung hinzugefügt wird, bleibt normalerweise das zuerst gewählte Element, und
die anderen folgen. Hier war ein folgendes gesperrt oder verankert, oder die Beziehung ließ
sich so herum nicht erfüllen, also wurden die Rollen beim Hinzufügen getauscht: Das Element,
das sich nicht bewegen kann, bleibt, und die erste Auswahl folgt. Tauschen im
[[help::relations::WINDOW|Fenster Beziehungen und Sperren]] dreht sie wieder um, wo das geht.

## corners_moved
tip: Beziehungen haben Blockecken verschoben

Um die [[help::glossary::RELATION|Beziehungen]] erfüllt zu halten, wurden die genannten
Ecken mit Ihrer Bearbeitung verschoben. Rückgängig nimmt alles in einem Schritt zurück.

## kind_takes_pick_first
tip: Eine Beziehung braucht zuerst eine andere Auswahl

Jede Art von Beziehung nimmt bestimmte Elemente, etwa zwei gerade Kanten oder einen Bogen und
einen Punkt; die Meldung sagt, welche. Wählen Sie diese, und fügen Sie dann die Beziehung
hinzu.
