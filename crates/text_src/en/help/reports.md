# Reports panel

Tips, hints and documentation of the reports panel.

## close_notice
title: A notice
tip: Click to close

## dismiss
title: Dismiss a report
tip: Dismiss: hide this report (or this group) in this project until its problem is solved and comes back

## show_dismissed
title: Show dismissed
tip: Bring the dismissed reports back into the list

## filter_severity
title: Errors, Warnings, Notes
tip: Show or hide these reports

## show_subject
title: A report row
tip: Click to show it in the viewport

## window
title: Reports panel
tip: What the checks found: errors, warnings and notes

The model is checked as you edit, and the reports panel lists what the checks found.
[[help::glossary::REPORT|Errors]] are what blockMesh would stop on, warnings what it accepts
but would probably give a poor or unintended mesh, and notes are information only. The
counts in the status bar open the panel.

The checks cover blocks that are broken or inside out, cell counts and grading that
neighbouring blocks disagree on, cells that grow too fast or jump in size from one block to
the next, patch problems, coupled patches that don't match, and edge shapes blockMesh can't
use.

Click a report to select its element and bring it into view. The buttons at the top show or
hide each kind of report.

Reports go away by themselves once their problem is solved: the checks run again after
every edit, a report about an element leaves when the element is gone, and a save that
failed is forgotten once the next one works. The × in front of a report (or a group)
dismisses it: it leaves the list and the counts in this project, and stays dismissed when it
is found again, also after the project is opened again. Once the problem is solved its
dismissal is forgotten, so if it comes back it is shown again. Show dismissed at the end of
the list brings the dismissed reports back. Short notices about what was just done, such as "Opened …", appear
over the viewport; click one to close it.
