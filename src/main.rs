#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use egui::text::{CCursor, CCursorRange};
use egui::Vec2;
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

#[cfg(any(unix, windows))]
use std::process::Command;

include!(concat!(env!("OUT_DIR"), "/license_catalog.rs"));

const DEFAULT_RECENT_FILES_LIMIT: usize = 20;
const MAX_RECENT_FILES_LIMIT: usize = 100;
const DEFAULT_REMEMBER_LAST_FOLDER: bool = true;
const MIN_RECENT_FILES_MENU_WIDTH: f32 = 220.0;
const MAX_RECENT_FILES_MENU_WIDTH: f32 = 520.0;
const MAX_RECENT_FILE_LABEL_CHARS: usize = 120;
const DEFAULT_TEXT_SCALE: f32 = 1.0;
const MIN_TEXT_SCALE: f32 = 0.5;
const MAX_TEXT_SCALE: f32 = 4.0;
const TEXT_SCALE_STEP: f32 = 1.1;
const MARKDOWN_EXTENSIONS: &[&str] = &["md", "markdown", "mdown", "mkd", "mkdn", "mdwn", "txt"];
const EDITOR_ID: &str = "markdown_editor";
const RECENT_FILES_KEY: &str = "recent_files";
const RECENT_FILES_LIMIT_KEY: &str = "recent_files_limit";
const REMEMBER_LAST_FOLDER_KEY: &str = "remember_last_folder";
const LAST_OPENED_FOLDER_KEY: &str = "last_opened_folder";

fn main() -> eframe::Result<()> {
    env_logger::init();
    let initial_path = std::env::args().nth(1).map(PathBuf::from);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("md-viewer")
            .with_inner_size([1100.0, 800.0])
            .with_min_inner_size([500.0, 400.0])
            .with_title("Markdown Viewer"),
        ..Default::default()
    };

    eframe::run_native(
        "Markdown Viewer",
        options,
        Box::new(move |cc| {
            install_fonts(&cc.egui_ctx);
            cc.egui_ctx.all_styles_mut(|style| {
                if style.visuals.dark_mode {
                    style.visuals.widgets.noninteractive.fg_stroke.color = egui::Color32::WHITE;
                }
            });
            let recent_files_limit = cc
                .storage
                .and_then(|storage| storage.get_string(RECENT_FILES_LIMIT_KEY))
                .and_then(|value| value.parse::<usize>().ok())
                .map(clamp_recent_files_limit)
                .unwrap_or(DEFAULT_RECENT_FILES_LIMIT);
            let recent_files = cc
                .storage
                .and_then(|storage| storage.get_string(RECENT_FILES_KEY))
                .map(|value| decode_recent_files(&value, recent_files_limit))
                .unwrap_or_default();
            let remember_last_folder = cc
                .storage
                .and_then(|storage| storage.get_string(REMEMBER_LAST_FOLDER_KEY))
                .and_then(|value| value.parse::<bool>().ok())
                .unwrap_or(DEFAULT_REMEMBER_LAST_FOLDER);
            let last_opened_folder = cc
                .storage
                .and_then(|storage| storage.get_string(LAST_OPENED_FOLDER_KEY))
                .and_then(|value| decode_path(&value));
            Ok(Box::new(MarkdownViewerApp::new(
                initial_path,
                recent_files,
                recent_files_limit,
                remember_last_folder,
                last_opened_folder,
            )))
        }),
    )
}

struct PrintState {
    printer_list: Vec<String>,
    default_printer: Option<String>,
    selected_printer: Option<String>,
    copies: u32,
    error: Option<String>,
}

impl Default for PrintState {
    fn default() -> Self {
        Self {
            printer_list: Vec::new(),
            default_printer: None,
            selected_printer: None,
            copies: 1,
            error: None,
        }
    }
}

struct MarkdownDocumentState {
    name: String,
    path: PathBuf,
    text: String,
    linked_text: String,
    line_count: usize,
    word_count: usize,
    dirty: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum FormatAction {
    Bold,
    Italic,
    Code,
    Link,
    List,
    Heading,
}

enum PendingAction {
    Open(PathBuf),
    Reload,
    Exit,
}

struct MarkdownViewerApp {
    document: Option<MarkdownDocumentState>,
    status: String,
    recent_files: Vec<PathBuf>,
    recent_files_limit: usize,
    remember_last_folder: bool,
    last_opened_folder: Option<PathBuf>,
    text_scale: f32,
    show_edit: bool,
    show_about: bool,
    show_settings: bool,
    show_print: bool,
    print_state: PrintState,
    show_license_list: bool,
    selected_license: Option<usize>,
    pending: Option<PendingAction>,
    force_close: bool,
    commonmark_cache: CommonMarkCache,
}

impl MarkdownViewerApp {
    fn new(
        initial_path: Option<PathBuf>,
        recent_files: Vec<PathBuf>,
        recent_files_limit: usize,
        remember_last_folder: bool,
        last_opened_folder: Option<PathBuf>,
    ) -> Self {
        let mut app = Self {
            document: None,
            status: "Open a Markdown file to get started.".to_owned(),
            recent_files,
            recent_files_limit,
            remember_last_folder,
            last_opened_folder,
            text_scale: DEFAULT_TEXT_SCALE,
            show_edit: false,
            show_about: false,
            show_settings: false,
            show_print: false,
            print_state: PrintState::default(),
            show_license_list: false,
            selected_license: None,
            pending: None,
            force_close: false,
            commonmark_cache: CommonMarkCache::default(),
        };
        if let Some(path) = initial_path {
            app.open_path(&path);
        }
        app
    }

    fn set_recent_files_limit(&mut self, limit: usize) {
        self.recent_files_limit = clamp_recent_files_limit(limit);
        self.recent_files.truncate(self.recent_files_limit);
    }

    fn set_remember_last_folder(&mut self, remember: bool) {
        self.remember_last_folder = remember;
        if !remember {
            self.last_opened_folder = None;
        }
    }

    fn note_opened_path(&mut self, path: &Path) {
        if !self.remember_last_folder {
            return;
        }
        let path = absolute_path(path);
        if let Some(folder) = path.parent() {
            self.last_opened_folder = Some(folder.to_path_buf());
        }
    }

    fn add_recent_file(&mut self, path: &Path) {
        if self.recent_files_limit == 0 {
            return;
        }
        let path = absolute_path(path);
        self.recent_files.retain(|existing| existing != &path);
        self.recent_files.insert(0, path);
        self.recent_files.truncate(self.recent_files_limit);
    }

    fn open_dialog(&mut self) {
        let mut dialog = rfd::FileDialog::new().add_filter("Markdown", MARKDOWN_EXTENSIONS);
        if self.remember_last_folder {
            if let Some(folder) = &self.last_opened_folder {
                if folder.is_dir() {
                    dialog = dialog.set_directory(folder);
                }
            }
        }
        if let Some(path) = dialog.pick_file() {
            self.open_path(&path);
        }
    }

