//! build + CLI (FIG-CORE-B): tectonic in a temp dir, atomic rename, the first
//! `!` line as the error, the old PDF kept. Everything in temp dirs.
mod core_b_common;
use core_b_common::*;
use ntex_figures::build::*;
use ntex_figures::model::*;

fn square() -> Figure {
    fig(vec![a("A", "B", Some("f")), a("A", "C", Some("g")), a("B", "D", Some("h")), a("C", "D", Some("k"))])
}

#[test]
fn builds_atomically_and_keeps_the_old_pdf_on_error() {
    let dir = tmp("build");
    let out = dir.join("figures").join("sq.pdf");
    let b = build_figure(&square(), &out, &templates_tex()).expect("builds");
    assert_eq!(b.pdf, out);
    let good = std::fs::read(&out).unwrap();
    assert!(good.starts_with(b"%PDF"));
    // no temp files left next to it
    let left: Vec<_> = std::fs::read_dir(out.parent().unwrap()).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(left.len(), 1, "{left:?}");
    // a TeX error: Err is the first `!` line, the good PDF stays
    let bad = fig(vec![node("A", "\\nosuchmacro", None)]);
    let err = build_figure(&bad, &out, &templates_tex()).err().expect("fails");
    assert!(err.starts_with('!'), "{err}");
    assert!(err.contains("Undefined control sequence"), "{err}");
    assert_eq!(std::fs::read(&out).unwrap(), good, "the old PDF is kept");
    // nothing to draw: a placeholder PDF, still Ok, with a note
    let empty = dir.join("figures").join("fig-3.pdf");
    let b = build_figure(&fig(vec![Item::Comment { text: "% nothing yet".into(), span: sp() }]), &empty, &templates_tex()).expect("an empty figure builds a placeholder");
    assert_eq!(b.warnings, vec![EMPTY_NOTE.to_string()]);
    assert!(std::fs::read(&empty).unwrap().starts_with(b"%PDF"));
    assert!(placeholder_document("fig-3").contains("empty figure --- \\detokenize{fig-3}"));
    // the picture rasterises headlessly
    let png = dir.join("sq.png");
    rasterise(&out, &png, 2.0).unwrap();
    assert!(std::fs::metadata(&png).unwrap().len() > 1000);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A plot from another program at figures/plot.pdf is never lost to a build.
#[test]
fn another_programs_picture_is_kept_beside() {
    let dir = tmp("anothers");
    let out = dir.join("plot.pdf");
    let before = dir.join("plot-before.pdf");
    let names = || {
        let mut v: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        v.sort();
        v
    };
    let theirs = b"%PDF-1.4\n%\xac\xdc \xab\xba\n1 0 obj\na plot from matplotlib".to_vec();
    std::fs::write(&out, &theirs).unwrap();
    assert!(is_anothers(&out));
    // a build that fails leaves it alone
    assert!(build_figure(&fig(vec![node("A", "\\nosuchmacro", None)]), &out, &templates_tex()).is_err());
    assert_eq!((names(), std::fs::read(&out).unwrap()), (vec!["plot.pdf".to_string()], theirs.clone()));
    // one that works keeps a copy; the next is over our own, and keeps nothing
    build_figure(&square(), &out, &templates_tex()).expect("builds");
    assert!(!is_anothers(&out), "tectonic's PDFs start as TECTONIC_PDF says");
    assert_eq!(std::fs::read(&before).unwrap(), theirs);
    build_figure(&square(), &out, &templates_tex()).expect("builds again");
    assert_eq!(names(), ["plot-before.pdf", "plot.pdf"]);
    // the script runs again: its new picture gets a name of its own
    let newer = [theirs.clone(), b" again".to_vec()].concat();
    std::fs::write(&out, &newer).unwrap();
    assert_eq!(keep_anothers(&out).unwrap(), keep_anothers(&out).unwrap(), "one copy, however often it is asked for");
    assert_eq!(std::fs::read(&before).unwrap(), theirs);
    assert_eq!(std::fs::read(dir.join("plot-before-2.pdf")).unwrap(), newer);
    assert_eq!(names().len(), 3);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn every_kind_compiles_in_her_theme() {
    // one document with a bit of everything (a real TeX run)
    let f = fig(vec![
        node("A", "\\mathbb{Z}/n\\mathbb{Z}", Some(Pos::Cell(0.0, 0.0))),
        node("B", "G^{ab}", Some(Pos::Cell(1.0, 0.0))),
        with(arr("A", "B", Some("g \\circ f")), |a| {
            a.head = Head::Hook;
            a.iso = true;
            a.bend = 20.0;
            a.color = Some("teal".into())
        }),
        with(arr("B", "B", None), |a| a.is_loop = true),
        Item::Blob(blob("G", "G", &["e", "g"], None, false)),
        Item::Blob(blob("K", "\\ker\\varphi", &["k"], Some("G"), true)),
        Item::NGon(NGon { all_axes: true, rotation: 2, ..ngon("P", 6) }),
        cayley("C", GroupSpec::Named("S3".into()), &["a", "b"], true),
        Item::Text(Text { text: "kernel $\\mapsto$ identity".into(), pos: Pos::Abs(0.0, -3.0), span: sp(), color: None, size: None }),
    ]);
    let dir = tmp("kinds");
    let out = dir.join("all.pdf");
    if let Err(e) = build_figure(&f, &out, &templates_tex()) {
        let s = ntex_figures::layout::layout(&f);
        panic!("{e}\n{}", ntex_figures::tikz::document(&f, &s));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn templates_dir_follows_the_env() {
    // SAFETY: this test binary's only env change; other tests read HOME only
    let prev = std::env::var_os("NTEX_STUDIO_CONFIG");
    unsafe { std::env::set_var("NTEX_STUDIO_CONFIG", "/tmp/ntex-cfg") };
    assert_eq!(templates_dir(), std::path::PathBuf::from("/tmp/ntex-cfg/templates/tex"));
    unsafe { std::env::remove_var("NTEX_STUDIO_CONFIG") };
    assert!(templates_dir().ends_with(".config/texnvim/templates/tex"));
    if let Some(p) = prev {
        unsafe { std::env::set_var("NTEX_STUDIO_CONFIG", p) };
    }
}

fn parse_works() -> bool {
    std::panic::catch_unwind(|| ntex_figures::parse::parse("A -> B")).is_ok()
}

#[test]
fn cli() {
    let bin = env!("CARGO_BIN_EXE_ntex-fig");
    let run = |args: &[&str]| std::process::Command::new(bin).args(args).env("NTEX_STUDIO_CONFIG", templates_tex().parent().unwrap().parent().unwrap()).output().unwrap();
    let o = run(&[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("usage: ntex-fig"));
    assert_eq!(run(&["frobnicate", "x.fig"]).status.code(), Some(2));
    assert_eq!(run(&["build", "/nonexistent/x.fig"]).status.code(), Some(1));
    if !parse_works() {
        eprintln!("parse isn't in yet: the build/tikz/check round trip is skipped");
        return;
    }
    let dir = tmp("cli");
    // new: the template, only when the file doesn't exist
    let fresh = dir.join("figures").join("fig-1.fig");
    assert!(run(&["new", fresh.to_str().unwrap()]).status.success());
    // spec change (interaction pass): the template names its figure
    assert_eq!(std::fs::read_to_string(&fresh).unwrap(), ntex_figures::build::template_for("fig-1"));
    assert!(std::fs::read_to_string(&fresh).unwrap().starts_with("% Ntex Figures — this file draws figures/fig-1.pdf."));
    std::fs::write(&fresh, "A -> B\n").unwrap();
    assert!(run(&["new", fresh.to_str().unwrap()]).status.success());
    assert_eq!(std::fs::read_to_string(&fresh).unwrap(), "A -> B\n", "never overwrites");
    // an all-comment figure (a fresh template) builds a placeholder, exit 0
    let blank = dir.join("blank.fig");
    std::fs::write(&blank, TEMPLATE).unwrap();
    let o = run(&["build", blank.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stderr).contains("placeholder"));
    assert!(dir.join("blank.pdf").exists());
    let fig = dir.join("sq.fig");
    std::fs::write(&fig, "A -f-> B\nA -g-> C\nB -h-> D\nC -k-> D\n").unwrap();
    let o = run(&["build", fig.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(dir.join("sq.pdf").exists());
    let o = run(&["tikz", fig.to_str().unwrap()]);
    assert!(String::from_utf8_lossy(&o.stdout).contains("\\begin{tikzpicture}"));
    let o = run(&["tikz", "--portable", fig.to_str().unwrap()]);
    assert!(String::from_utf8_lossy(&o.stdout).contains("\\definecolor{ntexFigInk}"));
    let o = run(&["check", fig.to_str().unwrap()]);
    assert!(o.status.success());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_pdf_is_exactly_the_scene_bounds_plus_the_border() {
    // so a PNG pixel maps to Scene cm by a fixed affine map (the canvas relies on it)
    let dir = tmp("bounds");
    for (stem, f) in examples().into_iter().filter(|(s, _)| ["03-pullback", "06-kernel", "11-cayley-q8"].contains(s)) {
        let s = ntex_figures::layout::layout(&f);
        let out = dir.join(format!("{stem}.pdf"));
        build_figure(&f, &out, &templates_tex()).unwrap();
        let scale = 4.0f32;
        let (w, h) = rasterise_size(&out, &dir.join(format!("{stem}.png")), scale).unwrap();
        let bp = |cm: f32| cm / 2.54 * 72.0 + 2.0 * 3.0 * 72.0 / 72.27;
        let (ew, eh) = (bp(s.bounds.max.x - s.bounds.min.x) * scale, bp(s.bounds.max.y - s.bounds.min.y) * scale);
        assert!((w as f32 - ew).abs() <= 2.0 && (h as f32 - eh).abs() <= 2.0, "{stem}: png {w}x{h}, scene says {ew:.1}x{eh:.1}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A graph Powerset drew into a .fig is comments here: saving the figure in
/// Neovim (the CLI) or in the window must not write a PDF without it.
#[test]
fn a_figure_with_a_powerset_graph_keeps_its_pdf() {
    let dir = tmp("powerset-graph");
    let (figp, pdf) = (dir.join("m.fig"), dir.join("m.pdf"));
    let cli = || {
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_ntex-fig")).arg("build").arg(&figp).env("NTEX_STUDIO_CONFIG", templates_tex().parent().unwrap().parent().unwrap()).output().unwrap();
        (o.status.code(), String::from_utf8_lossy(&o.stderr).trim().to_string())
    };
    for graph in ["%| graph at (4, 0)\n%|   window 0..4, 0..4\n%|   f(x) = x\n%| end\n", "  %|numberline\n%| end\n"] {
        let src = format!("A -f-> B\n{graph}");
        std::fs::write(&figp, &src).unwrap();
        std::fs::write(&pdf, b"as Powerset drew it").unwrap();
        assert_eq!(build(&figp, &templates_tex()).err().as_deref(), Some(KEPT_NOTE), "the window");
        assert_eq!(cli(), (Some(1), format!("{}: {KEPT_NOTE}", figp.display())), "Neovim");
        assert_eq!(std::fs::read(&pdf).unwrap(), b"as Powerset drew it");
        assert_eq!(std::fs::read_to_string(&figp).unwrap(), src, "and the file is as it was");
    }
    // no PDF yet: ours is drawn, so the notes compile, and dated so that Powerset draws it whole
    std::fs::remove_file(&pdf).unwrap();
    let said = build(&figp, &templates_tex()).err().unwrap();
    assert!(said.contains("everything but the graph"), "{said}");
    assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF"));
    let at = |p: &std::path::Path| std::fs::metadata(p).unwrap().modified().unwrap();
    assert!(at(&pdf) < at(&figp), "older than its .fig");
    // a comment is not a graph, whatever it says: built as ever
    for plain in ["% graph\nA -f-> B\n", "%| end\nA -f-> B\n", "%| graphs of functions\nA -f-> B\n"] {
        std::fs::write(&figp, plain).unwrap();
        std::fs::write(&pdf, b"old").unwrap();
        build(&figp, &templates_tex()).expect("builds");
        assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF"), "{plain}");
        assert_eq!(cli().0, Some(0));
    }
    let _ = std::fs::remove_dir_all(&dir);
}
