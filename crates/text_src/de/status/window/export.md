# Exportieren

Die Zusammenfassungen und wechselnden Texte des Exportfensters.

## replaces_file
Die Datei existiert und wird ersetzt. Ihre jetzige Fassung wird als {backup} aufbewahrt.

## also_writes
Schreibt auch {name} daneben.

## also_writes_replaced
Schreibt auch {name} daneben (es existiert: ersetzt, die jetzige Fassung als Sicherung aufbewahrt).

## check
Prüfung vor dem Export: {reports}.

## parametric
Das Original verwendet parametrische Ausdrücke ($Variablen, #calc, #include, ...). Sie
werden als einfache Zahlen geschrieben, ohne die Variablen.

## parametric_backup
Das Original verwendet parametrische Ausdrücke ($Variablen, #calc, #include, ...). Sie
werden als einfache Zahlen geschrieben, ohne die Variablen. Das Original mit seinen
Variablen bleibt in der Sicherung.

## keep_loose
{what} als Kommentare behalten

## keep_loose_both
{edges} und {faces} als Kommentare behalten

## relations_kept
{relations} und {locks} werden als Kommentare behalten: blockMesh übergeht sie, gui4blockMesh
liest sie wieder ein. Die auf Kanten, die nicht geschrieben werden, entfallen mit ihnen.

## comments_dropped
Das Original hat {comments}. Kommentare werden noch nicht behalten, die exportierte Datei
hat also keine.

## comments_dropped_backup
Das Original hat {comments}. Kommentare werden noch nicht behalten, die exportierte Datei
hat also keine. Sie bleiben in der Sicherung.

## evaluate_expressions
Nur Zahlen schreiben, ohne die {variables}

## steps_kept
count: n
one: {n} Schritt bleibt als Kommentar erhalten: blockMesh übergeht ihn, gui4blockMesh liest ihn wieder ein.
other: {n} Schritte bleiben als Kommentare erhalten: blockMesh übergeht sie, gui4blockMesh liest sie wieder ein.
