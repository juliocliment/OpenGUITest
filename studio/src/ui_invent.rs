//! The window that makes up the rows of a CSV file: which columns, what each one has, how many rows and the seed that gives always the same ones.

use super::*;
use openguitest_studio::invent::{self, Column as Made, Sort};

/// More than these would take long to see, and to go through.
const MOST: usize = 100_000;
const SEEN: usize = 8;

pub(super) struct Making {
    pub name: String,
    pub columns: Vec<Made>,
    pub count: String,
    pub seed: String,
    /// The first rows, or what is wrong, of what there was when they were made.
    seen: Option<(Vec<Made>, String, String, Result<Vec<Vec<String>>, String>)>,
    pub error: Option<String>,
}

fn called(s: Sort) -> (&'static str, &'static str) {
    match s {
        Sort::Count => (t!("Number of the row"), t!("1, 2, 3… beginning with this one")),
        Sort::Int => (t!("Whole number"), t!("Between two, both included")),
        Sort::Decimal => (t!("Decimal"), t!("Between two, with as many decimals as they have")),
        Sort::Date => (t!("Date"), t!("Between two, written as the first one: 2026-12-31, 31/12/2026 or 12/31/2026")),
        Sort::FirstName => (t!("First name"), ""),
        Sort::LastName => (t!("Last name"), ""),
        Sort::FullName => (t!("Whole name"), t!("With the first name and the last name of the same row")),
        Sort::Email => (t!("Email"), t!("With the names of its row, and different in each one. They are of example.com, that belongs to nobody")),
        Sort::Code => (t!("Code"), t!("A letter for each A, a digit for each #, and the rest as it is")),
        Sort::One => (t!("One of a list"), t!("The texts, separated by |")),
        Sort::Bool => (t!("Yes or no"), t!("True or False")),
    }
}

impl Making {
    pub fn new(name: String) -> Making {
        let columns = [("Id", Sort::Count), ("Name", Sort::FullName), ("Email", Sort::Email)].map(|(n, s)| Made::new(n, s)).into();
        Making { name, columns, count: "20".into(), seed: "1".into(), seen: None, error: None }
    }

    fn numbers(&self) -> Result<(usize, u64), String> {
        let count = self.count.trim().parse().ok().filter(|n| (1..=MOST).contains(n)).ok_or_else(|| tf!("the number of rows has to be from 1 to {MOST}"; MOST = MOST))?;
        Ok((count, self.seed.trim().parse().map_err(|_| t!("the seed is a whole number"))?))
    }

    /// The whole file.
    fn text(&self) -> Result<String, String> {
        let (count, seed) = self.numbers()?;
        Ok(invent::csv(&self.columns, &invent::rows(&self.columns, count, seed)?))
    }

    fn look(&mut self) {
        if self.seen.as_ref().is_none_or(|s| s.0 != self.columns || s.1 != self.count || s.2 != self.seed) {
            let rows = self.numbers().and_then(|(count, seed)| invent::rows(&self.columns, count.min(SEEN), seed));
            self.seen = Some((self.columns.clone(), self.count.clone(), self.seed.clone(), rows));
        }
    }

