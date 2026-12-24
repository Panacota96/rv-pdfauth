//! The window. Drawing only: rules live in `state.rs`, work lives in the core (on a worker thread).
//! Rakvor dark theme; interface language EN/ES/FR switchable at any time (texts from i18n "ui").

use crate::state::{GuiState, OptionChange, Phase, Viewer, decode_png, verify_digest};
use eframe::egui;
use rv_pdfauth_core::analyzer::Severity;
use rv_pdfauth_core::{Event, HashAlgo, RunConfig, RunSummary, TOOL_VERSION};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

// Rakvor palette
const NIGHT: egui::Color32 = egui::Color32::from_rgb(0x0D, 0x11, 0x17);
const NIGHT2: egui::Color32 = egui::Color32::from_rgb(0x1A, 0x1F, 0x26);
const BLUE: egui::Color32 = egui::Color32::from_rgb(0x2A, 0x5C, 0xFF);
const VIOLET: egui::Color32 = egui::Color32::from_rgb(0x6B, 0x00, 0xFF);
const CYAN: egui::Color32 = egui::Color32::from_rgb(0x00, 0xE5, 0xFF);
const MIST: egui::Color32 = egui::Color32::from_rgb(0xE6, 0xE6, 0xE6);
const UI_LANGS: [(&str, &str); 3] = [("en", "English"), ("es", "Español"), ("fr", "Français")];
const RED: egui::Color32 = egui::Color32::from_rgb(0xFF, 0x6B, 0x6B);
const AMBER: egui::Color32 = egui::Color32::from_rgb(0xFF, 0xB0, 0x40);
const YELLOW: egui::Color32 = egui::Color32::from_rgb(0xF2, 0xD3, 0x5B);
const GREEN: egui::Color32 = egui::Color32::from_rgb(0x4C, 0xD0, 0x8A);
const GREY: egui::Color32 = egui::Color32::from_rgb(0x9A, 0xA4, 0xB2);
// Preset values for the numeric options (one click = one audited change; the current value is always listed).
const DPI_PRESETS: [u32; 6] = [72, 96, 110, 150, 200, 300];
const PAGE_PRESETS: [u32; 6] = [10, 25, 50, 100, 250, 500];
const TIMEOUT_PRESETS: [u64; 5] = [60, 120, 300, 600, 1800];
const MEMORY_PRESETS: [u64; 5] = [1024, 2048, 4096, 8192, 16384];

fn severity_color(s: Severity) -> egui::Color32 {
    match s {
        Severity::High => RED,
        Severity::Medium => AMBER,
        Severity::Low => YELLOW,
        Severity::Info => GREY,
    }
}

fn status_color(s: &str) -> egui::Color32 {
    match s {
        "problem" => RED,
        "attention" => AMBER,
        _ => GREEN,
    }
}

/// Zoom by a factor at an anchor (panel px), for a panel size and an image size.
type ZoomRequest = (f32, [f32; 2], [f32; 2], [f32; 2]);
/// One picture panel: screen rect, origin and size of its region in the PNG, caption, draw box overlay.
type Panel = (egui::Rect, [f32; 2], [f32; 2], String, bool);

enum Msg {
    Event(Event),
    Done(Result<RunSummary, String>),
}

/// The diff picture currently on screen (decoded once per selection).
struct ViewerTexture {
    path: PathBuf,
    handle: Option<egui::TextureHandle>,
    size: [u32; 2],
    /// Some(true) = matches the digest recorded in the audit log.
    digest_ok: Option<bool>,
    error: Option<String>,
}

pub struct HashInvApp {
    state: GuiState,
    help: crate::help::Help,
    rx: Option<Receiver<Msg>>,
    /// `RunFinished`, held back until the worker's result arrives: the window stays locked until then.
    final_event: Option<Event>,
    /// The thread of the last run. The process must not end before it: the core would leave the audit log open.
    worker: Option<JoinHandle<()>>,
    cancel: Arc<AtomicBool>,
    /// The user closed the window during a run: it goes away once the result has arrived.
    closing: bool,
    /// The core reported an error of the run itself (not of an item): it is in no report, only in the window.
    run_error: bool,
    started: Option<Instant>,
    notice: Option<String>,
    themed: bool,
    texture: Option<ViewerTexture>,
    /// Case folder being typed; applied (and audited) when the field loses focus.
    case_entry: String,
}

/// A ComboBox of preset numbers that also lists the current value; returns the picked one.
fn preset_combo<T: Copy + PartialEq + Ord + std::fmt::Display>(
    ui: &mut egui::Ui,
    id: &str,
    current: T,
    presets: &[T],
) -> (egui::Response, Option<T>) {
    let mut values: Vec<T> = presets.to_vec();
    if !values.contains(&current) {
        values.push(current);
        values.sort();
    }
    let mut picked = None;
    let r = egui::ComboBox::from_id_salt(id)
        .selected_text(current.to_string())
        .width(70.0)
        .show_ui(ui, |ui| {
            for v in values {
                if ui.selectable_label(v == current, v.to_string()).clicked() && v != current {
                    picked = Some(v);
                }
            }
        });
    (r.response, picked)
}

/// Applies the Rakvor dark theme.
pub fn apply_theme(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = NIGHT;
    v.window_fill = NIGHT2;
    v.extreme_bg_color = NIGHT2; // text fields
    v.widgets.inactive.bg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(0x2B, 0x32, 0x40));
    v.widgets.noninteractive.bg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(0x2B, 0x32, 0x40));
    v.faint_bg_color = NIGHT2;
    v.override_text_color = Some(MIST);
    v.selection.bg_fill = BLUE;
    v.hyperlink_color = CYAN;
    v.widgets.inactive.bg_fill = NIGHT2;
    v.widgets.inactive.weak_bg_fill = NIGHT2;
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, CYAN);
    v.widgets.active.bg_fill = BLUE;
    ctx.set_visuals(v);
}

impl HashInvApp {
    pub fn new() -> Self {
        HashInvApp {
            state: GuiState::default(),
            help: crate::help::Help::new(
                |l| rv_pdfauth_core::i18n::catalog(l).root(),
                crate::help_fields::SCREENS,
            ),
            rx: None,
            final_event: None,
            worker: None,
            cancel: Arc::new(AtomicBool::new(false)),
            closing: false,
            run_error: false,
            started: None,
            notice: None,
            themed: false,
            texture: None,
            case_entry: String::new(),
        }
    }

    /// Starts with evidence already selected (paths given to the executable).
    pub fn with_inputs(paths: impl IntoIterator<Item = PathBuf>) -> Self {
        let mut app = Self::new();
        for p in paths {
            app.state.add_input(p);
        }
        app
    }

    /// Starts from the executable's arguments: input paths plus `--case-dir DIR` (RV Hub).
    pub fn from_launch(args: crate::launch::LaunchArgs) -> Self {
        let mut app = Self::with_inputs(args.inputs);
        if let Some(dir) = args.case_dir {
            app.state.set_case_dir_from_launcher(&dir);
            app.case_entry = dir.display().to_string();
        }
        for n in &args.notes {
            app.state.note_launch_problem(n);
        }
        if !args.notes.is_empty() {
            app.notice = Some(args.notes.join("\n"));
        }
        app
    }

    /// Applies the case folder field. A notice about the previous case goes with it.
    fn change_case(&mut self) {
        let before = self.state.case_dir.clone();
        self.state.set_case_dir(&self.case_entry.clone());
        if self.state.case_dir != before {
            self.notice = None;
        }
    }

    fn start(&mut self, ctx: &egui::Context) {
        self.change_case();
        let cfg: RunConfig = match self.state.to_config() {
            Ok(c) => c,
            Err(e) => {
                self.notice = Some(e);
                return;
            }
        };
        self.notice = None;
        self.state.start();
        self.cancel.store(false, Ordering::SeqCst);
        self.run_error = false;
        self.started = Some(Instant::now());
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let cancel = self.cancel.clone();
        let repaint = ctx.clone();
        self.worker = Some(std::thread::spawn(move || {
            let tx2 = tx.clone();
            let r2 = repaint.clone();
            let mut sink = move |e: &Event| {
                let _ = tx2.send(Msg::Event(e.clone()));
                r2.request_repaint();
            };
            let result = rv_pdfauth_core::run(&cfg, &mut sink, &cancel);
            let _ = tx.send(Msg::Done(result));
            repaint.request_repaint();
        }));
    }

