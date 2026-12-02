# Recovery

Help of the recovery dialog.

## window
title: Recovering unexported work
tip: Unexported work on this dictionary was autosaved: restore it, or discard it

While a dictionary has changes that are not exported, gui4blockMesh autosaves them, every few
minutes as set in the [[help::preferences::WINDOW|Preferences]], and once more when you close
the dictionary, open another or quit. This dialog appears when you open a dictionary that has
such work waiting.

**Restore it** puts the autosaved work in place of what was read from the file. It counts as
unexported, so export it to write it to the file. **Discard it** removes the autosave and
keeps what the file holds.

If the file has changed outside gui4blockMesh since the work began, the dialog says so.
Restoring then brings back the work as it was in gui4blockMesh, and the next export replaces
the file, which is kept as a backup.

The autosave is removed after every export, and when you close with nothing unexported.
