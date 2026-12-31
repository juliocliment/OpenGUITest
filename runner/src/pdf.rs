//! What the scripts ask for of a PDF: `PDF.ConvertToText`, and the classes of PDFBox that reach through `JavaClasses` when there is no Java (`classes.rs`). It is read in `openguitest_formats::pdf`.

use crate::host::readable;
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use openguitest_formats::pdf::Pdf;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

struct Document(Rc<Pdf>);

impl Object for Document {
    fn describe(&self) -> String {
        "documento PDF".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        match name.to_ascii_lowercase().as_str() {
            "getnumberofpages" => Ok(Value::Int(self.0.len() as i64)),
            "close" => Ok(Value::Empty),
            _ => fail(format!("'{name}' cannot be used in this document: it needs Java, and its class in the page Java Bridge of the project. Without it, only the text of a PDF is read")),
        }
    }
}

/// `PDFTextStripper`.
#[derive(Default)]
struct Stripper {
    from: Cell<i64>,
    to: Cell<Option<i64>>,
    paragraph: RefCell<String>,
}

impl Object for Stripper {
    fn describe(&self) -> String {
        "text of a PDF".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let first = a.first().cloned().unwrap_or(Value::Empty);
        match name.to_ascii_lowercase().as_str() {
            "setstartpage" => self.from.set(first.to_int()?),
            "setendpage" => self.to.set(Some(first.to_int()?)),
            "setparagraphend" => *self.paragraph.borrow_mut() = first.text(),
            // The order is always that of the document.
            "setsortbyposition" => {}
            // The variants of a method carry a number: `getText_2`.
            n if n == "gettext" || n.starts_with("gettext_") => {
                let Value::Obj(o) = &first else { return fail("getText needs a document") };
                let d = o.as_any().downcast_ref::<Document>().ok_or_else(|| Flow::Error("getText needs a document".into()))?;
                let (from, to) = (self.from.get().max(1), self.to.get().unwrap_or(i64::MAX).min(d.0.len() as i64));
                return Ok(Value::str((from..=to).map(|p| d.0.text(p as usize - 1, &self.paragraph.borrow())).collect::<String>()));
            }
            _ => return fail(format!("'{name}' cannot be used in PDFTextStripper: it needs Java, and its class in the page Java Bridge of the project. Without it, only the text of a PDF is read")),
        }
        Ok(Value::Empty)
    }
}

/// `JavaClasses.org_apache_pdfbox_…`: a package, or one of its classes.
struct Class(String);

impl Object for Class {
    fn describe(&self) -> String {
        format!("JavaClasses.{}", self.0)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let low = name.to_ascii_lowercase();
        if self.0.ends_with(".PDDocument") && low.starts_with("load") {
            let path = readable(rt, &a.first().cloned().unwrap_or(Value::Empty).text());
            return Pdf::open(&path).map(|p| Value::obj(Document(Rc::new(p)))).map_err(Flow::Error);
        }
        if self.0.ends_with(".PDFTextStripper") && low.starts_with("newinstance") {
            return Ok(Value::obj(Stripper::default()));
        }
        match name {
            "PDDocument" | "PDFTextStripper" => Ok(Value::obj(Class(format!("{}.{name}", self.0)))),
            _ => fail(format!("JavaClasses.{}.{name} cannot be used: it needs Java, and its class in the page Java Bridge of the project. Without it, only the text of a PDF is read", self.0)),
        }
    }
}

/// `JavaClasses.<package>`, of PDFBox, when Java cannot be reached.
pub fn java(name: &str) -> Res<Value> {
    if name.to_ascii_lowercase().starts_with("org_apache_pdfbox") {
        return Ok(Value::obj(Class(name.into())));
    }
    fail(format!("JavaClasses.{name} cannot be used: it needs Java, and its class in the page Java Bridge of the project. Without it, only the text of a PDF is read"))
}

/// The texts of a PDF, for `PDF.ConvertToText` and the steps. One that cannot be read ends the test.
pub fn content(rt: &Runtime, file: &str) -> Res<openguitest_formats::pdf::Content> {
    Ok(Pdf::open(&readable(rt, file)).map_err(Flow::Error)?.content())
}
