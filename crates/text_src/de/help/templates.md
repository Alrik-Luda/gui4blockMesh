# Vorlagen

Tipps, Hinweise und Dokumentation der Vorlagen.

## create_new
tip: Wählen, wohin das neue blockMeshDict kommt; es öffnet sich sofort

## insert
tip: In das geöffnete Modell setzen, ein Rückgängig-Schritt

## window
title: Vorlagen
tip: Ein fertiges Netz hinzufügen, bemessen nach den eingegebenen Zahlen

Das Fenster Vorlagen fügt ein [[help::glossary::TEMPLATE|fertiges Netz]] hinzu. Die
Vorlagen sind in vier Gruppen sortiert: Bausteine (vom Quader und den O-Grids bis zum
Rohrkrümmer, Ringspalt, zur Kugel und zum Torus), Benchmark-Fälle mit veröffentlichten
Vergleichsdaten (von der deckelgetriebenen Kavität und der rückspringenden Stufe bis zum
NACA 0012, dem wandmontierten Würfel, der FDA-Düse und je einem Schaufelkanal von NASA
Rotor 37 und Rotor 67), Anwendungen (Venturi-Rohr,
Messblende, Düse, Labyrinthdichtung, Kanal mit Rippen, Windkanal) und blockMesh-Techniken
(der achsensymmetrische Keil, Mehrfach-Gradierung, die gekrümmten Kantentypen, zyklische
Patches).
Vorlagen, die noch kommen, stehen ausgegraut unter „Geplant“ in ihrer Gruppe.

Ruht der Zeiger auf einem Namen, dreht sich das Netz der Vorlage in einer Vorschau, mit
Zellteilung, gezeichnet aus genau dem Dictionary, das die Vorlage schreibt. Wählen Sie eine,
geben Sie ihre Maße und Zellanzahlen ein, und lesen Sie, was sie ist. Ein Benchmark-Fall
behält die Proportionen seiner Veröffentlichung, die unter der Beschreibung genannt ist; nur
seine Bezugslänge (die Stufenhöhe, die Profiltiefe, …) legen Sie fest, und die Zellanzahl
ist die Zahl der Zellen über diese Länge.

Einfügen setzt sie in das geöffnete Netz, am Bezugspunkt oder an einem eingegebenen Punkt,
als einzelnen Schritt zum Rückgängigmachen, mit ihren Blöcken ausgewählt. Vom
Startbildschirm aus beginnt eine Vorlage stattdessen ein neues Dictionary, geschrieben, wo
Sie wählen, und öffnet sich sofort. In beiden Fällen ist das Ergebnis ein gewöhnliches Netz
aus Blöcken mit Patches, das wie jedes andere bearbeitet wird.

## reorder_window
title: Punkte neu ordnen
tip: Die Reihenfolge der Ecken des ausgewählten Blocks wählen

Punkte neu ordnen nimmt die acht Ecken eines [[help::glossary::BLOCK|Blocks]] in anderer
Reihenfolge. Nichts bewegt sich: Nur welche Ecke Punkt 0 ist, und damit in welche Richtung
die [[help::glossary::BLOCK_DIRECTION|Richtungen]] x1, x2 und x3 laufen. Die Zellanzahlen und
die Gradierung gehen mit ihren Richtungen. Öffnen Sie es für einen ausgewählten Block mit
[[help::command::mesh::REORDER_VERTICES_ADVANCED]].

Wählen Sie die Achse, entlang der x1 läuft, und die, entlang der x2 läuft; x3 folgt. Ein
umgestülpter Block (seine Ecken in linkshändiger Reihenfolge) wird markiert, und "Richtig
herum drehen" behebt das, ohne sonst etwas zu ändern. Anwenden macht es zu einem einzelnen
Schritt zum Rückgängigmachen; das Fenster bleibt beim Block.

[[help::command::mesh::REORDER_VERTICES]] erledigt den häufigen Fall für jeden ausgewählten
Block auf einmal.
