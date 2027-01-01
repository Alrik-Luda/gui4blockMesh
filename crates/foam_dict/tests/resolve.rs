//! Behaviour of the macro resolver.

use foam_dict::{DiagnosticKind, MemoryIncludes, NoIncludes, Resolved, Value, parse_resolved};

fn resolve_text(source: &str) -> Resolved {
    parse_resolved(source, &NoIncludes).unwrap()
}

fn values<'a>(resolved: &'a Resolved, keyword: &str) -> &'a [Value] {
    resolved
        .dict
        .find_values(keyword)
        .unwrap_or_else(|| panic!("no `{keyword}`"))
}

#[test]
fn variables_are_spliced_into_values_and_lists() {
    let r = resolve_text("n 10; p (1 $n ${n}); q $n;");
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(values(&r, "q"), [Value::Int(10)]);
    assert_eq!(
        values(&r, "p")[0].as_list().unwrap(),
        [Value::Int(1), Value::Int(10), Value::Int(10)]
    );
}

#[test]
fn a_list_variable_splices_as_one_list_item() {
    let r = resolve_text("g ((2 1 4) (1 1 0.25)); grading (1 $g 1);");
    let grading = values(&r, "grading")[0].as_list().unwrap();
    assert_eq!(grading.len(), 3);
    assert_eq!(grading[1].as_list().unwrap().len(), 2);
}

#[test]
fn lookup_walks_outward_and_latest_definition_wins() {
    let r = resolve_text("x 1; x 2; sub { y $x; x 3; z $x; }");
    let sub = r.dict.find_dict("sub").unwrap();
    assert_eq!(
        sub.find_values("y").unwrap(),
        [Value::Int(2)],
        "parent's latest x"
    );
    assert_eq!(
        sub.find_values("z").unwrap(),
        [Value::Int(3)],
        "local x shadows"
    );
}

#[test]
fn scoped_references_work() {
    let r = resolve_text("a { b 5; } p $a.b; q $:a.b; sub { c $:a.b; d $..p; e $.missing; }");
    assert_eq!(values(&r, "p"), [Value::Int(5)]);
    assert_eq!(values(&r, "q"), [Value::Int(5)]);
    let sub = r.dict.find_dict("sub").unwrap();
    assert_eq!(sub.find_values("c").unwrap(), [Value::Int(5)]);
    assert_eq!(
        sub.find_values("d").unwrap(),
        [Value::Int(5)],
        "$..p goes one level up"
    );
    assert_eq!(r.diagnostics.len(), 1, "only $.missing is undefined");
}

#[test]
fn dictionary_merge_entry_copies_entries() {
    let r = resolve_text("defaults { type wall; } patch1 { $defaults; extra 1; }");
    let patch = r.dict.find_dict("patch1").unwrap();
    assert!(patch.find_values("type").is_some());
    assert!(patch.find_values("extra").is_some());
}

#[test]
fn undefined_variables_are_reported_and_left_in_place() {
    let r = resolve_text("a $nope;");
    assert_eq!(r.diagnostics[0].kind, DiagnosticKind::UndefinedVariable);
    assert_eq!(values(&r, "a"), [Value::Word("$nope".into())]);
}

#[test]
fn strings_expand_single_values_and_keep_environment_names() {
    let r = resolve_text("n 7; s \"cells-$n-${n}\"; e \"$FOAM_CASE/x\";");
    assert_eq!(values(&r, "s"), [Value::Str("cells-7-7".into())]);
    assert_eq!(values(&r, "e"), [Value::Str("$FOAM_CASE/x".into())]);
    assert!(r.diagnostics.is_empty());
}

#[test]
fn calc_results_are_whole_only_where_cpp_gives_an_integer() {
    let r = resolve_text(
        "L 2; h #calc \"0.5*$L\"; n #calc \"$L*5\"; w #calc \"sqrt(2)\"; \
         half #calc \"$L*3/4\"; ofh #calc \"$h/2\"; forced #calc \"$<scalar>L/4\";",
    );
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(values(&r, "h"), [Value::Float(1.0)]);
    assert_eq!(values(&r, "half"), [Value::Int(1)]);
    assert_eq!(values(&r, "ofh"), [Value::Float(0.5)], "h stays a decimal");
    assert_eq!(values(&r, "forced"), [Value::Float(0.5)]);
    assert_eq!(values(&r, "n"), [Value::Int(10)]);
    assert!(matches!(values(&r, "w")[0], Value::Float(f) if (f - 2f64.sqrt()).abs() < 1e-12));
}

