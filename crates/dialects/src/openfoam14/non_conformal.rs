//! Non-conformal couples: OpenFOAM 14's way to couple patches
//! that do not match face for face, the successor of `cyclicAMI`.
//!
//! blockMesh builds the two original patches as plain `patch` or `wall`; after it,
//! createNonConformalCouples reads `system/createNonConformalCouplesDict` and adds a
//! `nonConformalCyclic` pair (`<name>_on_<patch>`) over them, plus the error patches it
//! needs. gui4blockMesh keeps that dictionary beside the blockMeshDict: it is read with the
//! blockMeshDict (through the include resolver, which looks next to the dictionary) and
//! written with it on export.
//!
//! Modelled: a couple given by `patches (<owner> <neighbour>)` with the `cyclicTransform`
//! keywords. Kept as written: couples between regions (`region`, `regions`), couples given
//! by `owner` and `neighbour` dictionaries with patch fields, any other keyword
//! (`moveUpdate`), and top-level entries such as `fields yes;`. The transform's lengths are
//! metres: the utility runs on the mesh blockMesh made, which is in metres.

use std::fmt::Write as _;

use foam_dict::{Dict, Entry, Value};
use mesh_model::{
    BlockMeshModel, CoupleTransform, ElementKey, NonConformalCouple, NonConformalSetup,
};

use super::format::{BANNER, FOOTER, direction, exact, is_valid_word, point};
use super::read::entry_text;
use crate::{ImportIssue, Issue, IssueKind, Severity};

/// The file name of the dictionary createNonConformalCouples reads.
pub const NON_CONFORMAL_DICT: &str = "createNonConformalCouplesDict";

/// The keywords of a couple that are modelled; with any other the couple is kept as written.
const MODELLED_KEYWORDS: [&str; 8] = [
    "patches",
    "transformType",
    "transform",
    "rotationAxis",
    "rotationCentre",
    "rotationAngle",
    "separation",
    "separationVector",
];

/// The two words of `patches (a b)`, if that is what `body` has.
fn patch_pair(body: &Dict) -> Option<(String, String)> {
    let items = body.find_values("patches")?.first()?.as_list()?;
    match items {
        [Value::Word(owner), Value::Word(neighbour)] => Some((owner.clone(), neighbour.clone())),
        _ => None,
    }
}

/// Reads the text of `createNonConformalCouplesDict`; what it found is reported as import
/// findings.
pub(crate) fn read_setup(text: &str) -> (NonConformalSetup, Vec<ImportIssue>) {
    let mut issues = Vec::new();
    let mut setup = NonConformalSetup {
        was_read: true,
        ..NonConformalSetup::default()
    };
    let resolved = match foam_dict::parse_resolved(text, &foam_dict::NoIncludes) {
        Ok(resolved) => resolved,
        Err(error) => {
            issues.push(ImportIssue {
                severity: Severity::Error,
                message: format!(
                    "`{NON_CONFORMAL_DICT}` could not be read ({error}); it is left out and an export would replace it."
                ),
            });
            return (setup, issues);
        }
    };
    for entry in &resolved.dict.entries {
        match entry {
            Entry::Dict { keyword, .. } if keyword == "FoamFile" => {}
            Entry::Dict { keyword, dict } if keyword == "nonConformalCouples" => {
                for couple in &dict.entries {
                    read_couple(couple, &mut setup, &mut issues);
                }
            }
            other => setup.kept_entries.push(entry_text(other)),
        }
    }
    let n_kept = setup.kept_couples.len();
    issues.push(ImportIssue {
        severity: Severity::Note,
        message: format!(
            "`{NON_CONFORMAL_DICT}` read with the dictionary: {}{}.",
            diagnostics::count_text(
                setup.couples.len(),
                "non-conformal couple",
                "non-conformal couples"
            ),
            if n_kept > 0 {
                format!(
                    ", and {} kept as written (between regions or with patch fields)",
                    diagnostics::count_text(n_kept, "couple", "couples")
                )
            } else {
                String::new()
            }
        ),
    });
    (setup, issues)
}

