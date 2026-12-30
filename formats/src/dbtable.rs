//! The rows of a database that `Database Table Checkpoint` compares with (`.tcDB`, `DBTables.X`). Each one is a `.tcBTable`, that says nothing, and its data are next to it, in another file with
//! the same name and `.dbt` after it: where they come from, which columns and rows there were and which columns tell one row from another.

use crate::xml::escape;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DbTable {
    pub name: String,
    pub connection: String,
    /// The user that goes apart from the connection, when there is one.
    pub login: String,
    /// The text of a query, and not the name of a table.
    pub query: bool,
    pub source: String,
    pub columns: Vec<Column>,
    /// Only these many rows are compared.
    pub only: Option<usize>,
    pub rows: Vec<Vec<Cell>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub name: String,
    pub key: bool,
}

/// What there was in a place, as it is written.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub sort: Sort,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sort {
    Null,
    Integer,
    Double,
    Date,
    Boolean,
    Text,
}

impl Sort {
    /// As TestComplete calls it in its messages.
    pub fn name(self) -> &'static str {
        match self { Sort::Null => "Null", Sort::Integer => "Integer", Sort::Double => "Double", Sort::Date => "Date", Sort::Boolean => "Boolean", Sort::Text => "String" }
    }
}

/// The file with the data of one.
pub fn data(table: &Path) -> PathBuf {
    let mut name = table.as_os_str().to_owned();
    name.push(".dbt");
    name.into()
}

/// What goes in the `.tcBTable`.
pub fn new_table() -> &'static str {
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Root signature=\"{AEC89722-C97A-47DA-A2FA-3FC4C3ADCB30}\" version=\"15.0\">\r\n\t<data externalData=\"True\" />\r\n</Root>\r\n"
}

impl DbTable {
    /// That of a file of the project.
    pub fn open(table: &Path) -> Result<DbTable, String> {
        let file = data(table);
        DbTable::read(&crate::xml::read_text(&file)?).map_err(|e| format!("{}: {e}", file.display()))
    }

    pub fn read(text: &str) -> Result<DbTable, String> {
        let doc = roxmltree::Document::parse(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
        let wrong = || String::from(t!("it does not have the rows of a database"));
        let table = doc.descendants().find(|n| n.has_tag_name("Table")).ok_or_else(wrong)?;
        let one = |tag: &str| table.children().find(|c| c.has_tag_name(tag));
        let source = one("Source").ok_or_else(wrong)?;
        let of = |a: &str| source.attribute(a).unwrap_or("").to_string();
        let rows = one("Rows");
        Ok(DbTable {
            name: table.attribute("Name").unwrap_or("").into(), connection: of("ConnectionString"), login: of("Login"), query: of("Object").eq_ignore_ascii_case("query"), source: of("DataObjectContent"),
            columns: one("Columns").into_iter().flat_map(|c| c.children()).filter(|c| c.has_tag_name("Column")).map(|c| Column { name: c.text().unwrap_or("").into(), key: c.attribute("IsKey") == Some("True") }).collect(),
            // Written so.
            only: rows.and_then(|r| r.attribute("SpecifedRowsCount").or(r.attribute("SpecifiedRowsCount"))).and_then(|n| n.parse().ok()),
            rows: rows.into_iter().flat_map(|r| r.children()).filter(|r| r.has_tag_name("Row")).map(|r| {
                r.children().filter(|c| c.has_tag_name("Cell")).map(|c| Cell {
                    sort: match c.attribute("Type").unwrap_or("") { "1" | "0" | "Null" => Sort::Null, "Integer" | "Int64" | "Byte" | "SmallInt" | "Word" | "LongWord" | "ShortInt" => Sort::Integer, "Double" | "Single" | "Currency" => Sort::Double, "Date" => Sort::Date, "Boolean" => Sort::Boolean, _ => Sort::Text },
                    text: c.text().unwrap_or("").into(),
                }).collect()
            }).collect(),
        })
    }

    /// As TestComplete writes it.
    pub fn written(&self) -> String {
        let mut out = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Root>\r\n\t<Table Name=\"{}\">\r\n\t\t<Source ConnectionString=\"{}\"", escape(&self.name), escape(&self.connection));
        if !self.login.is_empty() {
            out += &format!(" Login=\"{}\"", escape(&self.login));
        }
        out += &format!(" Object=\"{}\" DataObjectContent=\"{}\" />\r\n\t\t<Columns>\r\n", if self.query { "Query" } else { "Table" }, escape(&self.source));
        for c in &self.columns {
            out += &format!("\t\t\t<Column{}>{}</Column>\r\n", if c.key { " IsKey=\"True\"" } else { "" }, escape(&c.name));
        }
        out += &format!("\t\t</Columns>\r\n\t\t<Rows{}>\r\n", self.only.map_or(String::new(), |n| format!(" SpecifedRowsCount=\"{n}\"")));
        for r in &self.rows {
            out += "\t\t\t<Row>\r\n";
            for c in r {
                let sort = match c.sort { Sort::Null => "1", s => s.name() };
                out += &format!("\t\t\t\t<Cell Type=\"{sort}\">{}</Cell>\r\n", escape(&c.text));
            }
            out += "\t\t\t</Row>\r\n";
        }
        out + "\t\t</Rows>\r\n\t</Table>\r\n</Root>\r\n"
    }

