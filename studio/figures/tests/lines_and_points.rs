//! A plain line, a node's dot and ring, and a true circle: what is read, written, laid out and typeset. Nothing that was there
//! before them changes (`core_b_*` and the examples hold that).
use ntex_figures::model::*;
use ntex_figures::{format, layout, parse, tikz};

fn fig(src: &str) -> Figure {
    let (figure, diags) = parse::parse(src);
    assert!(diags.iter().all(|d| d.severity != Severity::Error && d.severity != Severity::Warning), "{src}: {:?}", diags);
    figure
}
fn kept(src: &str) {
    assert_eq!(format::format(&fig(src)).trim_end(), src, "written back as it was");
}
fn arrow_path(s: &Scene, i: usize) -> (Pt, Pt) {
    let d = s.draws.iter().filter_map(|d| match d { Draw::Path { obj: ObjRef::Arrow(_), start, segs, .. } => Some((*start, segs.clone())), _ => None }).nth(i).expect("an arrow");
    let end = match d.1.last().unwrap() { Seg::Line(e) | Seg::Cubic(_, _, e) => *e };
    (d.0, end)
}
fn near(a: Pt, b: Pt) -> bool { (a.x - b.x).hypot(a.y - b.y) < 0.002 }

#[test]
fn a_line_has_no_head_and_comes_back_as_written() {
    for s in ["A -> B plain", "A -5-> B plain", "A --> B plain", "A ..> B plain", "A -> B bend-left color=blue plain", "A -> A plain"] { kept(s); }
    let f = fig("A -5-> B plain");
    let s = layout::layout(&f);
    assert!(s.draws.iter().any(|d| matches!(d, Draw::Path { obj: ObjRef::Arrow(_), start_tip: None, end_tip: None, stroke: Some(k), .. } if !k.double)));
    let t = tikz::picture(&f, &s);
    assert!(t.contains(", dash, /tikz/.cd") && t.contains("{$5$}") && !t.contains("rightarrow"), "{t}");
}

#[test]
fn a_dot_and_a_ring_come_back_as_written() {
    for s in ["A \"\" at 1,0 dot", "v at 1,0 dot", "v at 1,0 dot label=above", "v at (1,2) color=blue dot label=left", "v at 1,0 ring", "v dot"] { kept(s); }
}

#[test]
fn lines_run_right_to_a_dot_and_to_an_unnamed_corner() {
    for s in ["A \"\" at (0,0) dot\nB at (3,1) dot\nA -> B plain", "A \"\" at (0,0)\nB \"\" at (3,1)\nA -> B plain"] {
        let f = fig(s);
        let sc = layout::layout(&f);
        let (a, b) = arrow_path(&sc, 0);
        assert!(near(a, Pt { x: 0.0, y: 0.0 }) && near(b, Pt { x: 3.0, y: 1.0 }), "{s}: {a:?} {b:?}");
        let t = tikz::picture(&f, &sc);
        assert!(t.contains("(0,0) -- (3,1)") && t.contains("line cap=round"), "TeX draws it there too: {t}");
    }
    // an arrow still stops short of a dot, so its head shows
    let sc = layout::layout(&fig("A \"\" at (0,0) dot\nB \"\" at (3,0) dot\nA -> B"));
    assert!(arrow_path(&sc, 0).1.x < 2.95);
}

#[test]
fn edges_into_one_vertex_stay_straight() {
    let sc = layout::layout(&fig("A \"\" at (0,0.4) dot\nB \"\" at (0,-0.4) dot\nC \"\" at (3,0) dot\nA -> C plain\nB -> C plain"));
    for i in 0..2 { assert!(near(arrow_path(&sc, i).1, Pt { x: 3.0, y: 0.0 })); }
}