/// One entry of `nonConformalCouples`: modelled if it is a plain couple, else kept.
fn read_couple(entry: &Entry, setup: &mut NonConformalSetup, issues: &mut Vec<ImportIssue>) {
    let Entry::Dict {
        keyword: name,
        dict: body,
    } = entry
    else {
        setup.kept_couples.push(entry_text(entry));
        return;
    };
    let is_plain = body
        .entries
        .iter()
        .all(|e| e.keyword().is_some_and(|k| MODELLED_KEYWORDS.contains(&k)));
    let Some((owner_patch, neighbour_patch)) = patch_pair(body).filter(|_| is_plain) else {
        setup.kept_couples.push(entry_text(entry));
        return;
    };
    let mut messages = Vec::new();
    let transform = super::read::read_transform_of(body, name, 1.0, &mut messages);
    issues.extend(
        messages
            .into_iter()
            .map(|(severity, message)| ImportIssue { severity, message }),
    );
    setup.couples.push(NonConformalCouple {
        name: name.clone(),
        owner_patch,
        neighbour_patch,
        transform,
    });
}

/// The text of `createNonConformalCouplesDict` for `setup`, or `None` if there is nothing to
/// write.
pub(crate) fn render(setup: &NonConformalSetup) -> Option<String> {
    if setup.is_empty() {
        return None;
    }
    let mut out = BANNER.replace(
        "object      blockMeshDict;",
        &format!("object      {NON_CONFORMAL_DICT};"),
    );
    out.push('\n');
    let has_fields = setup
        .kept_entries
        .iter()
        .any(|e| e.trim_start().starts_with("fields"));
    if !has_fields {
        out.push_str(
            "// Patch fields are not added; give the fields `#includeEtc \"caseDicts/setConstraintTypes\"`.\nfields          no;\n\n",
        );
    }
    for text in &setup.kept_entries {
        let _ = writeln!(out, "{text}\n");
    }
    out.push_str("nonConformalCouples\n{\n");
    for couple in &setup.couples {
        let _ = writeln!(out, "    {}\n    {{", couple.name);
        let _ = writeln!(
            out,
            "        patches         ({} {});",
            couple.owner_patch, couple.neighbour_patch
        );
        write_transform(&mut out, &couple.transform);
        out.push_str("    }\n");
    }
    for text in &setup.kept_couples {
        for line in text.lines() {
            let _ = writeln!(out, "    {line}");
        }
    }
    out.push_str("}\n\n");
    out.push_str(FOOTER);
    Some(out)
}

/// The `cyclicTransform` keywords of a couple, lengths in metres.
fn write_transform(out: &mut String, transform: &CoupleTransform) {
    const INDENT: &str = "        ";
    if let Some(word) = transform.type_word() {
        let _ = writeln!(out, "{INDENT}transformType   {word};");
    }
    match transform {
        CoupleTransform::Rotational {
            axis,
            centre,
            angle_degrees,
        } => {
            let _ = writeln!(out, "{INDENT}rotationAxis    {};", direction(*axis));
            let _ = writeln!(out, "{INDENT}rotationCentre  {};", point(*centre, 1.0));
            if let Some(angle) = angle_degrees {
                let _ = writeln!(out, "{INDENT}rotationAngle   {};", exact(*angle));
            }
        }
        CoupleTransform::Translational {
            separation: Some(separation),
        } => {
            let _ = writeln!(out, "{INDENT}separation      {};", point(*separation, 1.0));
        }
        _ => {}
    }
}

