//! The part of the editor that does not need a window. How the files are is in `openguitest_formats`.

#[macro_use]
extern crate openguitest_formats;

pub mod agents;
pub mod export;
pub mod frame;
pub mod guide;
pub mod health;
pub mod icons;
pub mod inspect;
pub mod install;
pub mod log;
pub mod opened;
pub mod processes;
pub mod runner;
pub mod search;
pub mod session;
pub mod settings;
pub mod engines;
pub mod tagged;
pub mod tclog;
pub mod trace;
pub mod updates;

pub use openguitest_formats::{apps, around, code, complete, convert, create, dbtable, describe, edit, events, gherkin, healed, invent, keys, keyword, lang, languages, lists, mapping, namemap, nodes, objects, pdf, properties, regions, rename, rows, script, spreadsheet, steps, suite, syntax, table, xml, xmls};