    /// Shows it. The file when it is accepted, nothing when it is left, and itself while it goes on.
    pub fn window(mut self, ctx: &egui::Context, folder: &Path) -> Result<Option<PathBuf>, Making> {
        self.look();
        let (mut accept, mut cancel, mut gone) = (false, false, None);
        let head = dialog_ui::Head { icon: icon::TABLE, shade: look().good, title: t!("Made-up data"), about: t!("They go to a CSV file next to the test. The same seed gives the same rows again") };
        let (_, leave) = dialog_ui::dialog(ctx, "invent", 860.0, head, |ui| {
            let field = |ui: &mut Ui, text: &mut String, id: (&str, usize), width: f32| ui.add(TextEdit::singleline(text).id(egui::Id::unique(("invent", id))).desired_width(width));
            ui.horizontal(|ui| {
                for (name, text, id, width) in [(t!("File"), &mut self.name, "file", 220.0), (t!("Rows"), &mut self.count, "rows", 70.0), (t!("Seed"), &mut self.seed, "seed", 90.0)] {
                    ui.label(RichText::new(name).color(look().dim));
                    field(ui, text, (id, 0), width);
                    ui.add_space(8.0);
                }
            });
            ui.add_space(8.0);
            let last = self.columns.len() == 1;
            ScrollArea::vertical().id_salt("columns").max_height(240.0).auto_shrink([false, true]).show(ui, |ui| {
                for (i, c) in self.columns.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        field(ui, &mut c.name, ("name", i), 150.0);
                        let was = c.sort;
                        ComboBox::from_id_salt(("sort", i)).selected_text(called(c.sort).0).width(150.0).show_ui(ui, |ui| {
                            for s in Sort::ALL {
                                ui.selectable_value(&mut c.sort, s, called(s).0).on_hover_text(called(s).1);
                            }
                        });
                        if c.sort != was {
                            *c = Made::new(&c.name, c.sort);
                        }
                        if c.sort.has_limits() || c.sort == Sort::Count {
                            field(ui, &mut c.from, ("from", i), 100.0).on_hover_text(called(c.sort).1);
                        }
                        if c.sort.has_limits() {
                            ui.label(RichText::new(t!("to¦limit")).color(look().dim));
                            field(ui, &mut c.to, ("to", i), 100.0).on_hover_text(called(c.sort).1);
                        }
                        if matches!(c.sort, Sort::Code | Sort::One) {
                            field(ui, &mut c.text, ("text", i), 260.0).on_hover_text(called(c.sort).1);
                        }
                        if theme::small_tool(ui, icon::CLOSE, t!("Remove the column"), !last) {
                            gone = Some(i);
                        }
                    });
                }
            });
            if ui.add(theme::button(icon::ADD, t!("Another column"))).clicked() {
                let name = (self.columns.len() + 1..).map(|n| tf!("Column{n}"; n = n)).find(|n| !self.columns.iter().any(|c| c.name.eq_ignore_ascii_case(n))).unwrap();
                self.columns.push(Made::new(&name, Sort::Int));
            }
            let wrong = match self.seen.as_ref().map(|s| &s.3) {
                Some(Ok(rows)) => {
                    dialog_ui::label(ui, t!("First rows"));
                    data_ui::shown(ui, &self.columns.iter().map(|c| c.name.clone()).collect::<Vec<_>>(), rows);
                    None
                }
                Some(Err(e)) => Some(e),
                None => None,
            };
            if let Some(e) = self.error.as_ref().or(wrong) {
                ui.add_space(6.0);
                ui.label(RichText::new(e).color(look().bad));
            }
            let ready = wrong.is_none();
            dialog_ui::foot(ui, |_| {}, |ui| {
                accept = ui.add_enabled(ready, dialog_ui::main(t!("Create"))).clicked();
                cancel = ui.add(dialog_ui::other(t!("Cancel"))).clicked();
            });
        });
        if let Some(i) = gone {
            self.columns.remove(i);
        }
        if accept {
            let made = openguitest_studio::lists::valid_name(t!("file"), &self.name).and_then(|name| {
                let file = folder.join(format!("{name}.csv"));
                let text = self.text()?;
                // Never over another one: it may be what other tests use.
                use std::io::Write;
                let written = std::fs::File::create_new(&file).and_then(|mut f| f.write_all(text.as_bytes()));
                written.map(|()| file.clone()).map_err(|e| if e.kind() == std::io::ErrorKind::AlreadyExists { tf!("{} already exists", file.display()) } else { format!("{}: {e}", file.display()) })
            });
            match made {
                Ok(file) => return Ok(Some(file)),
                Err(e) => self.error = Some(e),
            }
        }
        if cancel || leave { Ok(None) } else { Err(self) }
    }
}