/// The checks of the couples: names, the original patches, and the note on the fields.
pub(crate) fn check_couples(model: &BlockMeshModel, issues: &mut Vec<Issue>) {
    let setup = &model.settings().non_conformal;
    let mut names = std::collections::BTreeSet::new();
    for couple in &setup.couples {
        let mut push = |severity, kind, message: String| {
            issues.push(Issue {
                severity,
                kind,
                subject: Some(ElementKey::Settings),
                message,
            });
        };
        let name = &couple.name;
        if !is_valid_word(name) || !names.insert(name.as_str()) {
            push(
                Severity::Error,
                IssueKind::InvalidName,
                format!(
                    "The non-conformal couple name `{name}` is empty, used twice or not a dictionary word."
                ),
            );
        }
        if couple.owner_patch == couple.neighbour_patch {
            push(
                Severity::Error,
                IssueKind::CouplingMismatch,
                format!(
                    "The non-conformal couple `{name}` couples `{}` with itself.",
                    couple.owner_patch
                ),
            );
            continue;
        }
        for side in [&couple.owner_patch, &couple.neighbour_patch] {
            match model.patch(side) {
                None => push(
                    Severity::Error,
                    IssueKind::CyclicNeighbourMissing,
                    format!(
                        "The non-conformal couple `{name}` names the missing patch `{side}`; createNonConformalCouples stops on it."
                    ),
                ),
                Some(patch) if patch.patch_type.is_coupled() => push(
                    Severity::Warning,
                    IssueKind::CouplingMismatch,
                    format!(
                        "The non-conformal couple `{name}` uses `{side}`, which is {} already; the original patches of a couple are normally plain patch or wall.",
                        patch.patch_type.type_word()
                    ),
                ),
                Some(_) => {}
            }
        }
        if let CoupleTransform::Rotational { axis, .. } = &couple.transform
            && axis.length() == 0.0
        {
            push(
                Severity::Error,
                IssueKind::IncompatibleTransforms,
                format!(
                    "The non-conformal couple `{name}` has a rotational transform with a zero axis."
                ),
            );
        }
    }
    if !setup.couples.is_empty() {
        issues.push(Issue {
            severity: Severity::Note,
            kind: IssueKind::CouplingMismatch,
            subject: Some(ElementKey::Settings),
            message: format!(
                "{} written to `{NON_CONFORMAL_DICT}`: run createNonConformalCouples after blockMesh, and give the fields `#includeEtc \"caseDicts/setConstraintTypes\"` so the coupled patches get their conditions.",
                diagnostics::count_text(setup.couples.len(), "non-conformal couple is", "non-conformal couples are")
            ),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;

    const ANNOTATED: &str = r#"
FoamFile { format ascii; class dictionary; location "system"; object createNonConformalCouplesDict; }
fields  no;
nonConformalCouples
{
    cyclicNoTransform { patches (nonCouple1 nonCouple2); }
    cyclic30DegRotation
    {
        patches         (nonCoupleBehind nonCoupleAhead);
        transform       rotational;
        rotationAxis    (-1 0 0);
        rotationCentre  (0 0 0);
        rotationAngle   30;
    }
    cyclic2mTranslation
    {
        patches         (nonCoupleBack nonCoupleFront);
        transform       translational;
        separation      (0 2 0);
    }
    nonConformalMappedWall { regions (solid fluid); patches (surface wall); }
}
"#;

    #[test]
    fn the_annotated_examples_read_and_write_back() {
        let (setup, issues) = read_setup(ANNOTATED);
        assert_eq!(setup.couples.len(), 3);
        assert_eq!(setup.kept_couples.len(), 1, "the couple between regions");
        assert_eq!(setup.kept_entries, ["fields no;"]);
        assert_eq!(
            setup.couples[1].transform,
            CoupleTransform::Rotational {
                axis: DVec3::new(-1.0, 0.0, 0.0),
                centre: DVec3::ZERO,
                angle_degrees: Some(30.0),
            }
        );
        assert!(
            issues
                .iter()
                .any(|i| i.message.contains("older keyword `transform`"))
        );
        let text = render(&setup).unwrap();
        let (again, _) = read_setup(&text);
        assert_eq!(again.couples, setup.couples);
        assert_eq!(again.kept_couples.len(), 1);
        assert!(text.contains("transformType   translational;"), "{text}");
        assert!(text.contains("separation      (0 2 0);"), "metres, as read");
    }

    #[test]
    fn nothing_is_written_without_couples_unless_the_file_was_read() {
        assert!(render(&NonConformalSetup::default()).is_none());
        let emptied = NonConformalSetup {
            was_read: true,
            ..NonConformalSetup::default()
        };
        assert!(
            render(&emptied)
                .unwrap()
                .contains("nonConformalCouples\n{\n}")
        );
    }
}