    fn open_path(&mut self, path: &Path) {
        if self.document.as_ref().is_some_and(|doc| doc.dirty) {
            self.pending = Some(PendingAction::Open(path.to_path_buf()));
            return;
        }
        self.open_path_now(path);
    }

    fn open_path_now(&mut self, path: &Path) {
        match std::fs::read(path) {
            Ok(bytes) => self.set_document(path, &bytes),
            Err(e) => {
                self.status = format!("Failed to read {}: {e}", path.display());
                self.document = None;
            }
        }
    }

    fn set_document(&mut self, path: &Path, bytes: &[u8]) {
        let text = String::from_utf8_lossy(bytes).into_owned();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        let line_count = text.lines().count();
        let word_count = text.split_whitespace().count();
        let linked_text = autolink_bare_urls(&text);
        self.status = format!("Loaded {name} ({line_count} lines, {word_count} words)");
        self.add_recent_file(path);
        self.note_opened_path(path);
        self.document = Some(MarkdownDocumentState {
            name,
            path: absolute_path(path),
            text,
            linked_text,
            line_count,
            word_count,
            dirty: false,
        });
    }

    fn reload(&mut self) {
        if self.document.is_none() {
            return;
        }
        if self.document.as_ref().is_some_and(|doc| doc.dirty) {
            self.pending = Some(PendingAction::Reload);
            return;
        }
        self.reload_now();
    }

    fn reload_now(&mut self) {
        let Some(path) = self.document.as_ref().map(|doc| doc.path.clone()) else {
            return;
        };
        // Keep the current document if the file cannot be read, so its text is not lost.
        match std::fs::read(&path) {
            Ok(bytes) => {
                self.set_document(&path, &bytes);
                self.status = format!("Reloaded {}", path.display());
            }
            Err(e) => self.status = format!("Failed to reload {}: {e}", path.display()),
        }
    }

    fn save_document(&mut self, save_as: bool) {
        let outcome = {
            let Some(doc) = self.document.as_mut() else {
                return;
            };
            let path = if save_as {
                let mut dialog = rfd::FileDialog::new()
                    .add_filter("Markdown", MARKDOWN_EXTENSIONS)
                    .set_file_name(&doc.name);
                if let Some(folder) = doc.path.parent() {
                    dialog = dialog.set_directory(folder);
                }
                let Some(path) = dialog.save_file() else {
                    return;
                };
                path
            } else {
                doc.path.clone()
            };

            match std::fs::write(&path, &doc.text) {
                Ok(()) => {
                    let saved_path = absolute_path(&path);
                    doc.path = saved_path.clone();
                    doc.name = saved_path
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_else(|| saved_path.display().to_string());
                    doc.dirty = false;
                    doc.linked_text = autolink_bare_urls(&doc.text);
                    doc.line_count = doc.text.lines().count();
                    doc.word_count = doc.text.split_whitespace().count();
                    Ok(saved_path)
                }
                Err(e) => Err(format!("Failed to save {}: {e}", path.display())),
            }
        };

        match outcome {
            Ok(saved_path) => {
                self.status = format!("Saved {}", saved_path.display());
                self.note_opened_path(&saved_path);
                self.add_recent_file(&saved_path);
            }
            Err(error) => self.status = error,
        }
    }

    fn perform_pending(&mut self, action: PendingAction, ctx: &egui::Context) {
        match action {
            PendingAction::Open(path) => self.open_path_now(&path),
            PendingAction::Reload => self.reload_now(),
            PendingAction::Exit => {
                self.force_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn show_unsaved_dialog(&mut self, ctx: &egui::Context) {
        let Some(action) = self.pending.take() else {
            return;
        };
        let mut keep = true;
        let mut choice = None;
        egui::Window::new("Unsaved changes")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label("The document has unsaved changes.");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        choice = Some(true);
                    }
                    if ui.button("Discard").clicked() {
                        choice = Some(false);
                    }
                    if ui.button("Cancel").clicked() {
                        keep = false;
                    }
                });
            });
        match choice {
            Some(save) => {
                if save {
                    self.save_document(false);
                }
                let save_failed = save && self.document.as_ref().is_some_and(|doc| doc.dirty);
                if save_failed {
                    self.pending = Some(action);
                } else {
                    self.perform_pending(action, ctx);
                }
            }
            None => {
                if keep {
                    self.pending = Some(action);
                }
            }
        }
    }

    fn open_print_dialog(&mut self) {
        if self.document.is_none() {
            self.status = "Open a Markdown file before printing.".to_owned();
            return;
        }
        let (printer_list, default_printer) = list_printers();
        self.print_state = PrintState {
            selected_printer: default_printer
                .clone()
                .or_else(|| printer_list.first().cloned()),
            printer_list,
            default_printer,
            ..PrintState::default()
        };
        self.show_print = true;
    }

    fn submit_print_job(&mut self) -> Result<String, String> {
        let Some(doc) = &self.document else {
            return Err("Open a Markdown file before printing.".to_owned());
        };
        let copies = self.print_state.copies.max(1);
        let printer = self.print_state.selected_printer.clone();
        submit_print(printer.as_deref(), copies, &doc.text)?;
        Ok(match printer {
            Some(printer) => format!("Sent to {printer}"),
            None => "Sent to the default printer".to_owned(),
        })
    }

    fn show_print_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_print {
            return;
        }
        let Some(name) = self.document.as_ref().map(|doc| doc.name.clone()) else {
            self.show_print = false;
            return;
        };

        let mut open = self.show_print;
        let mut state = std::mem::take(&mut self.print_state);
        let mut print_clicked = false;
        let mut cancel_clicked = false;
        let mut refresh_clicked = false;

        egui::Window::new("Print")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_size([440.0, 240.0])
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.heading(&name);
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    ui.label("Printer:");
                    let selected_text = state
                        .selected_printer
                        .clone()
                        .unwrap_or_else(|| "Default printer".to_owned());
                    egui::ComboBox::from_id_salt("print_printer")
                        .selected_text(selected_text)
                        .width(220.0)
                        .show_ui(ui, |ui| {
                            if state.printer_list.is_empty() {
                                ui.label("No printers found");
                            }
                            for printer in &state.printer_list {
                                let label = match &state.default_printer {
                                    Some(default) if default == printer => {
                                        format!("{printer} (default)")
                                    }
                                    _ => printer.clone(),
                                };
                                ui.selectable_value(
                                    &mut state.selected_printer,
                                    Some(printer.clone()),
                                    label,
                                );
                            }
                        });
                    if ui.button("Refresh").clicked() {
                        refresh_clicked = true;
                    }
                });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label("Copies:");
                    ui.add(egui::DragValue::new(&mut state.copies).range(1..=99));
                });

                ui.add_space(8.0);
                ui.label("The document is printed as plain text.");

                if let Some(error) = &state.error {
                    ui.add_space(8.0);
                    ui.colored_label(ui.visuals().error_fg_color, error);
                }

                ui.add_space(12.0);
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Print").clicked() {
                        print_clicked = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel_clicked = true;
                    }
                });
            });

        self.print_state = state;

        if refresh_clicked {
            let (printer_list, default_printer) = list_printers();
            self.print_state.printer_list = printer_list;
            self.print_state.default_printer = default_printer.clone();
            let selection_valid = self
                .print_state
                .selected_printer
                .as_ref()
                .is_some_and(|selected| self.print_state.printer_list.contains(selected));
            if !selection_valid {
                self.print_state.selected_printer =
                    default_printer.or_else(|| self.print_state.printer_list.first().cloned());
            }
        }
        if cancel_clicked {
            open = false;
        }
        if print_clicked {
            match self.submit_print_job() {
                Ok(message) => {
                    self.status = message;
                    open = false;
                }
                Err(error) => {
                    self.print_state.error = Some(error);
                }
            }
        }
        self.show_print = open;
    }

    fn show_license_windows(&mut self, ctx: &egui::Context) {
        let mut list_open = self.show_license_list;
        let mut selected = None;

        if list_open {
            egui::Window::new("Third-Party Library Licenses")
                .open(&mut list_open)
                .collapsible(false)
                .resizable(true)
                .default_size([520.0, 520.0])
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(
                        "Third-party libraries used by this app are listed below.\n\
                         Select a library to read its license.",
                    );
                    ui.add_space(6.0);
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for (index, (name, _)) in LICENSE_ENTRIES.iter().enumerate() {
                                if ui.button(*name).clicked() {
                                    selected = Some(index);
                                }
                            }
                        });
                });

            self.show_license_list = list_open && selected.is_none();
            if let Some(index) = selected {
                self.selected_license = Some(index);
            }
        }

        let mut detail_open = self.selected_license.is_some();
        let mut close_detail = false;

        if let Some(index) = self.selected_license {
            let (name, text_index) = LICENSE_ENTRIES[index];
            let text = LICENSE_TEXTS[text_index];

            egui::Window::new(format!("License for {name}"))
                .open(&mut detail_open)
                .collapsible(false)
                .resizable(true)
                .default_size([760.0, 620.0])
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.heading(name);
                        if ui.button("Close").clicked() {
                            close_detail = true;
                        }
                    });
                    ui.add_space(6.0);
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.monospace(text);
                        });
                });

            if !detail_open || close_detail {
                self.selected_license = None;
                self.show_license_list = true;
            }
        }
    }
}

