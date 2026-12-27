//! The variables of the `Password` type. As in TestComplete, only `SetText`, `Keys` and `DecryptedValue` get what they have; anything else,
//! the log too, gets just the name of the variable.

use crate::value::{Flow, Object, Res, Value, fail};
use crate::runtime::Runtime;
use openguitest_formats::secrets;
use std::any::Any;
use std::collections::HashMap;
use std::rc::Rc;

pub struct Password {
    name: String,
    holds: Holds,
}

enum Holds {
    /// As it is written in the project or in the test.
    Kept(String),
    /// Given while running.
    Given(String),
}

impl Password {
    /// One of the project or of a test, as it is written there.
    pub fn declared(name: &str, written: String) -> Value {
        Value::obj(Password { name: name.into(), holds: Holds::Kept(written) })
    }

    pub fn given(name: &str, text: String) -> Value {
        Value::obj(Password { name: name.into(), holds: Holds::Given(text) })
    }

    fn open(&self) -> Res<String> {
        match &self.holds {
            Holds::Given(text) => Ok(text.clone()),
            Holds::Kept(written) => secrets::read(written).ok_or_else(|| {
                Flow::Error(format!("the password of the variable {} cannot be read: it is not written as TestComplete 15 does. Type it again in the editor, in the variables tab", self.name))
            }),
        }
    }
}

impl Object for Password {
    fn describe(&self) -> String {
        format!("[password {}]", self.name)
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        match name.to_ascii_lowercase().as_str() {
            "decryptedvalue" => Ok(Value::str(self.open()?)),
            _ => fail(format!("{} has no '{name}'", self.describe())),
        }
    }
}

fn of(v: &Value) -> Option<&Password> {
    match v {
        Value::Obj(o) => Rc::as_ref(o).as_any().downcast_ref(),
        _ => None,
    }
}

pub fn is(v: &Value) -> bool {
    of(v).is_some()
}

/// What has to be typed for a value.
pub fn typed(v: &Value) -> Res<String> {
    of(v).map_or_else(|| Ok(v.text()), Password::open)
}

/// Another value for a variable: what is given to a password is one too.
pub fn put(all: &mut HashMap<String, Value>, key: String, value: Value) {
    let value = match all.get(&key).and_then(of) {
        Some(p) if of(&value).is_none() => Password::given(&p.name, value.text()),
        _ => value,
    };
    all.insert(key, value);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Project;
    use crate::report::Log;
    use crate::runtime::Config;
    use std::time::Duration;

    #[test]
    fn a_password_is_only_given_when_it_is_asked_for() {
        let good = secrets::hide("a b").unwrap();
        let kept = |written: &str| Password::declared("key", written.into());
        let unit = "const c = Project.Variables.key.DecryptedValue; function f; begin result := c; end; function g; begin result := 'x' + Project.Variables.key; end; \
            function h; begin Project.Variables.key := 'new'; result := Project.Variables.key.DecryptedValue; end; \
            function n; begin Project.Variables.AddVariable('other', 'Password'); Project.Variables.other := 'z'; result := Project.Variables.other.DecryptedValue + Project.Variables.other; end;";
        let call = |id: &str, name: &str| {
            let mut project = Project { variables: vec![("Key".into(), kept(id))], ..Project::empty() };
            project.units.insert("u".into(), Rc::new(crate::syntax::parse_unit("U", unit).unwrap()));
            let rt = Runtime::new(project, Config { auto_wait: Duration::ZERO.into(), playback: None, settings: Default::default() }, Log::new(true));
            rt.call(&rt.find_routine(Some("u"), name).unwrap(), vec![]).map(|v| v.text())
        };
        assert_eq!(call(&good, "f").unwrap(), "a b");
        assert_eq!(call(&good, "g").unwrap(), "x[password key]");
        assert_eq!(call(&good, "h").unwrap(), "new");
        assert_eq!(call(&good, "n").unwrap(), "z[password other]");
        assert!(matches!(call("39", "f"), Err(Flow::Error(e)) if e.contains("the password of the variable key cannot be read")));
        assert_eq!((typed(&kept(&good)).unwrap(), typed(&Value::Int(3)).unwrap()), ("a b".into(), "3".into()));
        assert!(typed(&kept("39")).is_err());
        // In a pause neither.
        assert_eq!(crate::debug::shown("project", "key", &kept(&good)).value, "[password key]");
    }
}
