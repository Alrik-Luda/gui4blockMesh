# Unterteilen

Hinweise und Fehlertexte von Unterteilen und Verbinden.

## cut_outside_edge
der Schnitt muss innerhalb der Kante liegen

## ring_meets_edge_twice
der Ring trifft eine Kante, die er schon an anderer Stelle schneidet

## ring_cuts_two_directions
der Ring würde einen Block in zwei Richtungen schneiden

## ring_meets_block_twice
der Ring trifft einen Block, den er schon an anderer Stelle schneidet

## edge_in_no_block
die Kante gehört zu keinem Block

## join_different_regions
die zwei Blöcke liegen in verschiedenen Regionen

## join_no_shared_face
die zwei Blöcke teilen keine Fläche

## join_face_not_quad
die gemeinsame Fläche muss vier Ecken haben

## join_not_sound
die zwei Blöcke ergäben zusammen kein einwandfreies Hexaeder

## cut_not_followed
der Schnitt kann nicht durch einen Block entlang von ihm verfolgt werden

## cut_nothing_across
der Schnitt erreicht einen Block, dem gegenüber nichts zum Verbinden liegt

## cut_not_followed_every
der Schnitt kann nicht durch jeden Block entlang von ihm verfolgt werden

## join_face_outside
eine Fläche quer zum Schnitt gehört zu keinem der zu verbindenden Blöcke

## cut_point_missing
der Schnittpunkt auf der Kante fehlt

## block_gone
ein Block ist weg

## corner_gone
eine Ecke ist weg

## join_side_split
eine Seite der Verbindung liegt halb in {first_patch} und halb in {second_patch}

## face_crossed_one_side
eine Fläche, die der Ring nur auf einer Seite kreuzt, kann nicht geteilt werden (eine lose Fläche?)

## not_subdivided
Nicht unterteilt: {problem}.

## subdivided
Unterteilt: {blocks} geschnitten, {points} neu.

## pick_two_blocks
Wählen Sie die zwei zu verbindenden Blöcke (der Blockfilter hilft); {blocks} gewählt.

## not_joined
Nicht verbunden: {problem}.

## two_blocks_joined
Zwei Blöcke zu einem verbunden.

## joined_across_cut
Über den ganzen Schnitt verbunden: {blocks} zu {n_pairs}.