fn absolute_path(path: &Path) -> PathBuf {
    if let Ok(canonical) = path.canonicalize() {
        return canonical;
    }
    if path.is_absolute() {
        return path.to_path_buf();
    }
    std::env::current_dir()
        .map(|dir| dir.join(path))
        .unwrap_or_else(|_| path.to_path_buf())
}

fn encode_recent_files(paths: &[PathBuf]) -> String {
    paths
        .iter()
        .map(|path| encode_os_string(path.as_os_str()))
        .collect::<Vec<_>>()
        .join("\n")
}

fn decode_recent_files(value: &str, limit: usize) -> Vec<PathBuf> {
    value
        .lines()
        .filter_map(|line| decode_os_string(line).map(PathBuf::from))
        .take(clamp_recent_files_limit(limit))
        .collect()
}

fn decode_path(value: &str) -> Option<PathBuf> {
    decode_os_string(value).map(PathBuf::from)
}

fn clamp_recent_files_limit(limit: usize) -> usize {
    limit.min(MAX_RECENT_FILES_LIMIT)
}

fn recent_file_label(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

fn recent_files_menu_width(ui: &egui::Ui, labels: &[String]) -> f32 {
    let mut max_width = text_width(ui, "No recent files").max(text_width(ui, "Clear List"));
    for label in labels {
        max_width = max_width.max(text_width(ui, label));
    }
    let padding = ui.spacing().button_padding.x * 2.0 + 16.0;
    (max_width + padding).clamp(MIN_RECENT_FILES_MENU_WIDTH, MAX_RECENT_FILES_MENU_WIDTH)
}

fn text_width(ui: &egui::Ui, text: &str) -> f32 {
    let job = egui::text::LayoutJob::simple_singleline(
        text.to_owned(),
        egui::TextStyle::Button.resolve(ui.style()),
        egui::Color32::WHITE,
    );
    ui.ctx()
        .fonts_mut(|fonts| fonts.layout_job(job))
        .rect
        .width()
}

fn truncate_to_width(ui: &egui::Ui, text: &str, max_width: f32) -> String {
    let text: String = text.chars().take(MAX_RECENT_FILE_LABEL_CHARS).collect();
    if text_width(ui, &text) <= max_width {
        return text;
    }
    let mut truncated = String::new();
    for ch in text.chars() {
        let candidate = format!("{truncated}{ch}…");
        if text_width(ui, &candidate) > max_width {
            break;
        }
        truncated.push(ch);
    }
    format!("{truncated}…")
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        encoded.push(char::from_digit((byte >> 4) as u32, 16).unwrap_or('0'));
        encoded.push(char::from_digit((byte & 0x0f) as u32, 16).unwrap_or('0'));
    }
    encoded
}

fn decode_hex(value: &str) -> Option<Vec<u8>> {
    let bytes = value.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    let mut decoded = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.as_chunks::<2>().0 {
        let high = (pair[0] as char).to_digit(16)?;
        let low = (pair[1] as char).to_digit(16)?;
        decoded.push(((high << 4) | low) as u8);
    }
    Some(decoded)
}

#[cfg(unix)]
fn encode_os_string(value: &OsStr) -> String {
    use std::os::unix::ffi::OsStrExt;
    encode_hex(value.as_bytes())
}

#[cfg(unix)]
fn decode_os_string(value: &str) -> Option<OsString> {
    use std::os::unix::ffi::OsStringExt;
    let bytes = decode_hex(value)?;
    if bytes.is_empty() {
        None
    } else {
        Some(OsString::from_vec(bytes))
    }
}

#[cfg(windows)]
fn encode_os_string(value: &OsStr) -> String {
    use std::os::windows::ffi::OsStrExt;
    let mut encoded = String::new();
    for unit in value.encode_wide() {
        for shift in [12, 8, 4, 0] {
            encoded.push(char::from_digit(((unit >> shift) & 0x0f) as u32, 16).unwrap_or('0'));
        }
    }
    encoded
}

#[cfg(windows)]
fn decode_os_string(value: &str) -> Option<OsString> {
    use std::os::windows::ffi::OsStringExt;
    if value.len() % 4 != 0 {
        return None;
    }
    let mut units = Vec::with_capacity(value.len() / 4);
    for chunk in value.as_bytes().chunks_exact(4) {
        let mut unit = 0u16;
        for byte in chunk {
            let digit = (*byte as char).to_digit(16)? as u16;
            unit = (unit << 4) | digit;
        }
        units.push(unit);
    }
    if units.is_empty() {
        None
    } else {
        Some(OsString::from_wide(&units))
    }
}

#[cfg(not(any(unix, windows)))]
fn encode_os_string(value: &OsStr) -> String {
    encode_hex(value.to_string_lossy().as_bytes())
}