    /// Closing the window during a run cancels it, and the window stays until the result has arrived, so the core
    /// ends the audit log. That can take a while (partial reports, a timestamp request of up to 15 s, the case
    /// lock), so the window keeps drawing instead of blocking. A failure is shown instead of closing; the next close
    /// goes through.
    fn handle_close(&mut self, ctx: &egui::Context) {
        if self.rx.is_some() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.cancel.store(true, Ordering::SeqCst);
            self.closing = true;
            self.notice = Some(self.state.tr("closing"));
        }
        if !self.closing {
            return;
        }
        self.drain();
        if self.rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        self.closing = false;
        self.notice = None;
        if self.run_error || matches!(self.state.phase, Phase::Failed(_)) {
            // It may have been closed from the taskbar while minimized.
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn drain(&mut self) {
        let Some(rx) = &self.rx else { return };
        let mut finished = false;
        loop {
            let m = match rx.try_recv() {
                Ok(m) => m,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    if let Some(e) = self.final_event.take() {
                        self.state.apply(&e);
                    }
                    if !finished {
                        self.state.fail(self.state.tr("worker_interrupted"));
                        finished = true;
                    }
                    break;
                }
            };
            if matches!(m, Msg::Done(_))
                && let Some(e) = self.final_event.take()
            {
                self.state.apply(&e);
            }
            match m {
                Msg::Event(e @ Event::RunFinished { .. }) => self.final_event = Some(e),
                Msg::Event(e) => {
                    self.run_error |= matches!(&e, Event::Error { path: None, .. });
                    if let Event::Timestamp { status, reason, .. } = &e
                        && status != "ok"
                    {
                        self.state
                            .warnings
                            .push(format!("timestamp: {}", reason.as_deref().unwrap_or("-")));
                    }
                    self.state.apply(&e)
                }
                Msg::Done(Ok(summary)) => {
                    self.state.load_results(&summary);
                    self.texture = None;
                    finished = true;
                }
                Msg::Done(Err(e)) => {
                    self.state.fail(e);
                    finished = true;
                }
            }
        }
        if finished {
            self.rx = None;
            self.started = None;
            // Files can be dropped again: the refusal no longer applies.
            if self.notice.as_ref().is_some_and(|n| {
                ["en", "es", "fr"]
                    .iter()
                    .any(|l| *n == rv_pdfauth_core::i18n::catalog(l).ui("drop_ignored_running"))
            }) {
                self.notice = None;
            }
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        self.brand_header(ui);
        Self::update_banner(ui, &self.state.ui_lang);
    }

    /// The start-up release check (rv_pdfauth_core::update): a line with the release page when a newer release is
    /// published; nothing while it runs, when it is turned off or when it could not be made.
    fn update_banner(ui: &mut egui::Ui, lang: &str) {
        use rv_pdfauth_core::update;
        match update::gui_check() {
            Some(None) => ui
                .ctx()
                .request_repaint_after(std::time::Duration::from_millis(500)),
            Some(Some(c)) => {
                if let (Some(text), update::Check::Available { url, .. }) =
                    (update::banner(&c, "RV PDFAuth", lang), &c)
                {
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(egui::Color32::from_rgb(0xF5, 0xB0, 0x41), text);
                        ui.hyperlink_to(url.as_str(), url.as_str());
                    });
                }
            }
            None => {}
        }
    }

    fn brand_header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(38.0, 38.0), egui::Sense::hover());
            ui.painter().rect(
                rect,
                8.0,
                NIGHT2,
                egui::Stroke::new(2.0, BLUE),
                egui::StrokeKind::Inside,
            );
            ui.painter().text(
                rect.center() - egui::vec2(0.0, 3.0),
                egui::Align2::CENTER_CENTER,
                "RV",
                egui::FontId::proportional(16.0),
                MIST,
            );
            ui.painter().line_segment(
                [
                    rect.center() + egui::vec2(-8.0, 10.0),
                    rect.center() + egui::vec2(8.0, 10.0),
                ],
                egui::Stroke::new(2.0, CYAN),
            );
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("R A K V O R").strong().size(16.0));
                let desc =
                    rv_pdfauth_core::i18n::catalog(&self.state.ui_lang).brand()["descriptor"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string();
                ui.label(egui::RichText::new(desc).color(CYAN).size(10.0));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let viewer = self.state.viewer.open;
                self.help
                    .how_to_use(ui, if viewer { "viewer" } else { "main" });
                let current = UI_LANGS
                    .iter()
                    .find(|(k, _)| *k == self.state.ui_lang)
                    .map(|(_, v)| *v)
                    .unwrap_or("English");
                let mut chosen = None;
                let r = egui::ComboBox::from_id_salt("ui-lang")
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        for (k, v) in UI_LANGS {
                            if ui.selectable_label(self.state.ui_lang == k, v).clicked() {
                                chosen = Some(k);
                            }
                        }
                    });
                if viewer {
                    self.help.field_tip(r.response, "viewer", "ui_lang");
                } else {
                    self.help.field_tip(r.response, "main", "ui_lang");
                }
                if let Some(k) = chosen {
                    self.state.set_ui_lang(k);
                }
                ui.label(if viewer {
                    self.help.field_label("viewer", "ui_lang")
                } else {
                    self.help.field_label("main", "ui_lang")
                });
                ui.weak(format!("v{}", TOOL_VERSION));
            });
        });
        ui.weak(self.state.tr("audit_note"));
        let (r, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 3.0), egui::Sense::hover());
        let third = r.width() / 3.0;
        for (i, c) in [BLUE, VIOLET, CYAN].iter().enumerate() {
            ui.painter().rect_filled(
                egui::Rect::from_min_size(
                    r.min + egui::vec2(third * i as f32, 0.0),
                    egui::vec2(third, 3.0),
                ),
                0.0,
                *c,
            );
        }
    }

    fn section_title(ui: &mut egui::Ui, text: String) -> egui::Response {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(text).color(CYAN).strong().size(15.0))
    }

    fn evidence_section(&mut self, ui: &mut egui::Ui, enabled: bool) {
        Self::section_title(ui, self.state.tr("evidence"));
        ui.label(self.state.tr("evidence_help"));
        ui.add_enabled_ui(enabled, |ui| {
            ui.horizontal(|ui| {
                #[cfg(windows)]
                {
                    if self
                        .help
                        .field_tip(ui.button(self.state.tr("add_files")), "main", "add_files")
                        .clicked()
                        && let Some(files) = rfd::FileDialog::new().pick_files()
                    {
                        for f in files {
                            self.state.add_input(f);
                        }
                    }
                    if self
                        .help
                        .field_tip(ui.button(self.state.tr("add_folder")), "main", "add_folder")
                        .clicked()
                        && let Some(d) = rfd::FileDialog::new().pick_folder()
                    {
                        self.state.add_input(d);
                    }
                }
                let hint = self.help.field_label("main", "path_hint");
                let entry = ui.add(
                    egui::TextEdit::singleline(&mut self.state.path_entry)
                        .hint_text(hint)
                        .desired_width(320.0),
                );
                let entry = self.help.field_tip(entry, "main", "path_hint");
                let enter = entry.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if self
                    .help
                    .field_tip(ui.button(self.state.tr("add_path")), "main", "add_path")
                    .clicked()
                    || enter
                {
                    self.state.add_typed_path();
                }
            });
            let dropped: Vec<PathBuf> = ui.ctx().input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .map(|f| f.path().to_path_buf())
                    .filter(|p| !p.as_os_str().is_empty())
                    .collect()
            });
            for p in dropped {
                if !self.state.add_input(p) {
                    self.notice = Some(self.state.tr("drop_ignored_running"));
                    break;
                }
            }
            let mut remove = None;
            egui::ScrollArea::vertical()
                .max_height(100.0)
                .id_salt("inputs")
                .show(ui, |ui| {
                    if self.state.inputs.is_empty() {
                        ui.weak(self.state.tr("no_evidence"));
                    }
                    for (i, p) in self.state.inputs.iter().enumerate() {
                        ui.horizontal(|ui| {
                            if self
                                .help
                                .field_tip(ui.small_button("x"), "main", "remove_input")
                                .clicked()
                            {
                                remove = Some(i);
                            }
                            ui.monospace(p.display().to_string());
                        });
                    }
                });
            if let Some(i) = remove {
                self.state.remove_input(i);
            }
            let mut rec = self.state.recursive;
            if self
                .help
                .field_tip(
                    ui.checkbox(&mut rec, self.state.tr("subfolders")),
                    "main",
                    "subfolders",
                )
                .changed()
            {
                self.state.set_recursive(rec);
            }
            ui.horizontal(|ui| {
                ui.label(self.help.field_label("main", "case_dir"));
                let hint = self.state.tr("case_dir_hint");
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.case_entry)
                        .hint_text(hint)
                        .desired_width(320.0),
                );
                let r = self.help.field_tip(r, "main", "case_dir");
                if r.lost_focus() {
                    self.change_case();
                }
                #[cfg(windows)]
                if self
                    .help
                    .field_tip(ui.button(self.state.tr("browse")), "main", "browse_case")
                    .clicked()
                    && let Some(d) = rfd::FileDialog::new().pick_folder()
                {
                    self.case_entry = d.display().to_string();
                    self.change_case();
                }
            });
            if self.state.out_locked() {
                ui.horizontal_wrapped(|ui| {
                    let mut on = self.state.intake_hashinv;
                    if self
                        .help
                        .field_tip(
                            ui.checkbox(&mut on, self.state.tr("intake_hashinv")),
                            "main",
                            "intake_hashinv",
                        )
                        .changed()
                    {
                        self.state.set_intake_hashinv(on);
                    }
                    match &self.state.hashinv {
                        Some(Ok(t)) if self.state.intake_hashinv => {
                            ui.colored_label(
                                egui::Color32::from_rgb(0x4C, 0xD9, 0x7B),
                                format!("rv-hashinv {}", t.version),
                            )
                            .on_hover_text(format!(
                                "{}\nSHA-256 {}",
                                t.path.display(),
                                t.sha256
                            ));
                        }
                        Some(Err(e)) if self.state.intake_hashinv => {
                            ui.colored_label(
                                egui::Color32::from_rgb(0xFF, 0x6B, 0x6B),
                                self.state.tr("intake_not_found"),
                            )
                            .on_hover_text(e.as_str());
                        }
                        _ => {
                            ui.weak(self.state.tr("intake_hint"));
                        }
                    }
                });
            }
        });
    }

    fn hashing_section(&mut self, ui: &mut egui::Ui, enabled: bool) {
        let r = Self::section_title(ui, self.help.field_label("main", "hashes"));
        self.help.field_tip(r, "main", "hashes");
        ui.add_enabled_ui(enabled, |ui| {
            ui.horizontal_wrapped(|ui| {
                for a in HashAlgo::ALL {
                    let mut on = self.state.selected.contains(&a);
                    let tip = if self.state.can_toggle(a) {
                        String::new()
                    } else if on {
                        self.state.tr("hash_tip_one")
                    } else {
                        self.state.tr("hash_tip_two")
                    };
                    let r = ui.add_enabled(
                        self.state.can_toggle(a),
                        egui::Checkbox::new(&mut on, a.name()),
                    );
                    let r = if tip.is_empty() {
                        r
                    } else {
                        r.on_disabled_hover_text(tip)
                    };
                    let r = match a {
                        HashAlgo::Md5 => self.help.field_tip(r, "main", "md5"),
                        HashAlgo::Sha1 => self.help.field_tip(r, "main", "sha1"),
                        HashAlgo::Sha256 => self.help.field_tip(r, "main", "sha256"),
                        HashAlgo::Sha512 => self.help.field_tip(r, "main", "sha512"),
                        HashAlgo::Sha3_256 => self.help.field_tip(r, "main", "sha3_256"),
                        HashAlgo::Blake3 => self.help.field_tip(r, "main", "blake3"),
                    };
                    if r.changed()
                        && let Err(e) = self.state.toggle_algo(a)
                    {
                        self.notice = Some(e);
                    }
                }
            });
        });
    }

    fn options_section(&mut self, ui: &mut egui::Ui, enabled: bool) {
        Self::section_title(ui, self.state.tr("options"));
        let o = self.state.options.clone();
        let mut fp_entry = self.state.fp_db_entry.clone();
        let tr = |k: &str| self.state.tr(k);
        let mut changes: Vec<OptionChange> = vec![];
        ui.add_enabled_ui(enabled, |ui| {
            egui::Grid::new("options-grid")
                .num_columns(2)
                .spacing([24.0, 6.0])
                .show(ui, |ui| {
                    let mut v = o.extract_revisions;
                    if self
                        .help
                        .field_tip(
                            ui.checkbox(&mut v, tr("opt_revisions")),
                            "main",
                            "opt_revisions",
                        )
                        .changed()
                    {
                        changes.push(OptionChange::ExtractRevisions(v));
                    }
                    let mut v = o.objects_dump;
                    if self
                        .help
                        .field_tip(
                            ui.checkbox(&mut v, tr("opt_objects")),
                            "main",
                            "opt_objects",
                        )
                        .changed()
                    {
                        changes.push(OptionChange::ObjectsDump(v));
                    }
                    ui.end_row();

                    ui.horizontal(|ui| {
                        let mut v = o.visual_diff;
                        if self
                            .help
                            .field_tip(ui.checkbox(&mut v, tr("opt_visual")), "main", "opt_visual")
                            .changed()
                        {
                            changes.push(OptionChange::VisualDiff(v));
                        }
                        ui.add_enabled_ui(o.visual_diff, |ui| {
                            ui.label(self.help.field_label("main", "opt_dpi"));
                            let (r, picked) = preset_combo(ui, "opt-dpi", o.dpi, &DPI_PRESETS);
                            self.help.field_tip(r, "main", "opt_dpi");
                            if let Some(d) = picked {
                                changes.push(OptionChange::Dpi(d));
                            }
                            ui.label(self.help.field_label("main", "opt_max_pages"));
                            let (r, picked) =
                                preset_combo(ui, "opt-pages", o.max_pages, &PAGE_PRESETS);
                            self.help.field_tip(r, "main", "opt_max_pages");
                            if let Some(p) = picked {
                                changes.push(OptionChange::MaxPages(p));
                            }
                        });
                    });
                    let mut v = o.extract_embedded;
                    if self
                        .help
                        .field_tip(
                            ui.checkbox(&mut v, tr("opt_embedded")),
                            "main",
                            "opt_embedded",
                        )
                        .changed()
                    {
                        changes.push(OptionChange::ExtractEmbedded(v));
                    }
                    ui.end_row();

                    ui.horizontal(|ui| {
                        ui.label(tr("opt_worker"));
                        ui.label(self.help.field_label("main", "opt_timeout"));
                        let (r, picked) =
                            preset_combo(ui, "opt-timeout", o.worker_timeout_s, &TIMEOUT_PRESETS);
                        self.help.field_tip(r, "main", "opt_timeout");
                        if let Some(t) = picked {
                            changes.push(OptionChange::WorkerTimeout(t));
                        }
                        ui.label(self.help.field_label("main", "opt_memory"));
                        let (r, picked) =
                            preset_combo(ui, "opt-memory", o.worker_memory_mb, &MEMORY_PRESETS);
                        self.help.field_tip(r, "main", "opt_memory");
                        if let Some(m) = picked {
                            changes.push(OptionChange::WorkerMemory(m));
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(tr("opt_item_reports"));
                        if self
                            .help
                            .field_tip(
                                ui.radio(!o.item_reports_flagged_only, tr("opt_reports_all")),
                                "main",
                                "opt_reports_all",
                            )
                            .clicked()
                        {
                            changes.push(OptionChange::ItemReportsFlaggedOnly(false));
                        }
                        if self
                            .help
                            .field_tip(
                                ui.radio(o.item_reports_flagged_only, tr("opt_reports_flagged")),
                                "main",
                                "opt_reports_flagged",
                            )
                            .clicked()
                        {
                            changes.push(OptionChange::ItemReportsFlaggedOnly(true));
                        }
                    });
                    ui.end_row();
                });
            ui.horizontal(|ui| {
                ui.label(self.help.field_label("main", "opt_fp_db"));
                let r = ui.add(
                    egui::TextEdit::singleline(&mut fp_entry)
                        .hint_text(tr("opt_fp_hint"))
                        .desired_width(360.0),
                );
                let r = self.help.field_tip(r, "main", "opt_fp_db");
                if r.lost_focus() {
                    changes.push(OptionChange::FingerprintsDb(fp_entry.clone()));
                }
                #[cfg(windows)]
                if self
                    .help
                    .field_tip(ui.button(tr("browse")), "main", "browse_fp")
                    .clicked()
                    && let Some(f) = rfd::FileDialog::new()
                        .add_filter("JSON", &["json"])
                        .pick_file()
                {
                    changes.push(OptionChange::FingerprintsDb(f.display().to_string()));
                }
            });
        });
        self.state.fp_db_entry = fp_entry;
        for c in changes {
            self.state.set_option(c);
        }
    }

    fn results_table(&mut self, ui: &mut egui::Ui) {
        if self.state.results.is_empty() {
            return;
        }
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(self.state.tr("results"))
                .color(CYAN)
                .strong(),
        );
        let mut open = None;
        egui::ScrollArea::vertical()
            .id_salt("results")
            .max_height(220.0)
            .show(ui, |ui| {
                egui::Grid::new("results-grid")
                    .num_columns(6)
                    .striped(true)
                    .spacing([16.0, 4.0])
                    .show(ui, |ui| {
                        ui.strong("#");
                        ui.strong(self.state.tr("col_file"));
                        ui.strong(self.state.tr("col_status"));
                        ui.strong(self.state.tr("col_findings"));
                        ui.strong(self.state.tr("col_revisions"));
                        ui.label("");
                        ui.end_row();
                        for (i, r) in self.state.results.iter().enumerate() {
                            ui.monospace(r.index.to_string());
                            match &r.evidence_id {
                                // Case folder: the registry id next to the file name.
                                Some(id) => ui.label(format!("{}  {}", id, r.name)),
                                None => ui.label(&r.name),
                            };
                            ui.colored_label(
                                status_color(&r.status),
                                self.state.tr(&format!("status_{}", r.status)),
                            );
                            let txt = match r.top {
                                Some(s) => {
                                    format!("{} ({})", r.findings, self.state.severity_name(s))
                                }
                                None => r.findings.to_string(),
                            };
                            ui.colored_label(r.top.map_or(MIST, severity_color), txt);
                            ui.label(r.revisions.to_string());
                            if self
                                .help
                                .field_tip(
                                    ui.add_enabled(
                                        r.viewer_item.is_some(),
                                        egui::Button::new(self.state.tr("review")),
                                    ),
                                    "main",
                                    "review",
                                )
                                .clicked()
                            {
                                open = Some(i);
                            }
                            ui.end_row();
                        }
                    });
            });
        if let Some(i) = open {
            self.state.open_viewer(i);
        }
    }

    /// Loads (once per selection) the diff PNG of the viewer's page and checks it against the audit log.
    fn sync_texture(&mut self, ctx: &egui::Context) {
        let Some(path) = self.state.viewer.png_path() else {
            self.texture = None;
            return;
        };
        if self.texture.as_ref().is_some_and(|t| t.path == path) {
            return;
        }
        let digest = self.state.viewer.png_digest();
        let mut t = ViewerTexture {
            path: path.clone(),
            handle: None,
            size: [0, 0],
            digest_ok: None,
            error: None,
        };
        match std::fs::read(&path) {
            Ok(bytes) => {
                t.digest_ok = digest.as_ref().and_then(|d| verify_digest(&bytes, d));
                match decode_png(&bytes) {
                    Ok((w, h, rgba)) => {
                        let img = egui::ColorImage::from_rgba_unmultiplied(
                            [w as usize, h as usize],
                            &rgba,
                        );
                        t.handle = Some(ctx.load_texture(
                            path.display().to_string(),
                            img,
                            egui::TextureOptions::LINEAR,
                        ));
                        t.size = [w, h];
                    }
                    Err(e) => t.error = Some(e),
                }
            }
            Err(e) => t.error = Some(e.to_string()),
        }
        self.texture = Some(t);
    }

    fn viewer_ui(&mut self, ui: &mut egui::Ui) {
        self.sync_texture(ui.ctx());
        let tr = |k: &str| self.state.tr(k);
        // Title + selectors.
        let mut back = false;
        let (mut sel_item, mut sel_pair, mut sel_page) = (None, None, None);
        let mut zoom_factor: Option<f32> = None;
        let mut fit = false;
        let header = self.state.viewer_header();
        let v = &self.state.viewer;
        let Some(item) = v.current_item().cloned() else {
            self.state.viewer.close();
            return;
        };
        let (title, case_check) = header.unwrap_or_default();
        ui.horizontal(|ui| {
            if self
                .help
                .field_tip(ui.button(tr("back")), "viewer", "back")
                .clicked()
            {
                back = true;
            }
            ui.label(
                egui::RichText::new(format!("{} \u{00B7} {}", tr("viewer_title"), title))
                    .color(CYAN)
                    .strong()
                    .size(15.0),
            );
            // Case folder: the result of the registry check for this item (red when it differs).
            if let Some(check) = case_check {
                let color = match item.case_status.as_deref() {
                    Some("verified") => GREEN,
                    Some("mismatch") => RED,
                    _ => AMBER,
                };
                ui.colored_label(color, check);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(self.help.field_label("viewer", "item"));
            let r = egui::ComboBox::from_id_salt("viewer-item")
                .selected_text(&item.name)
                .show_ui(ui, |ui| {
                    for (i, it) in v.items.iter().enumerate() {
                        if ui.selectable_label(i == v.item, &it.name).clicked() {
                            sel_item = Some(i);
                        }
                    }
                });
            self.help.field_tip(r.response, "viewer", "item");
            ui.label(self.help.field_label("viewer", "pair"));
            let pair_label = |p: &crate::state::PairView| {
                format!(
                    "{} {} vs {} \u{00B7} {}",
                    tr("rev"),
                    p.from,
                    p.to,
                    if p.has_changes() {
                        tr("changed")
                    } else {
                        tr("unchanged")
                    }
                )
            };
            let r = egui::ComboBox::from_id_salt("viewer-pair")
                .selected_text(v.current_pair().map(&pair_label).unwrap_or_default())
                .show_ui(ui, |ui| {
                    for (i, p) in item.pairs.iter().enumerate() {
                        if ui.selectable_label(i == v.pair, pair_label(p)).clicked() {
                            sel_pair = Some(i);
                        }
                    }
                });
            self.help.field_tip(r.response, "viewer", "pair");
            ui.label(self.help.field_label("viewer", "page"));
            let page_label = |p: &crate::state::PageView| {
                if p.changed {
                    format!(
                        "{} \u{00B7} {} {}",
                        p.page,
                        tr("changed"),
                        p.changed_percent()
                    )
                } else {
                    p.page.to_string()
                }
            };
            let r = egui::ComboBox::from_id_salt("viewer-page")
                .selected_text(
                    v.current_page()
                        .map(&page_label)
                        .unwrap_or("\u{2014}".into()),
                )
                .show_ui(ui, |ui| {
                    if let Some(pr) = v.current_pair() {
                        for (i, p) in pr.pages.iter().enumerate() {
                            if ui.selectable_label(i == v.page, page_label(p)).clicked() {
                                sel_page = Some(i);
                            }
                        }
                    }
                });
            self.help.field_tip(r.response, "viewer", "page");
            ui.separator();
            ui.label(tr("zoom"));
            if self
                .help
                .field_tip(ui.button(" - "), "viewer", "zoom_out")
                .clicked()
            {
                zoom_factor = Some(1.0 / crate::state::ZOOM_STEP);
            }
            ui.monospace(format!("{:>4.0}%", v.zoom * 100.0));
            if self
                .help
                .field_tip(ui.button(" + "), "viewer", "zoom_in")
                .clicked()
            {
                zoom_factor = Some(crate::state::ZOOM_STEP);
            }
            if self
                .help
                .field_tip(ui.button(tr("fit")), "viewer", "fit")
                .clicked()
            {
                fit = true;
            }
        });
        ui.weak(tr("viewer_help"));

        // Timeline strip.
        let (hl_from, hl_to) = v.pair_revisions().unwrap_or((0, 0));
        let mut pick_rev = None;
        ui.label(
            egui::RichText::new(self.help.field_label("viewer", "timeline"))
                .color(CYAN)
                .strong(),
        );
        egui::ScrollArea::horizontal()
            .id_salt("timeline")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (i, r) in item.revisions.iter().enumerate() {
                        if i > 0 {
                            ui.label(egui::RichText::new(">").color(GREY));
                        }
                        let on = r.index == hl_from || r.index == hl_to;
                        let resp = egui::Frame::new()
                            .fill(NIGHT2)
                            .stroke(egui::Stroke::new(
                                if on { 2.0 } else { 1.0 },
                                if on {
                                    CYAN
                                } else {
                                    egui::Color32::from_rgb(0x2B, 0x32, 0x40)
                                },
                            ))
                            .corner_radius(6)
                            .inner_margin(egui::Margin::same(6))
                            .show(ui, |ui| {
                                ui.set_max_width(230.0);
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.strong(format!("{} {}", tr("rev"), r.index));
                                        if !r.signed_by.is_empty() {
                                            ui.colored_label(GREEN, tr("signed"));
                                        }
                                    });
                                    ui.small(r.date.clone().unwrap_or_else(|| tr("no_date")));
                                    ui.small(
                                        r.producer.clone().unwrap_or_else(|| tr("no_producer")),
                                    );
                                    if i > 0 {
                                        let gap = GuiState::since_text(r.since_prev_s);
                                        let neg = r.since_prev_s.is_some_and(|s| s < 0);
                                        ui.colored_label(
                                            if neg { RED } else { GREY },
                                            format!("{} {}", gap, tr("since_prev")),
                                        );
                                    }
                                    ui.horizontal_wrapped(|ui| {
                                        for (sev, code) in &r.badges {
                                            ui.label(
                                                egui::RichText::new(code)
                                                    .small()
                                                    .color(NIGHT)
                                                    .background_color(severity_color(*sev)),
                                            );
                                        }
                                    });
                                });
                            })
                            .response;
                        if i > 0
                            && self
                                .help
                                .field_tip(
                                    ui.interact(
                                        resp.rect,
                                        ui.make_persistent_id(("rv-timeline-rev", i)),
                                        egui::Sense::click(),
                                    ),
                                    "viewer",
                                    "timeline",
                                )
                                .clicked()
                        {
                            pick_rev = Some(r.index);
                        }
                    }
                });
            });

        // Picture area (two synchronised halves) + findings below.
        let findings = self.state.viewer_findings();
        let avail = ui.available_size();
        let find_h = (avail.y * 0.30).clamp(110.0, 240.0);
        let pic_h = (avail.y - find_h - 40.0).max(160.0);
        let tex = self.texture.as_ref();
        ui.horizontal(|ui| {
            if let Some(t) = tex {
                match t.digest_ok {
                    Some(true) => ui.colored_label(GREEN, tr("digest_ok")),
                    Some(false) => ui.colored_label(RED, tr("digest_bad")),
                    None => ui.colored_label(GREY, tr("digest_none")),
                };
                if let Some(e) = &t.error {
                    ui.colored_label(RED, e);
                }
            }
            if let Some(p) = v.current_page()
                && p.changed
            {
                ui.weak(format!("{} {}", p.boxes.len(), tr("regions")));
            }
            if let Some(pr) = v.current_pair() {
                if !pr.pages_added.is_empty() {
                    ui.colored_label(
                        AMBER,
                        format!("{}: {:?}", tr("pages_added"), pr.pages_added),
                    );
                }
                if !pr.pages_removed.is_empty() {
                    ui.colored_label(
                        AMBER,
                        format!("{}: {:?}", tr("pages_removed"), pr.pages_removed),
                    );
                }
            }
        });
        let (area, _) = ui.allocate_exact_size(egui::vec2(avail.x, pic_h), egui::Sense::hover());
        let mut pan: Option<egui::Vec2> = None;
        let mut zoom_at: Option<ZoomRequest> = None;
        let mut reset = false;
        match (tex, v.current_page()) {
            (Some(t), Some(page)) if t.handle.is_some() => {
                let id = t.handle.as_ref().map(|h| h.id()).unwrap_or_default();
                let tsize = [t.size[0] as f32, t.size[1] as f32];
                let panels: Vec<Panel> = match Viewer::halves(t.size, [page.width, page.height]) {
                    Some(h) => {
                        let w = (area.width() - 8.0) / 2.0;
                        vec![
                            (
                                egui::Rect::from_min_size(area.min, egui::vec2(w, area.height())),
                                h.left,
                                h.size,
                                format!("{} \u{00B7} {} {}", tr("previous"), tr("rev"), hl_from),
                                true,
                            ),
                            (
                                egui::Rect::from_min_size(
                                    area.min + egui::vec2(w + 8.0, 0.0),
                                    egui::vec2(w, area.height()),
                                ),
                                h.right,
                                h.size,
                                format!("{} \u{00B7} {} {}", tr("current"), tr("rev"), hl_to),
                                true,
                            ),
                        ]
                    }
                    None => vec![(area, [0.0, 0.0], tsize, String::new(), false)],
                };
                for (n, (rect, origin, size, label, overlay)) in panels.into_iter().enumerate() {
                    let painter = ui.painter_at(rect);
                    painter.rect_filled(rect, 4.0, NIGHT2);
                    let (sc, off) = v.transform([rect.width(), rect.height()], size);
                    let img = egui::Rect::from_min_size(
                        rect.min + egui::vec2(off[0], off[1]),
                        egui::vec2(size[0] * sc, size[1] * sc),
                    );
                    let uv = egui::Rect::from_min_max(
                        egui::pos2(origin[0] / tsize[0], origin[1] / tsize[1]),
                        egui::pos2(
                            (origin[0] + size[0]) / tsize[0],
                            (origin[1] + size[1]) / tsize[1],
                        ),
                    );
                    painter.image(id, img, uv, egui::Color32::WHITE);
                    if overlay {
                        for b in &page.boxes {
                            let r = egui::Rect::from_min_size(
                                img.min + egui::vec2(b[0] as f32 * sc, b[1] as f32 * sc),
                                egui::vec2(b[2] as f32 * sc, b[3] as f32 * sc),
                            );
                            painter.rect_filled(
                                r,
                                0.0,
                                egui::Color32::from_rgba_unmultiplied(0x00, 0xE5, 0xFF, 40),
                            );
                            painter.rect_stroke(
                                r.expand(3.0),
                                2.0,
                                egui::Stroke::new(2.0, CYAN),
                                egui::StrokeKind::Outside,
                            );
                        }
                    }
                    if !label.is_empty() {
                        let g =
                            painter.layout_no_wrap(label, egui::FontId::proportional(13.0), MIST);
                        let bg = egui::Rect::from_min_size(
                            rect.min + egui::vec2(6.0, 6.0),
                            g.size() + egui::vec2(10.0, 6.0),
                        );
                        painter.rect_filled(bg, 4.0, NIGHT.gamma_multiply(0.85));
                        painter.galley(bg.min + egui::vec2(5.0, 3.0), g, MIST);
                    }
                    let resp = ui.interact(
                        rect,
                        ui.make_persistent_id(("rv-viewer-half", n)),
                        egui::Sense::click_and_drag(),
                    );
                    let resp = match (overlay, n) {
                        (true, 0) => self.help.field_tip(resp, "viewer", "previous"),
                        (true, _) => self.help.field_tip(resp, "viewer", "current"),
                        (false, _) => resp,
                    };
                    if resp.dragged() {
                        pan = Some(resp.drag_delta());
                    }
                    if resp.double_clicked() {
                        reset = true;
                    }
                    if resp.hovered() {
                        let (scroll, pinch, pointer) = ui.input(|i| {
                            (
                                i.smooth_scroll_delta.y,
                                i.zoom_delta(),
                                i.pointer.hover_pos(),
                            )
                        });
                        let f = pinch * (scroll / 240.0).exp();
                        if (f - 1.0).abs() > 1e-4 {
                            let a = pointer.unwrap_or(rect.center()) - rect.min;
                            zoom_at = Some((f, [a.x, a.y], [rect.width(), rect.height()], size));
                        }
                    }
                }
            }
            _ => {
                let painter = ui.painter_at(area);
                painter.rect_filled(area, 4.0, NIGHT2);
                let msg = if item.visual_status != "done" {
                    format!(
                        "{}: {}",
                        tr("visual_unavailable"),
                        item.visual_reason
                            .clone()
                            .unwrap_or_else(|| item.visual_status.clone())
                    )
                } else {
                    tr("no_picture")
                };
                let g = painter.layout(
                    msg,
                    egui::FontId::proportional(14.0),
                    GREY,
                    (area.width() - 48.0).max(100.0),
                );
                painter.galley(area.center() - g.size() / 2.0, g, GREY);
            }
        }

        // Findings for this item.
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(tr("item_findings"))
                .color(CYAN)
                .strong(),
        );
        egui::ScrollArea::vertical()
            .id_salt("viewer-findings")
            .max_height(find_h)
            .show(ui, |ui| {
                if findings.is_empty() {
                    ui.weak(tr("no_findings"));
                }
                for f in &findings {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                " {} ",
                                self.state.severity_name(f.severity)
                            ))
                            .color(NIGHT)
                            .strong()
                            .background_color(severity_color(f.severity)),
                        );
                        ui.strong(&f.title);
                        ui.weak(&f.code);
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(GREEN, format!("{}:", tr("shows")));
                        ui.label(&f.shows);
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(AMBER, format!("{}:", tr("not_proves")));
                        ui.label(&f.not_proves);
                    });
                    ui.add_space(4.0);
                }
            });

        // Apply interactions (state rules live in Viewer).
        let vw = &mut self.state.viewer;
        if back {
            vw.close();
        }
        if let Some(i) = sel_item {
            vw.select_item(i);
        }
        if let Some(p) = sel_pair {
            vw.select_pair(p);
        }
        if let Some(r) = pick_rev
            && let Some(p) = vw
                .current_item()
                .and_then(|it| it.pairs.iter().position(|p| p.to == r))
        {
            vw.select_pair(p);
        }
        if let Some(p) = sel_page {
            vw.select_page(p);
        }
        if let Some(f) = zoom_factor {
            vw.set_zoom(vw.zoom * f);
        }
        if fit || reset {
            vw.reset_view();
        }
        if let Some(d) = pan {
            vw.pan_by([d.x, d.y]);
        }
        if let Some((f, a, p, s)) = zoom_at {
            vw.zoom_at(f, a, p, s);
        }
    }

    fn report_section(&mut self, ui: &mut egui::Ui, enabled: bool) {
        Self::section_title(ui, self.state.tr("reports"));
        let tr = |k: &str| self.state.tr(k);
        let l_lang = self.help.field_label("main", "report_lang");
        let l_out = self.help.field_label("main", "out_dir");
        let l_browse = tr("browse");
        let l_exam = self.help.field_label("main", "examiner");
        let l_case = self.help.field_label("main", "case");
        let l_hint = tr("case_hint");
        let l_all = tr("lang_all");
        let l_locked = tr("out_from_case");
        ui.add_enabled_ui(enabled, |ui| {
            egui::Grid::new("report-grid")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label(l_lang);
                    let choices = [
                        ("en", "English".to_string()),
                        ("es", "Español".to_string()),
                        ("fr", "Français".to_string()),
                        ("all", l_all),
                    ];
                    let current = choices
                        .iter()
                        .find(|(k, _)| *k == self.state.lang)
                        .map(|(_, v)| v.clone())
                        .unwrap_or_default();
                    let mut chosen = None;
                    let r = egui::ComboBox::from_id_salt("lang")
                        .selected_text(current)
                        .show_ui(ui, |ui| {
                            for (k, v) in &choices {
                                if ui.selectable_label(self.state.lang == *k, v).clicked() {
                                    chosen = Some(*k);
                                }
                            }
                        });
                    self.help.field_tip(r.response, "main", "report_lang");
                    if let Some(k) = chosen {
                        self.state.set_lang(k);
                    }
                    ui.end_row();
                    ui.label(l_out);
                    ui.horizontal(|ui| {
                        if self.state.out_locked() {
                            // Rule (state.rs): the case folder decides where the run is written.
                            let mut shown = self.state.out_dir_display();
                            let r = ui
                                .add_enabled(
                                    false,
                                    egui::TextEdit::singleline(&mut shown).desired_width(300.0),
                                )
                                .on_disabled_hover_text(&l_locked);
                            self.help.field_tip(r, "main", "out_dir");
                        } else {
                            let r = ui.add(
                                egui::TextEdit::singleline(&mut self.state.out_dir)
                                    .desired_width(300.0),
                            );
                            self.help.field_tip(r, "main", "out_dir");
                            #[cfg(windows)]
                            if self
                                .help
                                .field_tip(ui.button(&l_browse), "main", "browse_out")
                                .clicked()
                                && let Some(d) = rfd::FileDialog::new().pick_folder()
                            {
                                self.state.out_dir = d.display().to_string();
                            }
                        }
                        let _ = &l_browse;
                    });
                    ui.end_row();
                    ui.label(l_exam);
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.state.actor).desired_width(300.0),
                    );
                    self.help.field_tip(r, "main", "examiner");
                    ui.end_row();
                    ui.label(l_case);
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.state.case_id)
                            .hint_text(l_hint)
                            .desired_width(300.0),
                    );
                    self.help.field_tip(r, "main", "case");
                    ui.end_row();
                });
        });
    }

    fn trust_section(&mut self, ui: &mut egui::Ui, enabled: bool) {
        Self::section_title(ui, self.state.tr("trust"));
        let tr = |k: &str| self.state.tr(k);
        let l_jur = self.help.field_label("main", "jurisdiction");
        let l_co = tr("jur_co");
        let l_fr = tr("jur_fr");
        let l_tsa = tr("tsa");
        let l_cert = self.help.field_label("main", "sign_cert");
        let l_pass = self.help.field_label("main", "sign_pass");
        let l_browse = tr("browse");
        ui.add_enabled_ui(enabled, |ui| {
            egui::Grid::new("trust-grid")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label(l_jur);
                    let current = if self.state.jurisdiction == "fr" {
                        l_fr.clone()
                    } else {
                        l_co.clone()
                    };
                    let mut chosen = None;
                    let r = egui::ComboBox::from_id_salt("jur")
                        .selected_text(current)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(self.state.jurisdiction == "co", &l_co)
                                .clicked()
                            {
                                chosen = Some("co");
                            }
                            if ui
                                .selectable_label(self.state.jurisdiction == "fr", &l_fr)
                                .clicked()
                            {
                                chosen = Some("fr");
                            }
                        });
                    self.help.field_tip(r.response, "main", "jurisdiction");
                    if let Some(j) = chosen {
                        self.state.set_jurisdiction(j);
                    }
                    ui.end_row();
                    ui.label(l_tsa);
                    ui.horizontal(|ui| {
                        let mut on = self.state.timestamp;
                        let mut url = self.state.tsa_url.clone();
                        let c = ui.checkbox(&mut on, "");
                        let t = ui.add_enabled(
                            on,
                            egui::TextEdit::singleline(&mut url).desired_width(280.0),
                        );
                        let c = self.help.field_tip(c, "main", "tsa");
                        let t = self.help.field_tip(t, "main", "tsa_url");
                        if c.changed() || t.lost_focus() {
                            self.state.set_timestamp(on, &url);
                        } else {
                            self.state.tsa_url = url;
                        }
                    });
                    ui.end_row();
                    ui.label(l_cert);
                    ui.horizontal(|ui| {
                        let mut path = self.state.sign_cert.clone();
                        let r = ui.add(egui::TextEdit::singleline(&mut path).desired_width(280.0));
                        let r = self.help.field_tip(r, "main", "sign_cert");
                        if r.lost_focus() || r.changed() {
                            self.state.set_sign_cert(&path);
                        }
                        #[cfg(windows)]
                        if self
                            .help
                            .field_tip(ui.button(&l_browse), "main", "browse_cert")
                            .clicked()
                            && let Some(f) = rfd::FileDialog::new()
                                .add_filter("PKCS#12", &["p12", "pfx"])
                                .pick_file()
                        {
                            self.state.set_sign_cert(&f.display().to_string());
                        }
                        let _ = &l_browse;
                    });
                    ui.end_row();
                    ui.label(l_pass);
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.state.sign_password)
                            .password(true)
                            .desired_width(280.0),
                    );
                    self.help.field_tip(r, "main", "sign_pass");
                    ui.end_row();
                });
        });
    }

    fn run_section(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if self.state.is_running() {
                if self
                    .help
                    .field_tip(ui.button(self.state.tr("cancel")), "main", "cancel")
                    .clicked()
                {
                    self.cancel.store(true, Ordering::SeqCst);
                    self.notice = Some(self.state.tr("cancelling"));
                }
            } else {
                let start = egui::Button::new(
                    egui::RichText::new(self.state.tr("start"))
                        .strong()
                        .color(egui::Color32::WHITE),
                )
                .fill(BLUE);
                if self
                    .help
                    .field_tip(
                        ui.add_enabled(self.state.can_start(), start),
                        "main",
                        "start",
                    )
                    .clicked()
                {
                    let ctx = ui.ctx().clone();
                    self.start(&ctx);
                }
            }
            if let Some(n) = &self.notice {
                ui.colored_label(egui::Color32::from_rgb(0xFF, 0xB0, 0x40), n);
            }
        });
        ui.add_space(6.0);
        ui.add(
            egui::ProgressBar::new(self.state.fraction())
                .text(self.state.progress_text())
                .fill(BLUE)
                .animate(self.state.is_running()),
        );
        let live = self.started.map(|s| s.elapsed().as_millis() as u64);
        ui.label(self.state.timing_text(live));
        if let Some((done, total)) = self.state.intake_progress {
            ui.weak(format!(
                "{}: {done}/{total} {}",
                self.state.tr("intake_progress"),
                self.state.tr("files")
            ));
        }
        if !self.state.current_item.is_empty() {
            ui.weak(format!(
                "{}: {}",
                self.state.tr("now"),
                self.state.current_item
            ));
        }
        match &self.state.phase {
            Phase::Failed(e) => {
                ui.colored_label(
                    egui::Color32::from_rgb(0xFF, 0x6B, 0x6B),
                    format!("{}: {}", self.state.tr("failed"), e),
                );
            }
            Phase::Finished | Phase::Cancelled => {
                if let Some(o) = self.state.outcome.clone() {
                    ui.separator();
                    let title = if self.state.phase == Phase::Cancelled {
                        self.state.tr("cancelled")
                    } else {
                        self.state.tr("done")
                    };
                    ui.label(egui::RichText::new(title).color(CYAN).strong());
                    ui.label(format!(
                        "{} {} \u{00B7} {} {} \u{00B7} {}: {} / {} / {} / {}",
                        o.items,
                        self.state.tr("files"),
                        o.errors,
                        self.state.tr("errors"),
                        self.state.tr("findings"),
                        o.high,
                        o.medium,
                        o.low,
                        o.info
                    ));
                    let lines = self.state.evidence_lines();
                    if !lines.is_empty() {
                        let header = egui::CollapsingHeader::new(format!(
                            "{} ({})",
                            self.state.tr("evidence_ids"),
                            lines.len()
                        ))
                        .default_open(true)
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .max_height(120.0)
                                .id_salt("evidence-ids")
                                .show(ui, |ui| {
                                    for l in &lines {
                                        ui.monospace(l);
                                    }
                                });
                        });
                        self.help
                            .field_tip(header.header_response, "main", "evidence_ids");
                    }
                    ui.horizontal(|ui| {
                        if self
                            .help
                            .field_tip(
                                ui.button(self.state.tr("open_report")),
                                "main",
                                "open_report",
                            )
                            .clicked()
                        {
                            open_path(&o.report);
                        }
                        if self
                            .help
                            .field_tip(ui.button(self.state.tr("open_logs")), "main", "open_logs")
                            .clicked()
                        {
                            open_path(&o.log_dir);
                        }
                        if let Some(dir) = self.state.intake_report_dir.clone()
                            && self
                                .help
                                .field_tip(
                                    ui.button(self.state.tr("open_hash_report")),
                                    "main",
                                    "open_hash_report",
                                )
                                .clicked()
                        {
                            let lang = if self.state.lang == "all" {
                                "en"
                            } else {
                                self.state.lang.as_str()
                            };
                            let stats =
                                std::path::Path::new(&dir).join(format!("statistics.{lang}.html"));
                            open_path(&if stats.is_file() {
                                stats
                            } else {
                                std::path::PathBuf::from(dir)
                            });
                        }
                    });
                    self.results_table(ui);
                }
            }
            _ => {}
        }
        if !self.state.warnings.is_empty() {
            let header = egui::CollapsingHeader::new(format!(
                "{} ({})",
                self.state.tr("warnings"),
                self.state.warnings.len()
            ))
            .default_open(true)
            .show(ui, |ui| {
                for w in &self.state.warnings {
                    ui.label(w);
                }
            });
            self.help
                .field_tip(header.header_response, "main", "warnings");
        }
    }
}

