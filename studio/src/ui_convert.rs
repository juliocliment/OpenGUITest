//! The window that appears when what is opened is of TestComplete 11 or earlier: it converts a copy, says what has been done, and opens it.

use super::*;
use openguitest_studio::convert::{self, Report};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// What is being converted, from the question to what has been done.
pub(super) struct Converting {
    from: PathBuf,
    to: String,
    work: Option<Receiver<Result<Report, String>>>,
    done: Option<Report>,
    error: Option<String>,
}

/// A folder next to that of the suite, that does not exist yet.
fn beside(from: &Path) -> PathBuf {
    let home = from.parent().unwrap_or(Path::new(""));
    let name = home.file_name().map_or_else(|| name_of(from), |n| n.to_string_lossy().into());
    let place = home.parent().unwrap_or(home);
    (1..).map(|n| place.join(if n == 1 { format!("{name}-converted") } else { format!("{name}-converted-{n}") })).find(|p| !p.exists()).unwrap_or_default()
}

impl Studio {
    /// Offers to convert what could not be opened, if it is old. A project goes with its suite.
    pub(super) fn offer_to_convert(&mut self, file: &Path) -> bool {
        if !convert::is_old_file(file) {
            return false;
        }
        let from = convert::suite_of(file).unwrap_or_else(|| file.into());
        self.message = None;
        self.converting = Some(Converting { to: beside(&from).display().to_string(), from, work: None, done: None, error: None });
        true
    }

    pub(super) fn convert_window(&mut self, ctx: &egui::Context) {
        let Some(mut c) = self.converting.take() else { return };
        if let Some(work) = &c.work {
            match work.try_recv() {
                Err(TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(200)),
                got => {
                    c.work = None;
                    match got.unwrap_or_else(|_| Err(t!("The copy could not be made").into())) {
                        Ok(r) => c.done = Some(r),
                        Err(e) => c.error = Some(e),
                    }
                }
            }
        }
        let busy = c.work.is_some();
        let (mut close, mut go, mut open) = (false, false, false);
        let name = name_of(&c.from);
        let (title, about) = match &c.done {
            Some(r) if r.whole() => (tf!("{} has been converted", name), tf!("The copy has {} files, and {} are in the new format", r.files, r.converted.len())),
            Some(r) => (tf!("{} has been converted in part", name), tf!("The copy has {} files, and {} are in the new format. Below is what it lacks", r.files, r.converted.len())),
            None => (tf!("Convert {}", name), t!("TestComplete 11 or an earlier version wrote it, in another format. A copy of its folder can be converted to that of now; the original does not change").to_string()),
        };
        let shade = if c.done.as_ref().is_some_and(|r| !r.whole()) { look().warn } else { look().accent };
        let (_, leave) = dialog_ui::dialog(ctx, "convert", 640.0, dialog_ui::Head { icon: icon::SUITE, shade, title: &title, about: &about }, |ui| {
            if let Some(r) = &c.done {
                Frame::new().fill(look().back).corner_radius(6.0).inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ScrollArea::vertical().id_salt("converted").max_height(18.0 * ROW).auto_shrink([false, true]).show(ui, |ui| {
                        // What is missing is what has to be known: what went well is at the end.
                        let mut parts = r.told();
                        parts.rotate_left(usize::from(!r.converted.is_empty()));
                        for (title, lines) in parts {
                            ui.label(RichText::new(format!("{title} ({})", lines.len())).color(look().strong));
                            for l in lines {
                                ui.add(egui::Label::new(RichText::new(l).small().color(look().dim)).wrap());
                            }
                            ui.add_space(8.0);
                        }
                    });
                });
            } else {
                dialog_ui::label(ui, t!("Folder for the copy"));
                ui.add_enabled_ui(!busy, |ui| {
                    let near = PathBuf::from(&c.to);
                    lists_ui::with_button(ui, &mut c.to, || files::choose_folder(t!("Folder for the copy"), near.ancestors().find(|f| f.is_dir())));
                });
                dialog_ui::note(ui, t!("It has to be new or empty. Everything in the folder of the suite is copied to it"));
                if busy {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(t!("Converting…")).color(look().dim));
                    });
                }
            }
            if let Some(e) = &c.error {
                ui.add_space(6.0);
                ui.add(egui::Label::new(RichText::new(e).color(look().bad)).wrap());
            }
            dialog_ui::foot(ui, |_| {}, |ui| {
                if c.done.is_some() {
                    open = ui.add(dialog_ui::main(t!("Open the copy"))).clicked();
                    close = ui.add(dialog_ui::other(t!("Close¦button"))).clicked();
                } else {
                    go = ui.add_enabled(!busy && !c.to.trim().is_empty(), dialog_ui::main(t!("Convert a copy"))).clicked();
                    close = ui.add_enabled(!busy, dialog_ui::other(t!("Cancel"))).clicked();
                }
            });
        });
        if go {
            let (send, receive) = channel();
            let (from, to, ctx) = (c.from.clone(), PathBuf::from(c.to.trim()), ctx.clone());
            std::thread::spawn(move || {
                let _ = send.send(convert::convert(&from, &to, &mut openguitest_studio::session::new_id));
                ctx.request_repaint();
            });
            (c.work, c.error) = (Some(receive), None);
        }
        match &c.done {
            Some(r) if open => self.open_file(r.written.clone()),
            _ if close || leave && !busy => {}
            _ => self.converting = Some(c),
        }
    }
}