#[cfg(not(any(unix, windows)))]
fn decode_os_string(value: &str) -> Option<OsString> {
    String::from_utf8(decode_hex(value)?)
        .ok()
        .map(OsString::from)
}

fn font_definitions() -> egui::FontDefinitions {
    use egui::FontFamily;

    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "ubuntu_bold".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/fonts/Ubuntu-Bold.ttf"
        ))),
    );

    let mut bold_family = vec!["ubuntu_bold".to_owned()];
    if let Some(proportional) = fonts.families.get(&FontFamily::Proportional) {
        bold_family.extend(proportional.iter().cloned());
    }
    fonts.families.insert(
        FontFamily::Name(egui_commonmark::egui_commonmark_backend::misc::BOLD_FONT_FAMILY.into()),
        bold_family,
    );

    fonts
}

fn install_fonts(ctx: &egui::Context) {
    ctx.set_fonts(font_definitions());
}

fn file_uri_prefix(folder: &Path) -> String {
    let mut path = folder.to_string_lossy().replace('\\', "/");
    if !path.ends_with('/') {
        path.push('/');
    }
    if cfg!(windows) {
        format!("file:///{}", path.trim_start_matches('/'))
    } else {
        format!("file://{path}")
    }
}

fn autolink_bare_urls(text: &str) -> String {
    let mut output = String::with_capacity(text.len() + text.len() / 16);
    let mut fence: Option<(u8, usize)> = None;
    let mut in_indented_code = false;
    let mut previous_blank = true;

    for line in text.split_inclusive('\n') {
        let content = line.trim_end_matches(['\n', '\r']);
        let trimmed = content.trim_start();

        if let Some((ch, len)) = fence {
            output.push_str(line);
            let run = trimmed.bytes().take_while(|byte| *byte == ch).count();
            if run >= len && trimmed[run..].trim().is_empty() {
                fence = None;
            }
            continue;
        }

        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            let ch = trimmed.as_bytes()[0];
            let len = trimmed.bytes().take_while(|byte| *byte == ch).count();
            fence = Some((ch, len));
            output.push_str(line);
            continue;
        }

        if in_indented_code {
            if content.trim().is_empty() || content.starts_with("    ") || content.starts_with('\t')
            {
                output.push_str(line);
                previous_blank = content.trim().is_empty();
                continue;
            }
            in_indented_code = false;
        }

        if previous_blank && (content.starts_with("    ") || content.starts_with('\t')) {
            in_indented_code = true;
            output.push_str(line);
            previous_blank = content.trim().is_empty();
            continue;
        }

        if is_link_definition(trimmed) {
            output.push_str(line);
            previous_blank = false;
            continue;
        }

        output.push_str(&autolink_line(content));
        output.push_str(&line[content.len()..]);
        previous_blank = content.trim().is_empty();
    }
    output
}

fn is_link_definition(line: &str) -> bool {
    let Some(rest) = line.strip_prefix('[') else {
        return false;
    };
    matches!(rest.find("]:"), Some(close) if close > 0)
}

fn autolink_line(line: &str) -> String {
    let mut output = String::with_capacity(line.len());
    let mut in_code = false;
    let mut chars = line.char_indices().peekable();

    while let Some((index, ch)) = chars.next() {
        if ch == '`' {
            in_code = !in_code;
            output.push(ch);
            continue;
        }

        if !in_code && ch == 'h' {
            let rest = &line[index..];
            let scheme_len = if rest.starts_with("https://") {
                8
            } else if rest.starts_with("http://") {
                7
            } else {
                0
            };
            if scheme_len > 0 && output.chars().next_back().is_none_or(char::is_whitespace) {
                let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
                let url = trim_url_tail(&rest[..end]);
                if url.len() > scheme_len {
                    output.push('[');
                    output.push_str(url);
                    output.push_str("](");
                    output.push_str(url);
                    output.push(')');
                    while let Some((next_index, _)) = chars.peek() {
                        if *next_index < index + url.len() {
                            chars.next();
                        } else {
                            break;
                        }
                    }
                    continue;
                }
            }
        }

        output.push(ch);
    }
    output
}

fn trim_url_tail(url: &str) -> &str {
    let mut url = url.trim_end_matches(['\'', '"', '*']);
    loop {
        let before = url;
        url = url.trim_end_matches(['.', ',', ';', ':', '!', '?']);
        for (open, close) in [('(', ')'), ('[', ']'), ('{', '}')] {
            if url.ends_with(close) && url.matches(close).count() > url.matches(open).count() {
                url = &url[..url.len() - close.len_utf8()];
            }
        }
        if url == before {
            return url;
        }
    }
}

fn format_text(
    text: &str,
    start: usize,
    end: usize,
    action: FormatAction,
) -> (String, usize, usize) {
    let chars: Vec<char> = text.chars().collect();
    let start = start.min(chars.len());
    let end = end.min(chars.len()).max(start);

    match action {
        FormatAction::List | FormatAction::Heading => {
            let prefix = if action == FormatAction::List {
                "- "
            } else {
                "# "
            };
            let line_start = chars[..start]
                .iter()
                .rposition(|ch| *ch == '\n')
                .map_or(0, |index| index + 1);
            let line_end = chars[end..]
                .iter()
                .position(|ch| *ch == '\n')
                .map_or(chars.len(), |index| end + index);
            let mut output: String = chars[..line_start].iter().collect();
            let mut inserted = 0;
            let mut at_line_start = true;
            for ch in &chars[line_start..line_end] {
                if at_line_start && *ch != '\n' {
                    output.push_str(prefix);
                    inserted += prefix.chars().count();
                }
                output.push(*ch);
                at_line_start = *ch == '\n';
            }
            output.extend(chars[line_end..].iter());
            (output, line_start, line_end + inserted)
        }
        _ => {
            let (prefix, suffix, placeholder) = match action {
                FormatAction::Bold => ("**", "**", "bold"),
                FormatAction::Italic => ("*", "*", "italic"),
                FormatAction::Code => ("`", "`", "code"),
                FormatAction::Link => ("[", "](https://)", "link"),
                FormatAction::List | FormatAction::Heading => unreachable!(),
            };
            let selected = &chars[start..end];
            let leading = selected.iter().take_while(|ch| ch.is_whitespace()).count();
            let trailing = selected
                .iter()
                .rev()
                .take_while(|ch| ch.is_whitespace())
                .count()
                .min(selected.len() - leading);
            let core = &selected[leading..selected.len() - trailing];

            let inner: Vec<char> = if core.is_empty() {
                placeholder.chars().collect()
            } else {
                core.to_vec()
            };

            let mut output: String = chars[..start].iter().collect();
            output.extend(selected[..leading].iter());
            output.push_str(prefix);
            let inner_start = output.chars().count();
            output.extend(inner.iter());
            let inner_end = inner_start + inner.len();
            output.push_str(suffix);
            output.extend(selected[selected.len() - trailing..].iter());
            output.extend(chars[end..].iter());
            (output, inner_start, inner_end)
        }
    }
}

