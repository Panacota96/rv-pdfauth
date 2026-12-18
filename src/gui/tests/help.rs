//! The "How to use" panel (R-045): every field the GUI draws has its help in English, Spanish and French, no help
//! entry is orphaned, the registry matches the GUI source, the panel opens and closes with Escape (recorded), and
//! the quick guides' field reference is generated from the same data.
//!
//! Regenerate the guides' blocks after changing the help data:
//! `RAKVOR_BLESS_DOCS=1 cargo test -p rv-pdfauth-gui --test help`.

use eframe::egui;
use rv_pdfauth_gui::app::HashInvApp;
use rv_pdfauth_gui::help::{self, Catalog};
use rv_pdfauth_gui::help_fields::SCREENS;
use std::path::{Path, PathBuf};

const LANGS: &[&str] = &["en", "es", "fr"];
const CATALOG: Catalog = |l| rv_pdfauth_core::i18n::catalog(l).root();

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn frame(app: &mut HashInvApp, ctx: &egui::Context, events: Vec<egui::Event>) -> egui::FullOutput {
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 900.0),
        )),
        focused: true,
        events,
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw, |ui| app.draw(ui));
    // Nothing is rendered: drop the font textures on purpose.
    out.textures_delta.clear();
    out
}

fn text_position(shape: &egui::Shape, label: &str) -> Option<egui::Pos2> {
    match shape {
        egui::Shape::Text(text) if text.galley.text() == label => {
            Some(text.galley.rect.translate(text.pos.to_vec2()).center())
        }
        egui::Shape::Vec(shapes) => shapes.iter().find_map(|s| text_position(s, label)),
        _ => None,
    }
}

#[test]
fn help_data_is_complete_in_every_language_and_nothing_is_orphaned() {
    let problems = help::problems(CATALOG, SCREENS, LANGS);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    const EXTRA: &[help::Screen] = &[help::Screen {
        id: "other",
        fields: &[help::field("no_such_field", "start")],
    }];
    let p = help::problems(CATALOG, EXTRA, LANGS);
    assert!(
        p.iter()
            .any(|l| l.contains("no_such_field.meaning is missing"))
    );
    assert!(p.iter().any(|l| l.contains("help.main is orphaned")));
}

#[test]
fn registry_matches_the_gui_source() {
    let app = std::fs::read_to_string(root().join("src/gui/src/app.rs")).unwrap();
    let problems = help::source_problems(SCREENS, &[&app]);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    let bad = "x.field_tip(r, \"main\", \"nope\")";
    assert!(!help::source_problems(SCREENS, &[&app, bad]).is_empty());
}

#[test]
fn required_fields_are_marked_in_every_language() {
    let required_ids = ["hashes", "out_dir"];
    for lang in LANGS {
        let mut h = help::Help::new(CATALOG, SCREENS);
        h.set_lang(lang);
        for f in SCREENS[0].fields {
            let label = CATALOG(lang)["ui"][f.label].as_str().unwrap();
            let required = required_ids.contains(&f.id);
            assert_eq!(h.required("main", f.id), required, "{lang}.{}", f.id);
            let suffix = if required { help::REQUIRED_MARK } else { "" };
            assert_eq!(h.field_label("main", f.id), format!("{label}{suffix}"));
        }
    }
}

#[test]
fn the_top_bar_button_opens_the_current_screen_and_escape_is_audited() {
    for screen in ["main", "viewer"] {
        let mut a = HashInvApp::with_inputs([PathBuf::from("a.pdf")]);
        if screen == "viewer" {
            viewer(&mut a);
        }
        let ctx = egui::Context::default();
        frame(&mut a, &ctx, vec![]);
        let output = frame(&mut a, &ctx, vec![]);
        assert!(!a.help().is_open());
        let label = CATALOG("en")["help"]["panel"]["open"].as_str().unwrap();
        let pos = output
            .shapes
            .iter()
            .find_map(|shape| text_position(&shape.shape, label))
            .expect("top-bar help button is visible");
        let pointer = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(&mut a, &ctx, vec![egui::Event::PointerMoved(pos)]);
        frame(&mut a, &ctx, vec![pointer(true)]);
        frame(&mut a, &ctx, vec![pointer(false)]);
        assert!(a.help().is_open());
        assert_eq!(a.help().shown_screen(), screen);
        frame(
            &mut a,
            &ctx,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
        );
        assert!(!a.help().is_open());
        let cfg = a.state().to_config().unwrap();
        let events: Vec<_> = cfg
            .preamble
            .iter()
            .filter(|(action, _)| action.starts_with("ui_help_"))
            .collect();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].0, "ui_help_opened");
        assert_eq!(events[1].0, "ui_help_closed");
        for (_, details) in events {
            assert_eq!(details["screen"], screen);
            assert!(details["at_utc"].as_str().is_some_and(|t| t.ends_with('Z')));
        }
    }
}