#[test]
fn a_dots_name_stands_beside_it_and_not_in_the_way_of_an_arrow() {
    let at = |side: &str| {
        let f = fig(&format!("v at (2,1) dot{side}"));
        let sc = layout::layout(&f);
        let l = sc.draws.iter().find_map(|d| if let Draw::Label { at, .. } = d { Some(*at) } else { None }).unwrap();
        (l.x - 2.0, l.y - 1.0)
    };
    assert!(at("").0 > 0.1 && at("").1 == 0.0);
    assert!(at(" label=left").0 < -0.1 && at(" label=above").1 > 0.1 && at(" label=below").1 < -0.1);
    let f = fig("v at (2,1) dot\nw at (5,1)\nv -> w");
    let t = tikz::picture(&f, &layout::layout(&f));
    assert!(t.contains("circle[radius=1.6pt]") && !t.contains("(n1) at (2,1) {$v$}"), "{t}");
}

#[test]
fn rings_match_and_arrows_stop_at_them() {
    let f = fig("a at (0,0) ring\nb \"x_{12}\" at (3,0) ring\na -> b");
    let sc = layout::layout(&f);
    let r: Vec<f32> = sc.anchors.iter().map(|a| a.2.max.x - a.1.x).collect();
    assert!((r[0] - r[1]).abs() < 1e-5 && r[0] >= 0.24, "{r:?}");
    let (a, b) = arrow_path(&sc, 0);
    assert!((a.x - r[0]).abs() < 0.005 && (3.0 - b.x - r[1]).abs() < 0.005, "{a:?} {b:?} {r:?}");
    let t = tikz::picture(&f, &sc);
    assert!(!t.contains("(n1) --") && t.contains("{$a$}"), "{t}");
}

#[test]
fn a_circle_is_round_wherever_it_is_and_however_it_is_turned() {
    for s in ["blob o \"\" shape=circle size=3,3 at (1,1)", "blob o \"\" shape=circle size=3,3 angle=37 at (1,1)"] {
        kept(s);
        let sc = layout::layout(&fig(s));
        let pts = sc.draws.iter().find_map(|d| if let Draw::Path { start, segs, .. } = d { Some(layout::flatten(*start, segs)) } else { None }).unwrap();
        for q in &pts { let r = (q.x - 1.0).hypot(q.y - 1.0); assert!((r - 1.5).abs() < 0.001, "{s}: {r}"); }
    }
    // with `size` unlike in its two ways it is an ellipse; alone it is a circle round what is in it
    let sc = layout::layout(&fig("blob o \"\" {a, b, c} shape=circle"));
    assert_eq!(sc.shapes[0].half.0, sc.shapes[0].half.1);
}

#[test]
fn an_unnamed_node_with_no_mark_still_prints_nothing() {
    let f = fig("A \"\" at 1,0");
    let sc = layout::layout(&f);
    assert!(!sc.draws.iter().any(|d| !matches!(d, Draw::Label { .. })));
    kept("A \"\" at 1,0");
}

#[test]
fn a_loop_keeps_off_a_dots_name() {
    let top = |src: &str| {
        let s = layout::layout(&fig(src));
        let pts = s.draws.iter().find_map(|d| if let Draw::Path { obj: ObjRef::Arrow(0), start, segs, .. } = d { Some(layout::flatten(*start, segs)) } else { None }).unwrap();
        let far = pts.iter().fold(pts[0], |b, q| if q.x.hypot(q.y) > b.x.hypot(b.y) { *q } else { b });
        assert!(near(pts[0], Pt { x: 0.0, y: 0.0 }) && near(*pts.last().unwrap(), pts[0]), "a line's loop meets its dot");
        far
    };
    assert!(top("v -> v plain\nv at (0,0) dot").y > 0.4, "above, as ever");
    assert!(top("v -> v plain\nv at (0,0) dot label=above").y < -0.4, "below when the name is above");
    // with a line running down from it, the loop goes to a clear side
    let q = top("v -> v plain\nv at (0,0) dot label=above\nw at (0,-2) dot\nv -> w plain");
    assert!(q.x > 0.4 && q.y.abs() < 0.3, "{q:?}");
    let q = top("v -> v plain\nv at (0,0) dot label=above\nw at (0,-2) dot\nu at (2,0) dot\nv -> w plain\nu -> v plain");
    assert!(q.x < -0.4 && q.y.abs() < 0.3, "{q:?}");
}