fn apply_format(ctx: &egui::Context, text: &mut String, action: FormatAction) -> bool {
    let id = egui::Id::unique(EDITOR_ID);
    let Some(mut state) = egui::text_edit::TextEditState::load(ctx, id) else {
        return false;
    };
    let Some(range) = state.cursor.char_range() else {
        return false;
    };
    let [a, b] = range.sorted_cursors();
    let (new_text, new_start, new_end) = format_text(text, a.index.0, b.index.0, action);
    *text = new_text;
    state.cursor.set_char_range(Some(CCursorRange::two(
        CCursor::new(new_start),
        CCursor::new(new_end),
    )));
    state.store(ctx, id);
    true
}

fn apply_text_scale(ui: &mut egui::Ui, scale: f32) {
    let mut style = (**ui.style()).clone();
    for font in style.text_styles.values_mut() {
        font.size = (font.size * scale).max(4.0);
    }
    ui.set_style(style);
}

impl eframe::App for MarkdownViewerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let mut open = false;
        let mut print = false;
        let mut reload = false;
        let mut save = false;
        let mut save_as = false;
        let mut toggle_edit = false;
        let mut zoom_in = false;
        let mut zoom_out = false;
        let mut zoom_reset = false;
        let mut format_action = None;

        ctx.input(|i| {
            if i.modifiers.command && i.key_pressed(egui::Key::O) {
                open = true;
            }
            if i.modifiers.command && i.key_pressed(egui::Key::P) {
                print = true;
            }
            if i.modifiers.command && i.key_pressed(egui::Key::R) {
                reload = true;
            }
            if i.modifiers.command && i.key_pressed(egui::Key::S) {
                if i.modifiers.shift {
                    save_as = true;
                } else {
                    save = true;
                }
            }
            if i.modifiers.command && i.key_pressed(egui::Key::E) {
                toggle_edit = true;
            }
            if i.modifiers.command
                && (i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals))
            {
                zoom_in = true;
            }
            if i.modifiers.command && i.key_pressed(egui::Key::Minus) {
                zoom_out = true;
            }
            if i.modifiers.command && i.key_pressed(egui::Key::Num0) {
                zoom_reset = true;
            }
        });

        let close_requested = ctx.input(|i| i.viewport().close_requested());
        if close_requested
            && !self.force_close
            && self.document.as_ref().is_some_and(|doc| doc.dirty)
            && self.pending.is_none()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending = Some(PendingAction::Exit);
        }

        let dropped = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .next()
        });

        if open {
            self.open_dialog();
        }
        if let Some(path) = dropped {
            self.open_path(&path);
        }
        if print {
            self.open_print_dialog();
        }
        if toggle_edit {
            self.show_edit = !self.show_edit;
        }
        if zoom_in {
            self.text_scale = (self.text_scale * TEXT_SCALE_STEP).min(MAX_TEXT_SCALE);
        }
        if zoom_out {
            self.text_scale = (self.text_scale / TEXT_SCALE_STEP).max(MIN_TEXT_SCALE);
        }
        if zoom_reset {
            self.text_scale = DEFAULT_TEXT_SCALE;
        }

        egui::Panel::top("menu_bar").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Open Markdown…").clicked() {
                        self.open_dialog();
                        ui.close();
                    }
                    let recent_files = self.recent_files.clone();
                    let labels = recent_files
                        .iter()
                        .map(|path| recent_file_label(path))
                        .collect::<Vec<_>>();
                    let mut selected_path = None;
                    let mut clear_recent = false;
                    ui.menu_button("Open Recent", |ui| {
                        let menu_width = recent_files_menu_width(ui, &labels);
                        ui.set_width_range(menu_width..=menu_width);
                        let text_max_width =
                            (menu_width - ui.spacing().button_padding.x * 2.0 - 12.0).max(48.0);
                        if recent_files.is_empty() {
                            ui.label("No recent files");
                        } else {
                            for (index, path) in recent_files.iter().enumerate() {
                                let label = truncate_to_width(ui, &labels[index], text_max_width);
                                if ui
                                    .button(label)
                                    .on_hover_text(path.display().to_string())
                                    .clicked()
                                {
                                    selected_path = Some(path.clone());
                                }
                            }
                            ui.separator();
                            if ui.button("Clear List").clicked() {
                                clear_recent = true;
                            }
                        }
                    });
                    if let Some(path) = selected_path {
                        self.open_path(&path);
                        ui.close();
                    }
                    if clear_recent {
                        self.recent_files.clear();
                        ui.close();
                    }
                    ui.separator();
                    let dirty = self.document.as_ref().is_some_and(|doc| doc.dirty);
                    let has_doc = self.document.is_some();
                    if ui.add_enabled(has_doc, egui::Button::new("Save")).clicked() {
                        save = true;
                        ui.close();
                    }
                    if ui
                        .add_enabled(has_doc, egui::Button::new("Save As…"))
                        .clicked()
                    {
                        save_as = true;
                        ui.close();
                    }
                    if ui.add_enabled(dirty, egui::Button::new("Revert")).clicked() {
                        reload = true;
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Reload").clicked() {
                        reload = true;
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Print…").clicked() {
                        self.open_print_dialog();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Settings").clicked() {
                        self.show_settings = true;
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Exit").clicked() {
                        if self.document.as_ref().is_some_and(|doc| doc.dirty) {
                            self.pending = Some(PendingAction::Exit);
                        } else {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        ui.close();
                    }
                });

                ui.menu_button("Help", |ui| {
                    if ui.button("Third-Party Licenses").clicked() {
                        if self.selected_license.is_some() {
                            self.status =
                                "Close the license details before opening the license list."
                                    .to_owned();
                        } else {
                            self.show_license_list = true;
                        }
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("About").clicked() {
                        self.show_about = true;
                        ui.close();
                    }
                });
            });
        });

        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Open…").clicked() {
                    self.open_dialog();
                }

                let has_doc = self.document.is_some();

                if ui
                    .add_enabled(has_doc, egui::Button::new("Reload"))
                    .on_hover_text("Reload the file from disk (Ctrl/Cmd+R)")
                    .clicked()
                {
                    reload = true;
                }

                ui.separator();

                if ui.selectable_label(!self.show_edit, "Rendered").clicked() {
                    self.show_edit = false;
                    if let Some(doc) = self.document.as_mut() {
                        doc.linked_text = autolink_bare_urls(&doc.text);
                    }
                }
                if ui.selectable_label(self.show_edit, "Edit").clicked() {
                    self.show_edit = true;
                }

                ui.separator();

                if ui
                    .add_enabled(has_doc, egui::Button::new("−"))
                    .on_hover_text("Zoom out")
                    .clicked()
                {
                    self.text_scale = (self.text_scale / TEXT_SCALE_STEP).max(MIN_TEXT_SCALE);
                }

                ui.label(format!("{:.0}%", self.text_scale * 100.0));

                if ui
                    .add_enabled(has_doc, egui::Button::new("+"))
                    .on_hover_text("Zoom in")
                    .clicked()
                {
                    self.text_scale = (self.text_scale * TEXT_SCALE_STEP).min(MAX_TEXT_SCALE);
                }

                if ui
                    .add_enabled(has_doc, egui::Button::new("Reset"))
                    .on_hover_text("Reset zoom (Ctrl/Cmd+0)")
                    .clicked()
                {
                    self.text_scale = DEFAULT_TEXT_SCALE;
                }
            });
        });

        if self.show_edit && self.document.is_some() {
            egui::Panel::top("edit_toolbar").show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (label, action, hint) in [
                        ("B", FormatAction::Bold, "Bold (wrap selection in **)"),
                        ("I", FormatAction::Italic, "Italic (wrap selection in *)"),
                        ("Code", FormatAction::Code, "Code (wrap selection in `)"),
                        ("Link", FormatAction::Link, "Link"),
                        ("List", FormatAction::List, "Prefix lines with - "),
                        ("Heading", FormatAction::Heading, "Prefix lines with # "),
                    ] {
                        if ui.button(label).on_hover_text(hint).clicked() {
                            format_action = Some(action);
                        }
                    }

                    ui.separator();

                    let dirty = self.document.as_ref().is_some_and(|doc| doc.dirty);
                    if ui
                        .add_enabled(dirty, egui::Button::new("Save"))
                        .on_hover_text("Save (Ctrl/Cmd+S)")
                        .clicked()
                    {
                        save = true;
                    }
                    if ui
                        .button("Save As…")
                        .on_hover_text("Save As (Ctrl/Cmd+Shift+S)")
                        .clicked()
                    {
                        save_as = true;
                    }
                    if ui
                        .add_enabled(dirty, egui::Button::new("Revert"))
                        .on_hover_text("Discard changes and reload from disk")
                        .clicked()
                    {
                        reload = true;
                    }
                });
            });
        }

        if let Some(action) = format_action {
            if let Some(doc) = self.document.as_mut() {
                if apply_format(&ctx, &mut doc.text, action) {
                    doc.dirty = true;
                }
            }
        }
        if save {
            self.save_document(false);
        }
        if save_as {
            self.save_document(true);
        }
        if reload {
            self.reload();
        }

        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                if self.document.as_ref().is_some_and(|doc| doc.dirty) {
                    ui.colored_label(ui.visuals().warn_fg_color, "●");
                }
                ui.label(&self.status);
                if let Some(doc) = &self.document {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(format!(
                            "{} lines · {} words",
                            doc.line_count, doc.word_count
                        ));
                    });
                }
            });
        });

        egui::CentralPanel::default().show(ui, |ui| {
            if self.document.is_none() {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        "Open a Markdown file (Open… or Ctrl/Cmd+O), drop one here, \
                         or pass a path as the first argument.",
                    );
                });
                return;
            }

            let Self {
                document,
                commonmark_cache,
                show_edit,
                text_scale,
                ..
            } = self;
            let Some(doc) = document else {
                return;
            };
            let uri_prefix = file_uri_prefix(doc.path.parent().unwrap_or(Path::new(".")));

            if *show_edit {
                egui::ScrollArea::vertical()
                    .id_salt("markdown_editor_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.scope(|ui| {
                            apply_text_scale(ui, *text_scale);
                            let response = ui.add(
                                egui::TextEdit::multiline(&mut doc.text)
                                    .id(egui::Id::unique(EDITOR_ID))
                                    .code_editor()
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(24),
                            );
                            if response.changed() {
                                doc.dirty = true;
                                doc.line_count = doc.text.lines().count();
                                doc.word_count = doc.text.split_whitespace().count();
                            }
                        });
                    });
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("markdown_view")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.scope(|ui| {
                            apply_text_scale(ui, *text_scale);
                            CommonMarkViewer::new()
                                .default_implicit_uri_scheme(uri_prefix)
                                .enable_scroll_to_heading(true)
                                .show(ui, commonmark_cache, &doc.linked_text);
                        });
                    });
            }
        });

        if self.show_about {
            let mut ok_clicked = false;
            egui::Window::new("About")
                .open(&mut self.show_about)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(&ctx, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.heading("Markdown Viewer");
                        ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                        ui.add_space(8.0);
                        ui.label("App is written by OpenCode, driven by Piotr");
                        ui.add_space(12.0);
                    });
                    if ui.button("OK").clicked() {
                        ok_clicked = true;
                    }
                });
            if ok_clicked {
                self.show_about = false;
            }
        }

        if self.show_settings {
            let mut limit = self.recent_files_limit;
            let mut remember_last_folder = self.remember_last_folder;
            let mut close_clicked = false;
            egui::Window::new("Settings")
                .open(&mut self.show_settings)
                .collapsible(false)
                .resizable(false)
                .default_size([420.0, 250.0])
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(&ctx, |ui| {
                    ui.heading("Recent files");
                    ui.add_space(8.0);
                    ui.label("Number of recent files to remember:");
                    ui.add(egui::Slider::new(&mut limit, 0..=MAX_RECENT_FILES_LIMIT));
                    ui.label("Set to 0 to disable the recent files list.");
                    ui.add_space(12.0);
                    ui.separator();
                    ui.heading("File dialog");
                    ui.add_space(8.0);
                    ui.checkbox(&mut remember_last_folder, "Remember last opened folder");
                    ui.label("Start each file dialog in the folder of the last file you opened.");
                    ui.add_space(12.0);
                    ui.separator();
                    if ui.button("Close").clicked() {
                        close_clicked = true;
                    }
                });
            if limit != self.recent_files_limit {
                self.set_recent_files_limit(limit);
            }
            if remember_last_folder != self.remember_last_folder {
                self.set_remember_last_folder(remember_last_folder);
            }
            if close_clicked {
                self.show_settings = false;
            }
        }

        self.show_print_dialog(&ctx);

        self.show_license_windows(&ctx);

        self.show_unsaved_dialog(&ctx);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string(RECENT_FILES_KEY, encode_recent_files(&self.recent_files));
        storage.set_string(RECENT_FILES_LIMIT_KEY, self.recent_files_limit.to_string());
        storage.set_string(
            REMEMBER_LAST_FOLDER_KEY,
            self.remember_last_folder.to_string(),
        );
        storage.set_string(
            LAST_OPENED_FOLDER_KEY,
            self.last_opened_folder
                .as_ref()
                .map(|folder| encode_os_string(folder.as_os_str()))
                .unwrap_or_default(),
        );
    }
}