#[test]
fn calc_inside_a_list_replaces_just_that_item() {
    let r = resolve_text("v (0 #calc \"1+1\" 3);");
    assert_eq!(
        values(&r, "v")[0].as_list().unwrap(),
        [Value::Int(0), Value::Int(2), Value::Int(3)]
    );
}

#[test]
fn failed_calc_is_reported_and_kept() {
    let r = resolve_text("a #calc \"1/0\";");
    assert_eq!(r.diagnostics[0].kind, DiagnosticKind::CalcFailed);
    assert_eq!(values(&r, "a").len(), 2, "directive and expression stay");
}

#[test]
fn eval_is_evaluated_in_all_three_forms() {
    let r = resolve_text(
        "a 1.0;\nb 4;\n\
         quoted #eval \"$a*$b/2\";\n\
         braced #eval{\n    // a comment, as in the openfoam.com examples\n    sin(pi()*$a/2) * $[b]\n};\n\
         verbatim #eval #{ $[(scalar)b] - 1 #};\n\
         spaced #eval { degToRad(180) };",
    );
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(values(&r, "quoted"), [Value::Int(2)]);
    assert_eq!(values(&r, "braced"), [Value::Int(4)]);
    assert_eq!(values(&r, "verbatim"), [Value::Int(3)]);
    assert!(
        matches!(values(&r, "spaced")[0], Value::Float(f) if (f - std::f64::consts::PI).abs() < 1e-12)
    );
}

#[test]
fn eval_inside_a_vertex_replaces_just_that_coordinate() {
    let r = resolve_text("r 2;\nvertices ((#eval{ $r*cos(0) } 0 #eval \"$r/4\"));");
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    let point = values(&r, "vertices")[0].as_list().unwrap()[0].clone();
    assert_eq!(
        point.as_list().unwrap(),
        [Value::Int(2), Value::Int(0), Value::Float(0.5)]
    );
}

#[test]
fn an_eval_that_cannot_be_evaluated_is_reported_and_kept() {
    let r = resolve_text("v #eval{ rand() };\nw #eval 10 { rand() };");
    assert_eq!(r.diagnostics.len(), 2, "{:?}", r.diagnostics);
    assert_eq!(r.diagnostics[0].kind, DiagnosticKind::CalcFailed);
    assert!(
        r.diagnostics[0]
            .message
            .to_string()
            .starts_with("#eval \"rand()\"")
    );
    assert_eq!(values(&r, "v").len(), 2, "directive and expression stay");
    assert_eq!(r.diagnostics[1].kind, DiagnosticKind::UnsupportedDirective);
}

#[test]
fn the_dollar_brace_brace_shorthand_is_evaluated_like_eval() {
    let r =
        resolve_text("a 2;\nx ${{ $a*3 }};\nvertices ((${{ ${a}/4 }} 0 ${{ 2 > $a ? 1 : -1 }}));");
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(values(&r, "x"), [Value::Int(6)]);
    let point = values(&r, "vertices")[0].as_list().unwrap()[0].clone();
    assert_eq!(
        point.as_list().unwrap(),
        [Value::Float(0.5), Value::Int(0), Value::Int(-1)]
    );
}

#[test]
fn expressions_can_work_with_points_as_vectors() {
    let r = resolve_text(
        "p (3 4 0);\n\
         length #eval{ mag($p) };\n\
         x #eval{ $[(vector)p].x() + $p.y() };\n\
         moved #eval{ $p + vector(0, 0, 1) };\n\
         c #calc \"$p[1]\";\n\
         isLong #eval{ mag($p) > 4 };\n\
         vertices ( #eval{ 2*$p } (0 0 0) );",
    );
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(values(&r, "length"), [Value::Int(5)]);
    assert_eq!(values(&r, "x"), [Value::Int(7)]);
    assert_eq!(
        values(&r, "moved")[0].as_list().unwrap(),
        [Value::Int(3), Value::Int(4), Value::Int(1)]
    );
    assert_eq!(values(&r, "c"), [Value::Float(4.0)]);
    assert_eq!(values(&r, "isLong"), [Value::Word("true".into())]);
    let vertices = values(&r, "vertices")[0].as_list().unwrap();
    assert_eq!(vertices.len(), 2, "the vector is one point");
    assert_eq!(
        vertices[0].as_list().unwrap(),
        [Value::Int(6), Value::Int(8), Value::Int(0)]
    );
}

#[test]
fn a_scoped_variable_still_wins_over_component_access() {
    let r = resolve_text("geo { r 2; }\nd #calc \"$geo.r*2\";\ne #calc \"$geo/r*3\";");
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(values(&r, "d"), [Value::Int(4)]);
    assert_eq!(values(&r, "e"), [Value::Int(6)]);
}