#[test]
fn two_lines_between_the_same_dots_bow_apart_and_meet_both() {
    let s = layout::layout(&fig("A at (0,0) dot\nB at (3,0) dot\nA -> B plain\nB -> A plain"));
    let mid = |i: usize| {
        let (start, segs) = s.draws.iter().filter_map(|d| if let Draw::Path { obj: ObjRef::Arrow(_), start, segs, .. } = d { Some((*start, segs.clone())) } else { None }).nth(i).unwrap();
        let pts = layout::flatten(start, &segs);
        pts[pts.len() / 2].y
    };
    let (a, b) = (arrow_path(&s, 0), arrow_path(&s, 1));
    assert!(near(a.0, b.1) && near(a.1, b.0) && near(a.0, Pt { x: 0.0, y: 0.0 }));
    assert!(mid(0) * mid(1) < 0.0 && (mid(0) - mid(1)).abs() > 0.3, "{} {}", mid(0), mid(1));
}

#[test]
fn a_side_with_no_dot_is_said_not_swallowed() {
    let (_, d) = parse::parse("v at (0,0) label=above");
    assert!(d.iter().any(|d| d.severity == Severity::Warning), "{d:?}");
}

#[test]
fn two_dashes_are_a_line_too() {
    for (src, says) in [("A -- B", "A -> B plain"), ("A -- B -- C", "A -> B plain\nB -> C plain"), ("A -- B dashed", "A --> B plain")] {
        let f = fig(src);
        assert!(f.items.iter().filter(|i| matches!(i, Item::Arrow(_))).all(|i| matches!(i, Item::Arrow(a) if a.head == Head::Plain)), "{src}");
        assert_eq!(f.items.iter().filter(|i| matches!(i, Item::Arrow(_))).count(), says.lines().count(), "{src}");
        let again = fig(says);
        let line = |f: &Figure| f.items.iter().filter_map(|i| if let Item::Arrow(a) = i { Some((a.from.clone(), a.to.clone(), a.line, a.label.clone())) } else { None }).collect::<Vec<_>>();
        assert_eq!(line(&f), line(&again), "{src} is {says}");
    }
    // what had dashes in it already is read as it was
    assert!(matches!(&fig("A --f--> B").items.iter().find(|i| matches!(i, Item::Arrow(_))), Some(Item::Arrow(a)) if a.head == Head::To && a.line == Line::Dashed));
}
#[test]
fn a_bullet_is_a_bullet_on_the_canvas() {
    assert_eq!(ntex_figures::unicode::preview(r"\bullet"), "•");
}

#[test]
fn a_line_ends_where_it_is_drawn_whatever_word_stands_near() {
    let lines = |src: &str| -> String {
        let f = fig(src);
        tikz::picture(&f, &layout::layout(&f)).lines().filter(|l| l.contains("commutative diagrams/.cd")).map(|l| l.to_string() + "\n").collect()
    };
    // a bond with a δ+ just under it, and an arrow whose end is on a set's rim with a name beside it
    for (line, word) in [
        ("P \"\" at (0.391,0.838)\nQ \"\" at (0.781,0.613)\nP -5-> Q plain", "W \"\\text{$\\delta^+$}\" at (0.406,0.458)"),
        ("G \"\" at (0,0)\nH \"\" at (2,0)\nG -> H", "W \"\\text{enzyme}\" at (1.6,0.2)"),
        ("cayley C_4 name=C at (0,0)", "W \"\\text{enzyme}\" at (0.6,0.6)"),
    ] {
        assert_eq!(lines(&format!("{line}\n{word}\n")), lines(line), "{word} took an end");
    }
    // the node it names still stops it, a nearer stranger or not, and so do words on the spot of a name that prints nothing
    assert!(lines("A at (0,0)\nB at (3,0)\nW \"w\" at (2.6,0.1)\nA -> B").contains("(n1) -- (n2)"));
    assert!(lines("A at (0,0)\nB \"\" at (3,0)\nBc \"\\text{enzyme}\" at (3,0)\nA -> B plain").contains("(n1) -- (n3)"));
}
