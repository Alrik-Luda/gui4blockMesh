# Ansichtsbefehle

## fit
tip: Die Auswahl in die Ansicht einpassen; ohne Auswahl die hervorgehobenen Elemente oder alles

Passt die ausgewählten Elemente in die Ansicht ein; ohne Auswahl die hervorgehobenen; ohne
Hervorhebung das ganze Netz.

## fit_all
tip: Das ganze Netz in die Ansicht einpassen

Passt das ganze Netz in die Ansicht ein, egal was ausgewählt oder hervorgehoben ist.

## home
tip: Zur Startansicht zurückkehren

Kehrt zur Startansicht zurück: Blick auf das Netz von oben über eine Ecke, Kreisen als
Trackball, und das ganze Netz in die Ansicht eingepasst.

## zoom_in
tip: Einen Schritt zur Mitte der Ansicht hin vergrößern

Vergrößert einen Schritt zur Mitte der Ansicht hin. Das Mausrad zoomt stattdessen zum Zeiger
hin.

## zoom_out
tip: Einen Schritt verkleinern

Verkleinert einen Schritt von der Mitte der Ansicht aus.

## front
tip: Das Netz von vorne ansehen

Sieht das Netz von vorne an. Mit Y oben heißt das entlang −Z sehen mit X nach rechts; mit Z
oben entlang +Y. Die Hochachse wird in den [[help::preferences::WINDOW|Einstellungen]]
festgelegt.

## back
tip: Das Netz von hinten ansehen

Sieht das Netz von hinten an, das Gegenteil der Vorderansicht.

## right
tip: Das Netz von rechts ansehen

Sieht das Netz von der rechten Seite an.

## left
tip: Das Netz von links ansehen

Sieht das Netz von der linken Seite an, das Gegenteil der rechten Ansicht.

## top
tip: Das Netz von oben ansehen

Sieht von oben auf das Netz hinab, entlang der Hochachse.

## bottom
tip: Das Netz von unten ansehen

Sieht von unten zum Netz hinauf, das Gegenteil der Draufsicht.

## work_plane_view
tip: Gerade auf die Arbeitsebene sehen, orthografisch, mit ihren Achsen nach rechts und oben

Dreht die Ansicht, um gerade auf die [[help::command::view::WORK_PLANE_XY|Arbeitsebene]] zu
sehen, von der Seite, auf der die Kamera ist, orthografisch, mit den eigenen Achsen der
Ebene nach rechts und oben entlang des Bildschirms, und passt das Modell ein: eine eigene
Standardansicht für eine Referenzebene in beliebigem Winkel (bei einer Weltebene ist es die
passende Standardansicht). Braucht eine Arbeitsebene.

## turn_clockwise
tip: Die Ansicht um eine Vierteldrehung im Uhrzeigersinn um die Blickrichtung drehen

Dreht die Ansicht um eine Vierteldrehung im Uhrzeigersinn um die Blickrichtung, wie der
Pfeil über dem Ansichtswürfel.

## turn_counter_clockwise
tip: Die Ansicht um eine Vierteldrehung gegen den Uhrzeigersinn um die Blickrichtung drehen

Dreht die Ansicht um eine Vierteldrehung gegen den Uhrzeigersinn um die Blickrichtung, wie
der Pfeil über dem Ansichtswürfel.

## quad
tip: Zwischen einer und vier Ansichten wechseln; in vier Ansichten die unter dem Zeiger allein zeigen

Wechselt zu vier Bereichen: oben, vorne und rechts, orthografisch und an den Achsen
ausgerichtet, und die 3D-Ansicht. In den vier Bereichen zeigt es den Bereich unter dem
Zeiger allein; erneut verwendet, kehrt es zu den vieren zurück. Tasten wirken auf den
Bereich unter dem Zeiger.

## orthographic
tip: Zwischen perspektivischer und orthografischer Projektion wechseln

Wechselt zwischen perspektivischer Projektion, in der Fernes kleiner aussieht, und
orthografischer, in der Größen und parallele Linien wahr bleiben, wie in einer technischen
Zeichnung.

## lock_rotation
tip: Kreisen sperren oder erlauben; solange es gesperrt ist, schwenkt die Kreisgeste

Sperrt das Kreisen, oder erlaubt es wieder. Solange das Kreisen gesperrt ist, schwenkt die
Kreisgeste stattdessen, was eine 2D-Ansicht vor dem Umkippen bewahrt.

## next_orbit_mode
tip: Zum nächsten Orbitmodus wechseln: Trackball, oder Drehteller mit X, Y oder Z oben

Wechselt, wie das Kreisen die Ansicht dreht: Trackball, der frei dreht, dann Drehteller mit
X, Y oder Z aufrecht gehalten.

## work_plane_off
tip: Keine Arbeitsebene: Neue Geometrie kommt auf die Ihnen zugewandte Ebene, an den Weltachsen ausgerichtet

Schaltet die Arbeitsebene aus. Neue Punkte, Kanten und Flächen kommen auf die Ihnen
zugewandte Ebene durch den Fokus der Kamera (oder an die gewählten Elemente), an den
Weltachsen ausgerichtet, die der Rechten und dem Oben des Bildschirms am nächsten liegen, wie
ohne Arbeitsebene.

## work_plane_xy
tip: Neue Geometrie auf die XY-Ebene durch den Ursprung zeichnen, auf ihr Raster gefangen

Macht die XY-Ebene durch den Ursprung zur Arbeitsebene. Ihr Raster wird in der Ansicht
gezeichnet, und ohne Auswahl kommen neue Punkte, Kanten und Flächen unter dem Zeiger darauf,
auf das Raster gefangen; neue Quadrate und Quader richten sich an ihren Achsen aus. Mit einer
Auswahl kommt neue Geometrie wie immer dorthin. Der Rasterabstand folgt dem Zoom; jede
fünfte Linie ist stärker und die eigenen Achsen der Ebene sind am stärksten.

## work_plane_yz
tip: Neue Geometrie auf die YZ-Ebene durch den Ursprung zeichnen, auf ihr Raster gefangen

Macht die YZ-Ebene durch den Ursprung zur Arbeitsebene, wie
[[help::command::view::WORK_PLANE_XY]] es für XY tut.

## work_plane_zx
tip: Neue Geometrie auf die ZX-Ebene durch den Ursprung zeichnen, auf ihr Raster gefangen

Macht die ZX-Ebene durch den Ursprung zur Arbeitsebene, wie
[[help::command::view::WORK_PLANE_XY]] es für XY tut.

## work_plane_picked
tip: Neue Geometrie auf die gewählte Referenzebene zeichnen, auf ihr Raster gefangen; zuerst eine Ebene wählen

Macht die gewählte [[help::references::WINDOW|Referenzebene]] zur Arbeitsebene, in
beliebigem Winkel: Ihr Raster wird darauf gezeichnet, gezählt vom Punkt der Ebene, und neue
Geometrie kommt darauf, auf dieses Raster gefangen und an den Achsen der Ebene ausgerichtet.
Die Ebene zu verschieben oder zu drehen nimmt die Arbeitsebene mit; die Ebene zu löschen
schaltet die Arbeitsebene aus.
