//! The rows of the files that feed a test: how a CSV is cut, and which sheets and columns there are to choose from.

use crate::keyword::{Data, Origin};
use crate::spreadsheet;
use crate::xml::read_text;
use std::path::Path;

/// The separator of a CSV that does not say it: the one that is more times in its first line.
pub fn separator_of(text: &str) -> char {
    let head = text.lines().next().unwrap_or("");
    [',', ';', '\t'].into_iter().max_by_key(|s| (head.matches(*s).count(), *s == ',')).unwrap_or(',')
}

/// Rows and fields of a CSV. One between quotes may have separators, new lines and, twice, quotes. `united`, several separators together are only one.
pub fn fields(text: &str, separators: &str, united: bool, quote: Option<char>) -> Vec<Vec<String>> {
    let (mut out, mut row, mut field, mut quoted) = (Vec::new(), Vec::new(), String::new(), false);
    let mut all = text.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = all.next() {
        match c {
            c if Some(c) == quote && quoted && all.peek() == Some(&c) => {
                all.next();
                field.push(c);
            }
            c if Some(c) == quote => quoted = !quoted,
            c if separators.contains(c) && !quoted => {
                while united && all.peek().is_some_and(|n| separators.contains(*n)) {
                    all.next();
                }
                row.push(std::mem::take(&mut field));
            }
            '\r' if !quoted => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut field));
                out.push(std::mem::take(&mut row));
            }
            c => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        out.push(row);
    }
    out.retain(|r| r.len() > 1 || r.iter().any(|f| !f.is_empty()));
    out
}

/// Names of the sheets of an Excel file, as TestComplete stores them: with a `$` at the end.
pub fn sheets(file: &Path) -> Result<Vec<String>, String> {
    Ok(spreadsheet::read(file)?.into_iter().map(|s| format!("{}$", s.name)).collect())
}

/// Names of the columns of a file; those of a database are only known by asking it.
pub fn columns(file: &Path, data: &Data) -> Result<Vec<String>, String> {
    first(file, data, 0).map(|f| f.0)
}

/// Names of the columns of a file and, as text, its first rows.
pub fn first(file: &Path, data: &Data, count: usize) -> Result<(Vec<String>, Vec<Vec<String>>), String> {
    let numbered = |n: usize| (1..=n).map(|i| format!("F{i}")).collect::<Vec<_>>();
    match &data.from {
        Origin::Csv(how) => {
            let text = read_text(file)?;
            let separators = if how.separators.is_empty() { separator_of(&text).to_string() } else { how.separators.clone() };
            // Its first lines are enough. One more than asked for, and enough to know how wide it is without names.
            let head: String = text.split_inclusive('\n').take(count.max(49) + 1).collect();
            let mut all = fields(&head, &separators, how.united, how.quote);
            let names = match all.first() {
                Some(first) if how.header => first.iter().map(|c| c.trim().to_string()).collect(),
                _ => numbered(all.iter().map(Vec::len).max().unwrap_or(0)),
            };
            if how.header && !all.is_empty() {
                all.remove(0);
            }
            all.truncate(count);
            Ok((names, all))
        }
        Origin::Sheet { name, header } => {
            let all = spreadsheet::read(file)?;
            let wanted = name.trim_matches('\'').trim_end_matches('$');
            let sheet = all.iter().find(|s| s.name.eq_ignore_ascii_case(wanted)).ok_or_else(|| tf!("{} does not have the sheet {}", file.display(), wanted))?;
            let (top, bottom, left, right) = sheet.used();
            let row = |r: usize| (left..=right).map(|c| sheet.value(r, c).shown()).collect::<Vec<_>>();
            let names = if *header { row(top).into_iter().enumerate().map(|(i, t)| if t.is_empty() { format!("F{}", i + 1) } else { t }).collect() } else { numbered(right + 1 - left) };
            let begin = top + usize::from(*header);
            Ok((names, (begin..=bottom).take(count).map(row).collect()))
        }
        _ => Ok((vec![], vec![])),
    }
}
