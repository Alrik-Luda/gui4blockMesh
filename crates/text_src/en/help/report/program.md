# Program report explanations

## dictionary_changed_outside
tip: The dictionary was changed elsewhere since you last had it open

gui4blockMesh keeps its own record of each dictionary, such as the view you left it in.
Since the file changed outside gui4blockMesh, that record may no longer fit, so it was not
used. The dictionary itself was read as usual.

## relation_not_held
tip: A relation doesn't hold at the moment

The [[help::glossary::RELATION|relation]] was not met after the last change, for example
right after it was read from the file. The next edit near it makes it hold, or use Solve in
the [[help::relations::WINDOW|Relations and locks window]].

## export_impossible
tip: Nothing could be exported

The message gives the reason: no complete block, or a unit or scale that can't be written.
Nothing was written. Fix what it names, then export again.

## write_failed
tip: The file could not be written

Often the folder is read-only, the disk is full, or another program holds the file. Nothing
was changed: the old file is still there. Fix the cause, or choose another file in the
[[help::export::WINDOW|export dialog]].

## no_dictionary_in_case
tip: The case folder holds no blockMeshDict

gui4blockMesh looks in `system/`, in `system/<region>/` and in `constant/polyMesh/`. Check
that you chose the case folder itself, or start a new dictionary with
[[help::command::file::NEW_DICTIONARY]].

## edit_failed
tip: An edit could not be carried out

Something in the mesh stood in the way; the message gives the reason. Nothing was changed,
so the mesh is as it was before.

## key_clash
tip: One key is bound to several commands

Only one of them is done, the one the message names. Change the keys in the Keys page of the
[[help::preferences::WINDOW|Preferences]].

## model_unchecked
tip: The model could not be checked

The checks could not run, for the reason given, so the reports panel may miss problems.
Editing and exporting still work.

## file_unreadable
tip: A file could not be read

The message gives the reason, such as a missing file or missing permission. Check the path.

## file_not_opened
tip: A dictionary could not be opened

The message gives the reason, usually a syntax error with its line and column. Fix it in a
text editor and open the file again.

## settings_not_loaded
tip: Your settings could not be loaded

gui4blockMesh started with its defaults. If the settings file under `~/.gui4blockMesh` was
damaged, it was moved aside; setting your preferences again writes a new one.

## recent_not_loaded
tip: The list of recent dictionaries could not be loaded

The start screen starts with an empty list; opening dictionaries fills it again.

## settings_not_saved
tip: Your settings could not be saved

They apply until gui4blockMesh closes, but are lost after that. Check that `~/.gui4blockMesh`
can be written.

## project_settings_not_saved
tip: The project's settings could not be saved

They apply until the dictionary is closed. Check that `~/.gui4blockMesh` can be written.

## recent_not_saved
tip: The list of recent dictionaries could not be saved

The start screen may not list the dictionary next time. Check that `~/.gui4blockMesh` can be
written.

## project_state_unreadable
tip: The saved view of this dictionary could not be read

The dictionary opened as usual, only without the view you left it in.

## project_state_not_saved
tip: The view of this dictionary could not be saved

Next time the dictionary opens with the default view. Check that `~/.gui4blockMesh` can be
written.

## autosave_not_saved
tip: The autosave could not be written

Unexported work is not protected until the next autosave succeeds. Export to be safe, and
check that `~/.gui4blockMesh` can be written. See the
[[help::recovery::WINDOW|recovery dialog]].

## autosave_not_removed
tip: An old autosave could not be removed

The work is exported, so nothing is lost. Next time the dictionary opens it may offer the old
work back; discard it.

## autosave_unreadable
tip: The autosave could not be read

It was damaged and was set aside, so there is nothing to restore. The dictionary opened as
read from the file.