    /// The same one with other data: the columns that are looked at, the keys and how many rows, as they were, when there are still some of them.
    pub fn renewed(&self, columns: &[String], rows: &[Vec<Cell>]) -> DbTable {
        let at = |name: &str| columns.iter().position(|c| c.eq_ignore_ascii_case(name));
        let mut kept: Vec<(usize, Column)> = self.columns.iter().filter_map(|c| Some((at(&c.name)?, c.clone()))).collect();
        if kept.is_empty() {
            kept = columns.iter().enumerate().map(|(i, c)| (i, Column { name: c.clone(), key: false })).collect();
        }
        let null = Cell { sort: Sort::Null, text: String::new() };
        let rows = rows.iter().take(self.only.unwrap_or(usize::MAX)).map(|r| kept.iter().map(|(i, _)| r.get(*i).cloned().unwrap_or(null.clone())).collect()).collect();
        DbTable { columns: kept.into_iter().map(|k| k.1).collect(), rows, ..self.clone() }
    }

    /// In what other data are not the same, as TestComplete says it. With key columns each row is looked for by them; a row that is only in the database is not said then.
    pub fn differences(&self, columns: &[String], rows: &[Vec<Cell>]) -> Vec<String> {
        let mut out = Vec::new();
        let mut places = Vec::new();
        for c in &self.columns {
            match columns.iter().position(|n| n.eq_ignore_ascii_case(&c.name)) {
                Some(i) => places.push(i),
                None => return vec![format!("Unable to find the \"{}\" field in the dataset.", c.name)],
            }
        }
        if self.only.is_none() && rows.len() != self.rows.len() {
            out.push(format!("The number of rows in the stored database table ({}) differs from the number of rows in the compared database object ({}).", self.rows.len(), rows.len()));
        }
        let keys: Vec<usize> = self.columns.iter().enumerate().filter(|(_, c)| c.key).map(|(i, _)| i).collect();
        for (n, stored) in self.rows.iter().enumerate() {
            let same_key = |r: &&Vec<Cell>| keys.iter().all(|k| stored.get(*k).zip(r.get(places[*k])).is_some_and(|(a, b)| a.same(b)));
            let Some(found) = (if keys.is_empty() { rows.get(n) } else { rows.iter().find(same_key) }) else {
                out.push(format!("Unable to find record {n} in the dataset."));
                continue;
            };
            for (i, c) in self.columns.iter().enumerate() {
                let (Some(a), Some(b)) = (stored.get(i), found.get(places[i])) else { continue };
                if a.same(b) {
                    continue;
                }
                let other = (a.sort == Sort::Null) != (b.sort == Sort::Null);
                let (what, new, old) = if other { ("a value type", b.sort.name().to_string(), a.sort.name().to_string()) } else { ("a value", b.shown(), a.shown()) };
                out.push(format!("The \"{}\" field of row {n} contains {what} ({new}) that differs from the stored one ({old}).", c.name));
            }
        }
        out
    }
}

impl Cell {
    fn number(&self) -> Option<f64> {
        matches!(self.sort, Sort::Integer | Sort::Double).then(|| self.text.trim().parse().ok()).flatten()
    }

    /// Numbers are compared as such: a database may give the same one in another type.
    pub fn same(&self, other: &Cell) -> bool {
        match (self.number(), other.number()) {
            (Some(a), Some(b)) => a == b,
            _ => (self.sort == other.sort || self.sort != Sort::Null && other.sort != Sort::Null) && self.text == other.text,
        }
    }