#[cfg(unix)]
fn list_printers() -> (Vec<String>, Option<String>) {
    let output = Command::new("lpstat").arg("-a").output();
    let Ok(output) = output else {
        return (Vec::new(), None);
    };
    if !output.status.success() {
        return (Vec::new(), None);
    }
    let printers = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_owned)
        .collect();
    let default = Command::new("lpstat")
        .arg("-d")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| {
            let text = String::from_utf8_lossy(&output.stdout).into_owned();
            text.split_once(':')
                .map(|(_, name)| name.trim().to_owned())
                .filter(|name| !name.is_empty())
        });
    (printers, default)
}

#[cfg(unix)]
fn submit_print(printer: Option<&str>, copies: u32, text: &str) -> Result<(), String> {
    let dir = std::env::temp_dir();
    let path = dir.join(format!("md-viewer-print-{}.txt", std::process::id()));
    std::fs::write(&path, text)
        .map_err(|e| format!("Failed to write temporary file {}: {e}", path.display()))?;
    let mut command = Command::new("lp");
    command.arg(&path).arg("-n").arg(copies.to_string());
    if let Some(printer) = printer {
        command.arg("-d").arg(printer);
    }
    let output = command.output();
    let _ = std::fs::remove_file(&path);
    let output = output.map_err(|e| format!("Failed to run lp: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!("lp failed: {}", stderr.trim()))
    }
}

#[cfg(windows)]
fn list_printers() -> (Vec<String>, Option<String>) {
    let script = "Get-CimInstance Win32_Printer | ForEach-Object { \
                  if ($_.Default) { \"*$($_.Name)\" } else { $_.Name } }";
    let output = Command::new("powershell")
        .args(["-NoProfile", "-Command", script])
        .output();
    let Ok(output) = output else {
        return (Vec::new(), None);
    };
    if !output.status.success() {
        return (Vec::new(), None);
    }
    let mut printers = Vec::new();
    let mut default = None;
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let line = line.trim();
        if let Some(name) = line.strip_prefix('*') {
            default = Some(name.to_owned());
            printers.push(name.to_owned());
        } else if !line.is_empty() {
            printers.push(line.to_owned());
        }
    }
    (printers, default)
}