#[test]
fn switching_help_screens_reaches_the_next_run_log() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("a.bin");
    std::fs::write(&input, b"headless audit fixture").unwrap();
    let mut a = HashInvApp::with_inputs([input]);
    let ctx = egui::Context::default();
    a.help_mut().open("main");
    frame(&mut a, &ctx, vec![]);
    let output = frame(&mut a, &ctx, vec![]);
    let title = CATALOG("en")["help"]["viewer"]["title"].as_str().unwrap();
    let pos = output
        .shapes
        .iter()
        .find_map(|s| text_position(&s.shape, title))
        .unwrap();
    frame(&mut a, &ctx, vec![egui::Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame(
            &mut a,
            &ctx,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            }],
        );
    }
    assert_eq!(a.help().shown_screen(), "viewer");
    a.help_mut().close();
    frame(&mut a, &ctx, vec![]);
    let mut cfg = a.state().to_config().unwrap();
    cfg.tsa_url = None;
    cfg.out_dir = dir.path().join("out");
    let run = rv_pdfauth_core::run(
        &cfg,
        &mut |_| {},
        &std::sync::atomic::AtomicBool::new(false),
    )
    .unwrap();
    let path = run.log_dir.join("audit.jsonl");
    rv_pdfauth_core::audit::verify(&path).unwrap();
    let events: Vec<_> = std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .filter(|row| {
            row["action"]
                .as_str()
                .is_some_and(|k| k.starts_with("ui_help_"))
        })
        .collect();
    assert_eq!(events.len(), 3);
    for (event, (name, screen)) in events.iter().zip([
        ("ui_help_opened", "main"),
        ("ui_help_screen_selected", "viewer"),
        ("ui_help_closed", "viewer"),
    ]) {
        assert_eq!(event["action"], name);
        assert_eq!(event["details"]["screen"], screen);
    }
}

fn viewer(a: &mut HashInvApp) {
    use rv_pdfauth_gui::state::{RevView, ViewItem};
    let v = &mut a.state_mut().viewer;
    v.items.push(ViewItem {
        name: "test.pdf".into(),
        revisions: vec![
            RevView {
                index: 1,
                ..Default::default()
            },
            RevView {
                index: 2,
                ..Default::default()
            },
        ],
        ..Default::default()
    });
    v.open_item(0);
}

#[test]
fn registry_matches_drawn_widgets_including_conditional_actions() {
    use rv_pdfauth_gui::state::{EvidenceLink, Outcome, Phase, ResultRow};
    let mut a = HashInvApp::with_inputs([PathBuf::from("a.pdf")]);
    let ctx = egui::Context::default();
    frame(&mut a, &ctx, vec![]);
    a.state_mut().set_case_dir("case");
    a.state_mut().phase = Phase::Running;
    frame(&mut a, &ctx, vec![]);
    let s = a.state_mut();
    s.phase = Phase::Finished;
    s.outcome = Some(Outcome::default());
    s.intake_report_dir = Some("reports".into());
    s.evidence.push(EvidenceLink {
        index: 1,
        path: "a.pdf".into(),
        evidence_id: Some("E0001".into()),
        status: "verified".into(),
    });
    s.warnings.push("warning".into());
    s.results.push(ResultRow {
        index: 1,
        name: "a.pdf".into(),
        status: "ok".into(),
        findings: 0,
        top: None,
        revisions: 2,
        evidence_id: None,
        viewer_item: Some(0),
    });
    frame(&mut a, &ctx, vec![]);
    viewer(&mut a);
    // A one-pixel page on each side, with the renderer's margins, title strip and gutter.
    let tmp = tempfile::tempdir().unwrap();
    let file = std::fs::File::create(tmp.path().join("diff.png")).unwrap();
    let mut enc = png::Encoder::new(file, 42, 69);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .unwrap()
        .write_image_data(&[255; 42 * 69 * 4])
        .unwrap();
    let item = &mut a.state_mut().viewer.items[0];
    item.dir = tmp.path().to_path_buf();
    item.pairs.push(rv_pdfauth_gui::state::PairView {
        from: 1,
        to: 2,
        status: "done".into(),
        pages: vec![rv_pdfauth_gui::state::PageView {
            page: 1,
            width: 1,
            height: 1,
            changed: true,
            png: Some("diff.png".into()),
            ..Default::default()
        }],
        ..Default::default()
    });
    frame(&mut a, &ctx, vec![]);
    let mut expected = vec![];
    for screen in SCREENS {
        for f in screen.fields {
            if !cfg!(windows)
                && (f.id.starts_with("browse_") || matches!(f.id, "add_files" | "add_folder"))
            {
                continue;
            }
            expected.push((screen.id.to_owned(), f.id.to_owned()));
        }
    }
    expected.sort();
    let mut drawn = a.help().drawn();
    drawn.sort();
    assert_eq!(drawn, expected);
}

fn guide_path(lang: &str) -> PathBuf {
    match lang {
        "en" => root().join("docs/quick-guide.md"),
        l => root().join(format!("docs/quick-guide.{l}.md")),
    }
}

#[test]
fn quick_guides_field_reference_is_generated_from_the_help_data() {
    let bless = std::env::var_os("RAKVOR_BLESS_DOCS").is_some();
    for lang in LANGS {
        let p = guide_path(lang);
        // A Windows checkout may hold CRLF copies: compare the text, not the line endings.
        let doc = std::fs::read_to_string(&p).unwrap().replace("\r\n", "\n");
        let block = help::markdown(CATALOG, SCREENS, lang);
        let want = help::replace_block(&doc, &block).unwrap_or_else(|| {
            panic!(
                "{}: no {} ... {} block",
                p.display(),
                help::BEGIN,
                help::END
            )
        });
        if bless {
            std::fs::write(&p, &want).unwrap();
        } else {
            assert!(
                doc == want,
                "{} is out of date: run RAKVOR_BLESS_DOCS=1 cargo test -p rv-pdfauth-gui --test help",
                p.display()
            );
        }
    }
}

/// The panel's own controls are drawn in help.rs (not scanned by the docs test): the guides name them.
#[test]
fn quick_guides_name_the_help_button_and_close() {
    for lang in LANGS {
        let doc = std::fs::read_to_string(guide_path(lang)).unwrap();
        for k in ["open", "close", "guide_open"] {
            let label = CATALOG(lang)["help"]["panel"][k].as_str().unwrap();
            assert!(
                doc.contains(&format!("**{label}**")),
                "{lang} quick guide lacks **{label}**"
            );
        }
    }
}
