# Erklärungen der Programmmeldungen

## dictionary_changed_outside
tip: Das Dictionary wurde anderswo geändert, seit Sie es zuletzt offen hatten

gui4blockMesh führt zu jedem Dictionary eigene Aufzeichnungen, etwa die Ansicht, in der Sie
es verlassen haben. Da sich die Datei außerhalb von gui4blockMesh geändert hat, passen diese
vielleicht nicht mehr, also wurden sie nicht verwendet. Das Dictionary selbst wurde wie
üblich gelesen.

## relation_not_held
tip: Eine Beziehung ist gerade nicht erfüllt

Die [[help::glossary::RELATION|Beziehung]] war nach der letzten Änderung nicht erfüllt, etwa
direkt nachdem sie aus der Datei gelesen wurde. Die nächste Bearbeitung in ihrer Nähe
erfüllt sie, oder verwenden Sie Lösen im [[help::relations::WINDOW|Fenster Beziehungen und
Sperren]].

## export_impossible
tip: Nichts konnte exportiert werden

Die Meldung nennt den Grund: kein vollständiger Block, oder eine Einheit oder ein scale, die
nicht geschrieben werden können. Nichts wurde geschrieben. Beheben Sie das Genannte, und
exportieren Sie erneut.

## write_failed
tip: Die Datei konnte nicht geschrieben werden

Oft ist der Ordner schreibgeschützt, der Datenträger voll, oder ein anderes Programm hält die
Datei. Nichts wurde geändert: Die alte Datei ist noch da. Beheben Sie die Ursache, oder
wählen Sie im [[help::export::WINDOW|Exportdialog]] eine andere Datei.

## no_dictionary_in_case
tip: Der Case-Ordner enthält kein blockMeshDict

gui4blockMesh sucht in `system/`, in `system/<region>/` und in `constant/polyMesh/`. Prüfen
Sie, dass Sie den Case-Ordner selbst gewählt haben, oder beginnen Sie mit
[[help::command::file::NEW_DICTIONARY]] ein neues Dictionary.

## edit_failed
tip: Eine Bearbeitung konnte nicht ausgeführt werden

Etwas im Netz stand im Weg; die Meldung nennt den Grund. Nichts wurde geändert, das Netz ist
also wie zuvor.

## key_clash
tip: Eine Taste ist mit mehreren Befehlen belegt

Nur einer davon wird ausgeführt, der in der Meldung genannte. Ändern Sie die Tasten auf der
Seite Tasten der [[help::preferences::WINDOW|Einstellungen]].

## model_unchecked
tip: Das Modell konnte nicht geprüft werden

Die Prüfungen konnten aus dem genannten Grund nicht laufen, also fehlen der Meldungsleiste
vielleicht Probleme. Bearbeiten und Exportieren funktionieren weiter.

## file_unreadable
tip: Eine Datei konnte nicht gelesen werden

Die Meldung nennt den Grund, etwa eine fehlende Datei oder fehlende Rechte. Prüfen Sie den
Pfad.

## file_not_opened
tip: Ein Dictionary konnte nicht geöffnet werden

Die Meldung nennt den Grund, meist einen Syntaxfehler mit Zeile und Spalte. Beheben Sie ihn
in einem Texteditor und öffnen Sie die Datei erneut.

## settings_not_loaded
tip: Ihre Einstellungen konnten nicht geladen werden

gui4blockMesh startete mit seinen Standardwerten. War die Einstellungsdatei unter
`~/.gui4blockMesh` beschädigt, wurde sie beiseitegelegt; Ihre Einstellungen erneut zu setzen
schreibt eine neue.

## recent_not_loaded
tip: Die Liste der zuletzt geöffneten Dictionarys konnte nicht geladen werden

Der Startbildschirm beginnt mit einer leeren Liste; Dictionarys zu öffnen füllt sie wieder.

## settings_not_saved
tip: Ihre Einstellungen konnten nicht gespeichert werden

Sie gelten, bis gui4blockMesh geschlossen wird, gehen danach aber verloren. Prüfen Sie, dass
`~/.gui4blockMesh` beschreibbar ist.

## project_settings_not_saved
tip: Die Einstellungen des Projekts konnten nicht gespeichert werden

Sie gelten, bis das Dictionary geschlossen wird. Prüfen Sie, dass `~/.gui4blockMesh`
beschreibbar ist.

## recent_not_saved
tip: Die Liste der zuletzt geöffneten Dictionarys konnte nicht gespeichert werden

Der Startbildschirm führt das Dictionary beim nächsten Mal vielleicht nicht auf. Prüfen Sie,
dass `~/.gui4blockMesh` beschreibbar ist.

## project_state_unreadable
tip: Die gespeicherte Ansicht dieses Dictionarys konnte nicht gelesen werden

Das Dictionary wurde wie üblich geöffnet, nur ohne die Ansicht, in der Sie es verlassen
haben.

## project_state_not_saved
tip: Die Ansicht dieses Dictionarys konnte nicht gespeichert werden

Beim nächsten Mal öffnet sich das Dictionary mit der Standardansicht. Prüfen Sie, dass
`~/.gui4blockMesh` beschreibbar ist.

## autosave_not_saved
tip: Die automatische Sicherung konnte nicht geschrieben werden

Nicht exportierte Arbeit ist nicht geschützt, bis die nächste automatische Sicherung
gelingt. Exportieren Sie zur Sicherheit, und prüfen Sie, dass `~/.gui4blockMesh`
beschreibbar ist. Siehe den [[help::recovery::WINDOW|Wiederherstellungsdialog]].

## autosave_not_removed
tip: Eine alte automatische Sicherung konnte nicht entfernt werden

Die Arbeit ist exportiert, also geht nichts verloren. Beim nächsten Öffnen des Dictionarys
wird die alte Arbeit vielleicht wieder angeboten; verwerfen Sie sie.

## autosave_unreadable
tip: Die automatische Sicherung konnte nicht gelesen werden

Sie war beschädigt und wurde beiseitegelegt, also gibt es nichts wiederherzustellen. Das
Dictionary wurde so geöffnet, wie es aus der Datei gelesen wurde.