impl Default for HashInvApp {
    fn default() -> Self {
        Self::new()
    }
}

fn open_path(p: &Path) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(p).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(p).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(p).spawn();
}

impl eframe::App for HashInvApp {
    /// Also called while the window is minimized, when `ui` is not.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_close(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }

    /// The last barrier, for every exit that does not wait in `handle_close` (e.g. a graphics error).
    fn on_exit(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
        if let Some(worker) = self.worker.take() {
            // There is no window left to show a panic; the audit log without `run_finished` is what tells it.
            let _ = worker.join();
        }
    }
}
impl HashInvApp {
    pub fn state(&self) -> &GuiState {
        &self.state
    }
    pub fn state_mut(&mut self) -> &mut GuiState {
        &mut self.state
    }
    pub fn help(&self) -> &crate::help::Help {
        &self.help
    }
    pub fn help_mut(&mut self) -> &mut crate::help::Help {
        &mut self.help
    }
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        self.help.set_lang(&self.state.ui_lang);
        if !self.themed {
            apply_theme(ui.ctx());
            self.themed = true;
        }
        self.drain();
        if self.state.clear_stale_run() {
            self.notice = None;
        }
        if self.rx.is_some() {
            // Keep polling through RunFinished until Done or disconnect.
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }
        egui::CentralPanel::default().show(ui, |ui| {
            if self.state.viewer.open {
                // No outer scroll area: the mouse wheel zooms the picture.
                self.header(ui);
                self.viewer_ui(ui);
                return;
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                self.header(ui);
                let enabled = !self.state.is_running();
                self.evidence_section(ui, enabled);
                self.hashing_section(ui, enabled);
                self.options_section(ui, enabled);
                // Reports and trust side by side: a finished run and its results fit on one screen.
                ui.columns(2, |cols| {
                    self.report_section(&mut cols[0], enabled);
                    self.trust_section(&mut cols[1], enabled);
                });
                self.run_section(ui);
            });
        });
        self.help.show(ui.ctx());
        for (action, details) in self.help.take_events() {
            self.state.note(&action, details);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launch::parse_launch_args;

    #[test]
    fn the_window_stays_locked_until_the_result_arrives() {
        for delivered in [true, false] {
            let mut app = HashInvApp::new();
            app.state.phase = crate::state::Phase::Running;
            let (tx, rx) = channel();
            app.rx = Some(rx);
            tx.send(Msg::Event(Event::RunFinished {
                items: 4,
                bytes: 400,
                errors: 0,
                elapsed_ms: 8000,
                high: 0,
                medium: 0,
                low: 0,
                info: 0,
                report_dir: "out/reports/R".into(),
                log_dir: "out/logs/R".into(),
                cancelled: false,
            }))
            .unwrap();
            app.drain();
            assert!(app.state.is_running() && !app.state.can_start() && app.rx.is_some());
            if delivered {
                tx.send(Msg::Done(Ok(RunSummary::default()))).unwrap();
            }
            drop(tx);
            app.drain();
            assert!(!app.state.is_running() && app.rx.is_none());
            assert_eq!(
                matches!(app.state.phase, crate::state::Phase::Failed(_)),
                !delivered
            );
        }
    }

    #[test]
    fn silent_disconnect_drains_then_fails() {
        let mut app = HashInvApp::new();
        app.state.start();
        app.started = Some(Instant::now());
        let (tx, rx) = channel();
        app.rx = Some(rx);
        app.drain();
        assert!(app.state.is_running());
        tx.send(Msg::Event(Event::ItemStarted {
            index: 1,
            path: "queued".into(),
            size: 1,
        }))
        .unwrap();
        drop(tx);
        app.drain();
        assert_eq!(app.state.current_item, "queued");
        let message = app.state.tr("worker_interrupted");
        assert_ne!(message, "worker_interrupted");
        assert!(matches!(&app.state.phase, Phase::Failed(m) if *m == message));
        assert!(app.rx.is_none() && app.started.is_none());
    }

    #[test]
    fn done_before_disconnect_keeps_results() {
        let mut app = HashInvApp::new();
        app.state.start();
        let (tx, rx) = channel();
        app.rx = Some(rx);
        tx.send(Msg::Event(Event::InputEntriesSkipped {
            count: 5,
            examples: vec!["one".into(), "two".into(), "three".into()],
        }))
        .unwrap();
        tx.send(Msg::Done(Ok(RunSummary {
            run_id: "completed".into(),
            ..Default::default()
        })))
        .unwrap();
        drop(tx);
        app.drain();
        assert!(app.rx.is_none());
        assert!(!matches!(app.state.phase, Phase::Failed(_)));
        assert_eq!(app.state.warnings.len(), 1);
    }

    #[test]
    fn regression_window_drop_idle_and_running() {
        #[derive(Debug)]
        struct DropFile(PathBuf);
        impl egui::DroppedFile for DropFile {
            fn path(&self) -> &std::path::Path {
                &self.0
            }

            fn bytes(&self) -> Result<Vec<u8>, String> {
                unreachable!("evidence drops use only the path")
            }
        }

        for lang in ["en", "es", "fr"] {
            let mut app = HashInvApp::new();
            app.state.ui_lang = lang.into();
            let ctx = egui::Context::default();
            let drop_file = |app: &mut HashInvApp, path: &str| {
                let raw = egui::RawInput {
                    dropped_files: vec![std::sync::Arc::new(DropFile(path.into()))],
                    ..Default::default()
                };
                let mut out = ctx.run_ui(raw, |ui| app.draw(ui));
                out.textures_delta.clear();
            };
            drop_file(&mut app, "idle.jpg");
            assert_eq!(app.state.inputs, [PathBuf::from("idle.jpg")]);
            app.state.phase = crate::state::Phase::Running;
            drop_file(&mut app, "running.jpg");
            assert_eq!(app.state.inputs, [PathBuf::from("idle.jpg")]);
            let message = app.state.tr("drop_ignored_running");
            assert_ne!(message, "drop_ignored_running");
            assert_eq!(app.notice.as_ref(), Some(&message));
            // The refusal disappears with the run, also when the language changed meanwhile.
            app.state.ui_lang = if lang == "en" { "fr" } else { "en" }.into();
            let (tx, rx) = channel();
            app.rx = Some(rx);
            tx.send(Msg::Done(Err("stopped".into()))).unwrap();
            app.drain();
            assert_eq!(app.notice, None);
        }
    }

    /// Set in the child process of the two tests below: the folder it works in.
    const CLOSE_CHILD: &str = "RV_TEST_CLOSE_CHILD";

    /// What eframe does when the window goes away: `on_exit`, then the process ends with whatever is still running.
    fn close_the_process(mut app: HashInvApp) -> ! {
        eframe::App::on_exit(&mut app);
        std::process::exit(0)
    }

    fn started_app(dir: &Path, tsa: Option<&str>) -> HashInvApp {
        // A child that hangs must fail its test, not block it.
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(120));
            eprintln!("the child process took too long");
            std::process::exit(2);
        });
        let mut app = HashInvApp::with_inputs([dir.join("evidence.bin")]);
        app.state.out_dir = dir.join("out").display().to_string();
        app.state.timestamp = tsa.is_some();
        app.state.tsa_url = tsa.unwrap_or_default().into();
        app.start(&egui::Context::default());
        assert!(app.state.is_running(), "{:?}", app.notice);
        app
    }

    /// Runs `test` again in a process of its own, which must close itself, and returns the actions in its audit log.
    fn audit_after_close(test: &str, evidence_len: u64) -> Vec<String> {
        let dir = tempfile::tempdir().unwrap();
        std::fs::File::create(dir.path().join("evidence.bin"))
            .and_then(|f| f.set_len(evidence_len))
            .unwrap();
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &format!("app::tests::{test}"), "--nocapture"])
            .env(CLOSE_CHILD, dir.path())
            .env("NO_PROXY", "127.0.0.1")
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        let run = std::fs::read_dir(dir.path().join("out/logs"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        let audit = run.path().join("audit.jsonl");
        rv_pdfauth_core::audit::verify(&audit).unwrap();
        std::fs::read_to_string(audit)
            .unwrap()
            .lines()
            .map(|l| {
                let entry: serde_json::Value = serde_json::from_str(l).unwrap();
                entry["action"].as_str().unwrap().to_string()
            })
            .collect()
    }

    #[test]
    fn closing_during_a_run_still_ends_the_audit_log() {
        if let Some(dir) = std::env::var_os(CLOSE_CHILD) {
            let mut app = started_app(Path::new(&dir), None);
            while app.state.current_item.is_empty() {
                app.drain();
                assert!(app.state.is_running(), "{:?}", app.state.phase);
                std::thread::sleep(Duration::from_millis(1));
            }
            close_the_process(app);
        }
        // Large enough to be still hashing when the window closes.
        let log = audit_after_close("closing_during_a_run_still_ends_the_audit_log", 1 << 28);
        assert!(log.iter().any(|a| a == "run_cancelled"), "{log:?}");
        assert_eq!(log.last().unwrap(), "run_finished", "{log:?}");
    }

    #[test]
    fn closing_during_the_timestamp_request_still_ends_the_audit_log() {
        if let Some(dir) = std::env::var_os(CLOSE_CHILD) {
            let tsa = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}", tsa.local_addr().unwrap());
            let app = started_app(Path::new(&dir), Some(&url));
            let (request, _) = tsa.accept().unwrap();
            // The authority does not answer for a while, then drops the connection.
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(1));
                drop(request);
            });
            close_the_process(app);
        }
        let log = audit_after_close(
            "closing_during_the_timestamp_request_still_ends_the_audit_log",
            16,
        );
        assert!(log.iter().any(|a| a == "timestamp_pending"), "{log:?}");
        assert_eq!(log.last().unwrap(), "run_finished", "{log:?}");
    }

    /// An app whose run is `work`, which gets the cancel flag and the channel to the window.
    fn app_running(
        work: impl FnOnce(&AtomicBool, &std::sync::mpsc::Sender<Msg>) + Send + 'static,
    ) -> HashInvApp {
        let mut app = HashInvApp::new();
        app.state.start();
        let (tx, rx) = channel();
        app.rx = Some(rx);
        let cancel = app.cancel.clone();
        app.worker = Some(std::thread::spawn(move || work(&cancel, &tx)));
        app
    }

    /// One pass of the window as eframe runs it (only the logic while minimized) and what it asked eframe to do.
    fn commands(
        app: &mut HashInvApp,
        ctx: &egui::Context,
        close: bool,
        minimized: bool,
    ) -> Vec<egui::ViewportCommand> {
        let mut frame = eframe::Frame::_new_kittest();
        let mut raw = egui::RawInput::default();
        if close {
            let root = raw.viewports.entry(egui::ViewportId::ROOT).or_default();
            root.events.push(egui::ViewportEvent::Close);
        }
        if minimized {
            let mut out = ctx.run_logic(&raw, |ctx| eframe::App::logic(app, ctx, &mut frame));
            out.viewport_commands.remove(&egui::ViewportId::ROOT)
        } else {
            let mut out = ctx.run_ui(raw, |ui| {
                eframe::App::logic(app, ui.ctx(), &mut frame);
                eframe::App::ui(app, ui, &mut frame);
            });
            out.textures_delta.clear();
            out.viewport_output
                .remove(&egui::ViewportId::ROOT)
                .map(|v| v.commands)
        }
        .unwrap_or_default()
    }

    /// The same, as (stay open, close).
    fn pass(
        app: &mut HashInvApp,
        ctx: &egui::Context,
        close: bool,
        minimized: bool,
    ) -> (bool, bool) {
        let commands = commands(app, ctx, close, minimized);
        (
            commands.contains(&egui::ViewportCommand::CancelClose),
            commands.contains(&egui::ViewportCommand::Close),
        )
    }

    fn wait_for_worker(app: &HashInvApp) {
        let limit = Instant::now() + Duration::from_secs(20);
        while app.worker.as_ref().is_some_and(|w| !w.is_finished()) {
            assert!(Instant::now() < limit, "the worker never ended");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn the_window_stays_until_the_cancelled_run_has_ended() {
        for minimized in [false, true] {
            let ctx = egui::Context::default();
            let (finish, wait) = channel::<()>();
            let mut app = app_running(move |cancel, tx| {
                wait.recv_timeout(Duration::from_secs(20)).unwrap();
                assert!(cancel.load(Ordering::SeqCst));
                tx.send(Msg::Done(Ok(RunSummary::default()))).unwrap();
            });
            assert_eq!(pass(&mut app, &ctx, false, minimized), (false, false));
            assert!(!app.cancel.load(Ordering::SeqCst));
            // Every close request is held while the worker is busy, and the window keeps running.
            assert_eq!(pass(&mut app, &ctx, true, minimized), (true, false));
            assert!(app.cancel.load(Ordering::SeqCst));
            assert_eq!(app.notice, Some(app.state.tr("closing")));
            assert_eq!(pass(&mut app, &ctx, true, minimized), (true, false));
            assert_eq!(pass(&mut app, &ctx, false, minimized), (false, false));
            assert!(ctx.has_requested_repaint(), "nothing would wake the window");
            finish.send(()).unwrap();
            wait_for_worker(&app);
            assert_eq!(pass(&mut app, &ctx, false, minimized), (false, true));
            assert_eq!(pass(&mut app, &ctx, true, minimized), (false, false));
        }
    }

    #[test]
    fn a_problem_while_closing_is_shown_before_the_window_goes() {
        #[derive(Clone, Copy, PartialEq)]
        enum Problem {
            Failed,
            Panicked,
            CaseLog,
        }
        for problem in [Problem::Failed, Problem::Panicked, Problem::CaseLog] {
            let ctx = egui::Context::default();
            let (finish, wait) = channel::<()>();
            let mut app = app_running(move |_, tx| {
                wait.recv_timeout(Duration::from_secs(20)).unwrap();
                assert!(problem != Problem::Panicked, "expected by this test");
                let result = if problem == Problem::CaseLog {
                    tx.send(Msg::Event(Event::Error {
                        path: None,
                        message: "case log: run_finished not recorded".into(),
                    }))
                    .unwrap();
                    Ok(RunSummary::default())
                } else {
                    Err("disk full".into())
                };
                tx.send(Msg::Done(result)).unwrap();
            });
            assert_eq!(pass(&mut app, &ctx, true, false), (true, false));
            finish.send(()).unwrap();
            wait_for_worker(&app);
            // Closed from the taskbar while minimized: the window comes back to show the problem.
            let asked = commands(&mut app, &ctx, false, true);
            assert!(asked.contains(&egui::ViewportCommand::Minimized(false)));
            assert!(!asked.contains(&egui::ViewportCommand::Close));
            assert_eq!(app.notice, None);
            match problem {
                Problem::Failed => assert_eq!(app.state.phase, Phase::Failed("disk full".into())),
                Problem::Panicked => assert_eq!(
                    app.state.phase,
                    Phase::Failed(app.state.tr("worker_interrupted"))
                ),
                Problem::CaseLog => assert!(app.state.warnings[0].contains("case log")),
            }
            // Nothing is left to wait for: the next close goes through.
            assert_eq!(pass(&mut app, &ctx, true, false), (false, false));
        }
    }

    #[test]
    fn a_run_that_ended_before_does_not_hold_the_window() {
        for failed in [false, true] {
            let ctx = egui::Context::default();
            let mut app = app_running(move |_, tx| {
                let result = if failed {
                    Err("disk full".into())
                } else {
                    Ok(RunSummary::default())
                };
                tx.send(Msg::Done(result)).unwrap();
            });
            wait_for_worker(&app);
            assert_eq!(pass(&mut app, &ctx, false, false), (false, false));
            assert_eq!(pass(&mut app, &ctx, true, false), (false, false));
        }
    }

    fn launch(args: &[&str]) -> HashInvApp {
        HashInvApp::from_launch(parse_launch_args(args.iter().map(std::ffi::OsString::from)))
    }

    fn actions(app: &HashInvApp) -> Vec<&str> {
        app.state
            .ui_actions
            .iter()
            .map(|(a, _)| a.as_str())
            .collect()
    }

    #[test]
    fn launcher_case_dir_is_preset_and_audited() {
        let app = launch(&["--case-dir", "X", "a.pdf"]);
        assert_eq!(app.state.case_dir, "X");
        assert_eq!(app.case_entry, "X");
        assert!(app.state.out_locked());
        assert_eq!(app.state.inputs, vec![PathBuf::from("a.pdf")]);
        assert_eq!(
            actions(&app),
            [
                "ui_input_added",
                "ui_case_dir_from_launcher",
                "ui_case_dir_changed"
            ]
        );
        let d = &app.state.ui_actions[1].1;
        assert_eq!(d["path"], "X");
        assert!(d["at_utc"].as_str().is_some_and(|t| t.ends_with('Z')));
        assert!(app.notice.is_none());
    }

    #[test]
    fn launch_without_case_dir_keeps_the_old_behaviour() {
        let app = launch(&["a.pdf"]);
        assert!(app.state.case_dir.is_empty() && app.case_entry.is_empty());
        assert_eq!(actions(&app), ["ui_input_added"]);
    }

    #[test]
    fn case_dir_without_a_value_is_noted_and_ignored() {
        let app = launch(&["a.pdf", "--case-dir"]);
        assert!(app.state.case_dir.is_empty());
        assert_eq!(app.state.inputs, vec![PathBuf::from("a.pdf")]);
        assert_eq!(
            actions(&app),
            ["ui_input_added", "ui_launch_argument_ignored"]
        );
        assert!(
            app.notice
                .as_deref()
                .is_some_and(|n| n.contains("--case-dir"))
        );
    }
}