#[test]
fn include_brings_its_definitions_into_scope() {
    let includes = MemoryIncludes::new().with_file("consts", "W 0.5;");
    let r = parse_resolved("#include \"consts\"\nhalf #calc \"$W*2\";", &includes).unwrap();
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(values(&r, "half"), [Value::Float(1.0)]);
    assert!(r.dict.find_values("W").is_some());
}

#[test]
fn include_problems_become_diagnostics() {
    let includes = MemoryIncludes::new()
        .with_file("loop", "#include \"loop\"")
        .with_file("bad", "x (1 2");
    let r = parse_resolved(
        "#include \"missing\"\n#includeIfPresent \"missing\"\n#include \"loop\"\n#include \"bad\"",
        &includes,
    )
    .unwrap();
    let kinds: Vec<_> = r.diagnostics.iter().map(|d| d.kind.clone()).collect();
    assert_eq!(
        kinds,
        [
            DiagnosticKind::IncludeNotFound,
            DiagnosticKind::IncludeCycle,
            DiagnosticKind::IncludeFailed
        ]
    );
}

#[test]
fn unsupported_directives_are_reported_not_executed() {
    let r = resolve_text("#includeEtc \"caseDicts/x\"\nv #codeStream { code #{ int x; #}; };");
    let unsupported = r
        .diagnostics
        .iter()
        .filter(|d| d.kind == DiagnosticKind::UnsupportedDirective)
        .count();
    assert_eq!(unsupported, 2);
}

#[test]
fn resolving_text_without_macros_changes_nothing() {
    let source = "a 1; b (1 2 3); c { d x; }";
    let parsed = foam_dict::parse(source).unwrap();
    let r = foam_dict::resolve(&parsed.dict, &NoIncludes);
    assert_eq!(r.dict, parsed.dict);
    assert!(r.diagnostics.is_empty());
}

#[test]
fn typed_variables_and_casts_work_in_calc() {
    let text = "R 2;\nhalf 0.5;\na #calc \"$<scalar>{R}/sqrt(scalar(2))\";\nb #calc \"$R*$<scalar>half\";\nc #calc \"label(7.9)\";\n";
    let resolved = parse_resolved(text, &NoIncludes).unwrap();
    assert!(
        resolved.diagnostics.is_empty(),
        "{:?}",
        resolved.diagnostics
    );
    let value = |k: &str| resolved.dict.find_values(k).unwrap()[0].as_f64().unwrap();
    assert!((value("a") - 2.0 / 2f64.sqrt()).abs() < 1e-12);
    assert!((value("b") - 1.0).abs() < 1e-12);
    assert!((value("c") - 7.0).abs() < 1e-12);
}

#[test]
fn neg_negates_the_value_after_it() {
    let text = "xMax 3.5;\nn 4;\nxMin #neg $xMax;\nm #neg $n;\npoint (#neg $xMax 0 0);\n";
    let resolved = parse_resolved(text, &NoIncludes).unwrap();
    assert!(
        resolved.diagnostics.is_empty(),
        "{:?}",
        resolved.diagnostics
    );
    assert_eq!(
        resolved.dict.find_values("xMin").unwrap()[0].as_f64(),
        Some(-3.5)
    );
    assert_eq!(
        resolved.dict.find_values("m").unwrap()[0].as_f64(),
        Some(-4.0)
    );
    let point = resolved.dict.find_values("point").unwrap()[0]
        .as_list()
        .unwrap()
        .to_vec();
    assert_eq!(point[0].as_f64(), Some(-3.5));
    assert_eq!(point.len(), 3);
}

#[test]
fn include_inside_a_list_splices_the_file_values() {
    let includes = MemoryIncludes::new().with_file("pts", "(0 0 0)\n(1 0 0)\n");
    let resolved = parse_resolved(
        "vertices\n(\n    #include \"pts\"\n    (2 0 0)\n);\n",
        &includes,
    )
    .unwrap();
    assert!(
        resolved.diagnostics.is_empty(),
        "{:?}",
        resolved.diagnostics
    );
    let list = resolved.dict.find_values("vertices").unwrap()[0]
        .as_list()
        .unwrap()
        .to_vec();
    assert_eq!(list.len(), 3);
}