    /// As it is said: decimals with a comma, and a date as it is written here.
    pub fn shown(&self) -> String {
        match self.sort {
            Sort::Double => self.text.replace('.', ","),
            Sort::Date => {
                let (day, time) = self.text.trim_end_matches('Z').split_once('T').unwrap_or((&self.text, ""));
                let day: Vec<&str> = day.split('-').collect();
                let time = time.split('.').next().unwrap_or("");
                match day[..] {
                    [y, m, d] if time == "00:00:00" || time.is_empty() => format!("{d}/{m}/{y}"),
                    [y, m, d] => format!("{d}/{m}/{y} {}", time.strip_prefix('0').unwrap_or(time)),
                    _ => self.text.clone(),
                }
            }
            _ => self.text.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As TestComplete 15.86 wrote it, but for the names.
    const ONE: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Root>\r\n\t<Table Name=\"DBTable1\">\r\n\t\t<Source ConnectionString=\"Provider=X;Data Source=C:\\small.mdb\" Object=\"Table\" DataObjectContent=\"Cars\" />\r\n\t\t<Columns>\r\n\t\t\t<Column IsKey=\"True\">Id</Column>\r\n\t\t\t<Column>Name</Column>\r\n\t\t\t<Column>Price</Column>\r\n\t\t\t<Column>Sold</Column>\r\n\t\t</Columns>\r\n\t\t<Rows>\r\n\t\t\t<Row>\r\n\t\t\t\t<Cell Type=\"Integer\">1</Cell>\r\n\t\t\t\t<Cell Type=\"String\">Uno</Cell>\r\n\t\t\t\t<Cell Type=\"Double\">10.5</Cell>\r\n\t\t\t\t<Cell Type=\"Date\">2020-01-02T00:00:00.000Z</Cell>\r\n\t\t\t</Row>\r\n\t\t\t<Row>\r\n\t\t\t\t<Cell Type=\"Integer\">2</Cell>\r\n\t\t\t\t<Cell Type=\"String\">Dos &amp; dos</Cell>\r\n\t\t\t\t<Cell Type=\"1\"></Cell>\r\n\t\t\t\t<Cell Type=\"Date\">2021-03-04T05:06:07.000Z</Cell>\r\n\t\t\t</Row>\r\n\t\t</Rows>\r\n\t</Table>\r\n</Root>\r\n";

    fn cell(sort: Sort, text: &str) -> Cell {
        Cell { sort, text: text.into() }
    }

    #[test]
    fn one_is_read_and_written_the_same() {
        let t = DbTable::read(ONE).unwrap();
        assert_eq!((t.source.as_str(), t.query, t.only, t.columns[0].key, t.rows.len(), t.rows[1][1].text.as_str(), t.rows[1][2].sort), ("Cars", false, None, true, 2, "Dos & dos", Sort::Null));
        assert_eq!(t.written(), ONE);
        let query = DbTable { query: true, source: "SELECT * FROM Cars WHERE Id < 9".into(), only: Some(2), login: "me".into(), ..t };
        assert_eq!(DbTable::read(&query.written()).unwrap(), query);
        assert!(query.written().contains("<Rows SpecifedRowsCount=\"2\">") && DbTable::read("<Root/>").is_err());
        assert_eq!(data(Path::new(r"C:\a\T.tcBTable")), Path::new(r"C:\a\T.tcBTable.dbt"));
    }

    /// The messages of TestComplete.
    #[test]
    fn what_differs_is_said_as_testcomplete_does() {
        let mut t = DbTable::read(ONE).unwrap();
        let names = ["ID", "Name", "Price", "Sold"].map(String::from);
        let row = |id: &str, name: &str, price: Option<&str>, sold: &str| vec![cell(Sort::Integer, id), cell(Sort::Text, name), price.map_or(cell(Sort::Null, ""), |p| cell(Sort::Double, p)), cell(Sort::Date, sold)];
        let (one, two) = (row("1", "Uno", Some("10.5"), "2020-01-02T00:00:00.000Z"), row("2", "Dos & dos", None, "2021-03-04T05:06:07.000Z"));
        assert!(t.differences(&names, &[two.clone(), one.clone()]).is_empty());
        assert_eq!(t.differences(&names, &[row("1", "uno", Some("11"), "2020-01-03T00:00:00.000Z"), row("4", "New", None, "2020-01-02T00:00:00.000Z")]), [
            "The \"Name\" field of row 0 contains a value (uno) that differs from the stored one (Uno).", "The \"Price\" field of row 0 contains a value (11) that differs from the stored one (10,5).",
            "The \"Sold\" field of row 0 contains a value (03/01/2020) that differs from the stored one (02/01/2020).", "Unable to find record 1 in the dataset.",
        ]);
        assert_eq!(t.differences(&names, &[two.clone()]), ["The number of rows in the stored database table (2) differs from the number of rows in the compared database object (1).", "Unable to find record 0 in the dataset."]);
        // Without a key, by their order; and only the rows that are asked for.
        t.columns[0].key = false;
        (t.only, t.rows[1][2]) = (Some(2), cell(Sort::Double, "20"));
        assert_eq!(t.differences(&names, &[one.clone(), two.clone(), one.clone()]), ["The \"Price\" field of row 1 contains a value type (Null) that differs from the stored one (Double)."]);
        assert_eq!(t.differences(&names[..2], &[]), ["Unable to find the \"Price\" field in the dataset."]);
        // New data keep what is looked at.
        t.columns.remove(1);
        let new = t.renewed(&names, &[two.clone(), one, two]);
        assert_eq!((new.columns.len(), new.rows.len(), new.rows[0][0].text.as_str(), new.rows[0][2].text.as_str()), (3, 2, "2", "2021-03-04T05:06:07.000Z"));
    }
}