#[cfg(windows)]
fn submit_print(printer: Option<&str>, copies: u32, text: &str) -> Result<(), String> {
    let dir = std::env::temp_dir();
    let path = dir.join(format!("md-viewer-print-{}.txt", std::process::id()));
    std::fs::write(&path, text)
        .map_err(|e| format!("Failed to write temporary file {}: {e}", path.display()))?;

    let mut commands = Vec::new();
    for _ in 0..copies.max(1) {
        commands.push(format!(
            "Start-Process -Wait -FilePath '{}' -Verb Print{}",
            path.display(),
            printer
                .map(|printer| format!("To -ArgumentList '{}'", printer.replace('\'', "''")))
                .unwrap_or_default(),
        ));
    }
    let output = Command::new("powershell")
        .args(["-NoProfile", "-Command", &commands.join("; ")])
        .output();
    let _ = std::fs::remove_file(&path);
    let output = output.map_err(|e| format!("Failed to run PowerShell: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!("Printing failed: {}", stderr.trim()))
    }
}

#[cfg(not(any(unix, windows)))]
fn list_printers() -> (Vec<String>, Option<String>) {
    (Vec::new(), None)
}

#[cfg(not(any(unix, windows)))]
fn submit_print(_printer: Option<&str>, _copies: u32, _text: &str) -> Result<(), String> {
    Err("Printing is not supported on this platform.".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Drives the full app UI headlessly against a temporary Markdown file.
    struct UiHarness {
        app: MarkdownViewerApp,
        ctx: egui::Context,
        frame: eframe::Frame,
        path: PathBuf,
    }

    impl UiHarness {
        fn new(name: &str, text: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("md-viewer-test-{}-{name}.md", std::process::id()));
            std::fs::write(&path, text).unwrap();
            let ctx = egui::Context::default();
            ctx.set_fonts(font_definitions());
            Self {
                app: MarkdownViewerApp::new(Some(path.clone()), Vec::new(), 0, false, None),
                ctx,
                frame: eframe::Frame::_new_kittest(),
                path,
            }
        }

        fn text(&self) -> &str {
            &self.app.document.as_ref().expect("document is open").text
        }

        fn edit(&mut self, text: &str) {
            let doc = self.app.document.as_mut().expect("document is open");
            doc.text = text.to_owned();
            doc.dirty = true;
        }

        /// Runs one frame and returns every painted text with its position.
        fn run(&mut self, events: Vec<egui::Event>) -> Vec<(String, egui::Rect)> {
            fn collect(shape: &egui::Shape, texts: &mut Vec<(String, egui::Rect)>) {
                match shape {
                    egui::Shape::Text(text) => texts.push((
                        text.galley.text().to_owned(),
                        text.galley.rect.translate(text.pos.to_vec2()),
                    )),
                    egui::Shape::Vec(shapes) => {
                        shapes.iter().for_each(|shape| collect(shape, texts));
                    }
                    _ => {}
                }
            }

            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1100.0, 800.0),
                )),
                events,
                ..Default::default()
            };
            let Self {
                app, ctx, frame, ..
            } = self;
            let mut output = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, frame));
            output.textures_delta.clear();
            let mut texts = Vec::new();
            for clipped in &output.shapes {
                collect(&clipped.shape, &mut texts);
            }
            texts
        }

        fn click(&mut self, label: &str) {
            // New windows need a sizing frame before they are painted.
            self.run(Vec::new());
            let texts = self.run(Vec::new());
            let pos = texts
                .iter()
                .find(|(text, _)| text == label)
                .unwrap_or_else(|| panic!("no {label:?} in {texts:?}"))
                .1
                .center();
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            self.run(vec![egui::Event::PointerMoved(pos)]);
            self.run(vec![button(true)]);
            self.run(vec![button(false)]);
        }
    }

    impl Drop for UiHarness {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    #[test]
    fn reload_button_rereads_file_from_disk() {
        let mut ui = UiHarness::new("reload", "old");
        std::fs::write(&ui.path, "new content").unwrap();
        ui.click("Reload");
        assert_eq!(ui.text(), "new content");
        assert!(ui.app.status.starts_with("Reloaded "));
        let texts = ui.run(Vec::new());
        assert!(texts.iter().any(|(text, _)| text.contains("new content")));
    }

    #[test]
    fn reload_button_is_disabled_without_document() {
        let mut ui = UiHarness::new("no-document", "old");
        ui.app.document = None;
        let status = ui.app.status.clone();
        ui.click("Reload");
        assert!(ui.app.document.is_none());
        assert_eq!(ui.app.status, status);
    }

    #[test]
    fn reload_asks_before_discarding_unsaved_changes() {
        let mut ui = UiHarness::new("unsaved", "old");
        ui.edit("edited");
        std::fs::write(&ui.path, "new").unwrap();

        ui.click("Reload");
        assert_eq!(ui.text(), "edited");
        ui.click("Cancel");
        assert!(ui.app.pending.is_none());
        assert_eq!(ui.text(), "edited");

        ui.click("Reload");
        ui.click("Discard");
        assert!(ui.app.pending.is_none());
        assert_eq!(ui.text(), "new");
    }

    #[test]
    fn failed_reload_keeps_the_document() {
        let mut ui = UiHarness::new("missing", "old");
        std::fs::remove_file(&ui.path).unwrap();
        ui.click("Reload");
        assert_eq!(ui.text(), "old");
        assert!(ui.app.status.starts_with("Failed to reload "));
    }

    #[test]
    fn hex_roundtrip() {
        let bytes = b"md-viewer \xf0\x9f\x93\x84";
        assert_eq!(
            decode_hex(&encode_hex(bytes)).as_deref(),
            Some(bytes.as_slice())
        );
        assert_eq!(decode_hex("abc"), None);
        assert_eq!(decode_hex("zz"), None);
    }

    #[test]
    fn os_string_roundtrip() {
        let value = OsStr::new("/tmp/Ünïcode path/file.md");
        assert_eq!(
            decode_os_string(&encode_os_string(value)).as_deref(),
            Some(value)
        );
    }

    #[test]
    fn recent_files_roundtrip_respects_limit() {
        let paths = vec![
            PathBuf::from("/a/one.md"),
            PathBuf::from("/b/two.md"),
            PathBuf::from("/c/three.md"),
        ];
        let encoded = encode_recent_files(&paths);
        assert_eq!(decode_recent_files(&encoded, 100), paths);
        assert_eq!(decode_recent_files(&encoded, 2), paths[..2].to_vec());
    }

    #[test]
    fn recent_files_limit_is_clamped() {
        assert_eq!(clamp_recent_files_limit(0), 0);
        assert_eq!(
            clamp_recent_files_limit(MAX_RECENT_FILES_LIMIT + 10),
            MAX_RECENT_FILES_LIMIT
        );
    }

    #[test]
    fn file_uri_prefix_points_at_folder() {
        let prefix = file_uri_prefix(Path::new("/tmp/docs"));
        assert!(prefix.starts_with("file://"));
        assert!(prefix.ends_with('/'));
    }

    #[test]
    fn autolinks_bare_urls() {
        assert_eq!(
            autolink_bare_urls("See https://example.com/page for details"),
            "See [https://example.com/page](https://example.com/page) for details"
        );
        assert_eq!(
            autolink_bare_urls("projekt: https://www.printables.com/model/70577-box/files\n"),
            "projekt: [https://www.printables.com/model/70577-box/files](https://www.printables.com/model/70577-box/files)\n"
        );
        assert_eq!(
            autolink_bare_urls("http://example.com"),
            "[http://example.com](http://example.com)"
        );
    }

    #[test]
    fn does_not_autolink_inside_code_or_links() {
        assert_eq!(
            autolink_bare_urls("`https://example.com`"),
            "`https://example.com`"
        );
        assert_eq!(
            autolink_bare_urls("```\nhttps://example.com\n```\n"),
            "```\nhttps://example.com\n```\n"
        );
        assert_eq!(
            autolink_bare_urls("[label](https://example.com)"),
            "[label](https://example.com)"
        );
        assert_eq!(
            autolink_bare_urls("[label]: https://example.com"),
            "[label]: https://example.com"
        );
        assert_eq!(
            autolink_bare_urls("<https://example.com>"),
            "<https://example.com>"
        );
    }

    #[test]
    fn trims_trailing_url_punctuation() {
        assert_eq!(
            autolink_bare_urls("Go to https://example.com, then back."),
            "Go to [https://example.com](https://example.com), then back."
        );
        assert_eq!(
            autolink_bare_urls("See https://en.wikipedia.org/wiki/Foo_(bar)."),
            "See [https://en.wikipedia.org/wiki/Foo_(bar)](https://en.wikipedia.org/wiki/Foo_(bar))."
        );
    }

    #[test]
    fn wraps_selection_with_markers() {
        assert_eq!(
            format_text("hello world", 0, 5, FormatAction::Bold),
            ("**hello** world".to_owned(), 2, 7)
        );
        assert_eq!(
            format_text("hello world", 6, 11, FormatAction::Code),
            ("hello `world`".to_owned(), 7, 12)
        );
        assert_eq!(
            format_text("[label](https://example.com)", 1, 6, FormatAction::Italic),
            ("[*label*](https://example.com)".to_owned(), 2, 7)
        );
    }

    #[test]
    fn inserts_placeholder_for_empty_selection() {
        let (text, start, end) = format_text("hello", 0, 0, FormatAction::Italic);
        assert_eq!(text, "*italic*hello");
        assert_eq!(&text[start..end], "italic");
    }

    #[test]
    fn keeps_whitespace_outside_markers() {
        assert_eq!(
            format_text("some bold text", 5, 10, FormatAction::Bold),
            ("some **bold** text".to_owned(), 7, 11)
        );
        assert_eq!(
            format_text("foo\nbar\n", 0, 8, FormatAction::Bold),
            ("**foo\nbar**\n".to_owned(), 2, 9)
        );
        assert_eq!(
            format_text("x  y z", 1, 5, FormatAction::Bold),
            ("x  **y** z".to_owned(), 5, 6)
        );
    }

    #[test]
    fn prefixes_selected_lines() {
        assert_eq!(
            format_text("one\ntwo\n", 0, 0, FormatAction::List).0,
            "- one\ntwo\n"
        );
        assert_eq!(
            format_text("one\ntwo\n", 0, 7, FormatAction::Heading).0,
            "# one\n# two\n"
        );
    }

    #[test]
    fn bold_family_uses_a_different_face() {
        use egui::epaint::text::{Fonts, TextOptions};
        use egui::{FontFamily, FontId};

        let mut fonts = Fonts::new(TextOptions::default(), font_definitions());
        let mut view = fonts.with_pixels_per_point(1.0);
        let text = "Oryginalny".to_owned();
        let regular = view.layout_no_wrap(
            text.clone(),
            FontId::new(16.0, FontFamily::Proportional),
            egui::Color32::WHITE,
        );
        let bold = view.layout_no_wrap(
            text,
            FontId::new(
                16.0,
                FontFamily::Name(
                    egui_commonmark::egui_commonmark_backend::misc::BOLD_FONT_FAMILY.into(),
                ),
            ),
            egui::Color32::WHITE,
        );
        assert!(bold.size().x > 0.0);
        assert_ne!(regular.size().x, bold.size().x);
    }

    #[test]
    fn strong_text_renders_with_bold_family() {
        use egui::epaint::text::FontFamily;

        fn collect_families(shape: &egui::Shape, families: &mut Vec<FontFamily>) {
            match shape {
                egui::Shape::Text(text) => {
                    for section in &text.galley.job.sections {
                        families.push(section.format.font_id.family.clone());
                    }
                }
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        collect_families(shape, families);
                    }
                }
                _ => {}
            }
        }

        let ctx = egui::Context::default();
        ctx.set_fonts(font_definitions());
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            ..Default::default()
        };

        let mut families = Vec::new();
        let mut output = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let mut cache = CommonMarkCache::default();
                CommonMarkViewer::new().show(ui, &mut cache, "normal **Oryginalny** normal");
            });
        });
        output.textures_delta.clear();
        for clipped in &output.shapes {
            collect_families(&clipped.shape, &mut families);
        }

        assert!(
            families
                .iter()
                .any(|family| matches!(family, FontFamily::Name(name) if name.as_ref() == "bold")),
            "no bold font family in rendered galleys: {families:?}"
        );
    }
}