#[test]
fn slash_scoped_variables_reach_into_sub_dictionaries() {
    let text = r#"
domain { xMin -4; zMax 2; zCells 80; }
aerofoil { xUpper 0.3; }
geometry
{
    aerofoil { type triSurface; }
    cylinder { point1 ($!aerofoil/xUpper -1e3 0); radius $domain/zMax; }
}
point ($domain/xMin 0 $domain/zMax);
cells ($domain/zCells 1 1);
half #calc "$domain/zMax/2";
"#;
    let resolved = parse_resolved(text, &NoIncludes).unwrap();
    assert!(
        resolved.diagnostics.is_empty(),
        "{:?}",
        resolved.diagnostics
    );
    let point = resolved.dict.find_values("point").unwrap()[0]
        .as_list()
        .unwrap()
        .to_vec();
    assert_eq!(point[0].as_f64(), Some(-4.0));
    assert_eq!(point[2].as_f64(), Some(2.0));
    let half = resolved.dict.find_values("half").unwrap()[0].as_f64();
    assert_eq!(half, Some(1.0), "`/2` after a scoped name is a division");
    let geometry = resolved.dict.find_dict("geometry").unwrap();
    let cylinder = geometry.find_dict("cylinder").unwrap();
    let point1 = cylinder.find_values("point1").unwrap()[0]
        .as_list()
        .unwrap()
        .to_vec();
    assert_eq!(
        point1[0].as_f64(),
        Some(0.3),
        "`$!` starts at the top, not at geometry/aerofoil"
    );
    assert_eq!(
        cylinder.find_values("radius").unwrap()[0].as_f64(),
        Some(2.0)
    );
}

#[test]
fn bang_scoped_variables_start_at_the_top_level() {
    let text = "backgroundMesh { xMin -20; xCells 25; }\nvertices (($!backgroundMesh/xMin 0 0));\ncells ($!backgroundMesh/xCells);\n";
    let resolved = parse_resolved(text, &NoIncludes).unwrap();
    assert!(
        resolved.diagnostics.is_empty(),
        "{:?}",
        resolved.diagnostics
    );
    let vertices = resolved.dict.find_values("vertices").unwrap()[0]
        .as_list()
        .unwrap()
        .to_vec();
    assert_eq!(vertices[0].as_list().unwrap()[0].as_f64(), Some(-20.0));
    assert_eq!(
        resolved.dict.find_values("cells").unwrap()[0]
            .as_list()
            .unwrap()[0]
            .as_f64(),
        Some(25.0)
    );
}

#[test]
fn a_missing_include_inside_a_list_is_reported_as_not_found() {
    let r = resolve_text(
        "blocks ( #include \"blockMeshDict.caseBlocks\" hex (0 1 2 3 4 5 6 7) (1 1 1) simpleGrading (1 1 1) );",
    );
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    assert_eq!(r.diagnostics[0].kind, DiagnosticKind::IncludeNotFound);
    assert!(
        r.diagnostics[0]
            .message
            .to_string()
            .contains("was not found")
    );
}

#[test]
fn typed_variables_with_a_unit_are_converted_to_si_in_calc() {
    // As in the pipeCyclic tutorial: `45 [deg]` is read as pi/4 radians.
    let r = resolve_text(
        "halfAngle 45 [deg]; turn 0.5 [rad]; speed 3 [0 1 -1 0 0 0 0];\n\
         s #calc \"sin($<scalar>halfAngle)\";\n\
         t #calc \"2*$<scalar>turn\";\n\
         v #calc \"2*$<scalar>speed\";",
    );
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    let number = |key: &str| r.dict.find_values(key).unwrap()[0].as_f64().unwrap();
    assert!((number("s") - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12);
    assert!((number("t") - 1.0).abs() < 1e-12);
    assert!((number("v") - 6.0).abs() < 1e-12);
    // The entries themselves keep their unit.
    assert_eq!(r.dict.find_values("halfAngle").unwrap().len(), 2);
}

#[test]
fn a_unit_that_is_not_converted_is_reported() {
    let r = resolve_text("speed 3 [rpm]; v #calc \"2*$<scalar>speed\";");
    assert!(
        r.diagnostics.iter().any(|d| d
            .message
            .to_string()
            .contains("unit gui4blockMesh does not convert")),
        "{:?}",
        r.diagnostics
    );
}

#[test]
fn variables_that_double_each_other_do_not_fill_the_memory() {
    let mut text = String::from("a0 (1 2); s0 \"ab\";\n");
    for i in 0..60 {
        let next = i + 1;
        text += &format!("a{next} ($a{i} $a{i}); s{next} \"$s{i}$s{i}\";\n");
    }
    let resolved = resolve_text(&text);
    let is_told = |d: &&foam_dict::Diagnostic| d.kind == DiagnosticKind::TooMuchPutIn;
    assert_eq!(resolved.diagnostics.iter().filter(is_told).count(), 1);
}
