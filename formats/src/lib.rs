//! What the runner and the editor share: how the files of TestComplete are, to read them and to change
//! them. It knows neither of them.

/// Name of the product, for what it leaves in Windows: the pipe of the agent and the turn of the runs. The programs go without it.
pub const NAME: &str = "openguitest";

#[macro_use]
pub mod lang;

pub mod apps;
pub mod around;
pub mod code;
pub mod complete;
pub mod convert;
pub mod create;
pub mod dbtable;
pub mod describe;
pub mod edit;
pub mod events;
pub mod gherkin;
pub mod healed;
pub mod images;
pub mod ini;
pub mod invent;
pub mod kept;
pub mod to_script;
pub mod keys;
pub mod keyword;
pub mod languages;
pub mod lists;
pub mod mapping;
pub mod members;
pub mod namemap;
pub mod names;
pub mod nodes;
pub mod objects;
pub mod pdf;
pub mod properties;
pub mod regions;
pub mod rename;
pub mod rows;
pub mod script;
pub mod secrets;
pub mod spreadsheet;
pub mod steps;
pub mod stops;
pub mod suite;
pub mod syntax;
pub mod table;
pub mod tags;
pub mod xml;
pub mod xmls;
