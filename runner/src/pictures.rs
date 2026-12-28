//! Pictures in the scripts and in the steps: those that are taken, those of a file, and how two of them are compared. What each thing gives was seen in
//! TestComplete 15.86 (28/12/2026).

use crate::app;
use crate::host::{arg, readable, writable};
use crate::report::Level;
use crate::runtime::Runtime;
use crate::screen::{self, Picture};
use crate::value::{Flow, Object, Res, Value, fail};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// A picture that a script has, `Utils.Picture` or taken from the screen.
pub struct Taken(pub RefCell<Rc<Picture>>);

impl Taken {
    pub fn new(p: Picture) -> Value {
        Value::obj(Taken(RefCell::new(Rc::new(p))))
    }
}

fn empty() -> Picture {
    Picture { left: 0, top: 0, width: 0, height: 0, rgb: vec![] }
}

impl Object for Taken {
    fn describe(&self) -> String {
        let p = self.0.borrow();
        format!("picture of {}×{}", p.width, p.height)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let own = self.0.borrow().clone();
        let yes = |i: usize| a.get(i).map_or(Ok(false), Value::truthy);
        match name.to_ascii_lowercase().as_str() {
            "size" => Ok(numbers("size", &["Width", "Height"], &[own.width as i64, own.height as i64])),
            // Whether it could be read, and nothing else is said.
            "loadfromfile" => Ok(Value::Bool(match screen::load(&readable(rt, &arg(a, 0).text())) {
                Ok(p) => {
                    *self.0.borrow_mut() = Rc::new(p);
                    true
                }
                Err(_) => false,
            })),
            "savetofile" => {
                let file = writable(rt, &arg(a, 0).text())?;
                Ok(Value::Bool(own.png().is_some_and(|p| std::fs::write(file, p).is_ok())))
            }
            // Red is the lowest byte, as in Windows.
            "pixels" => {
                let (x, y) = (arg(a, 0).to_int()?, arg(a, 1).to_int()?);
                if x < 0 || y < 0 || x >= own.width as i64 || y >= own.height as i64 {
                    return fail(format!("the picture has no pixel ({x}, {y})"));
                }
                let at = (y as usize * own.width + x as usize) * 3;
                Ok(Value::Int(i64::from(own.rgb[at]) | i64::from(own.rgb[at + 1]) << 8 | i64::from(own.rgb[at + 2]) << 16))
            }
            "compare" => {
                let other = given(rt, &arg(a, 0))?.ok_or_else(|| Flow::Error("Compare needs a picture".into()))?;
                Ok(Value::Bool(different(&own, &other, yes(1)?).is_some_and(|n| n as i64 <= a.get(2).map_or(0, |v| v.to_int().unwrap_or(0)))))
            }
            "difference" => {
                let other = given(rt, &arg(a, 0))?.ok_or_else(|| Flow::Error("Difference needs a picture".into()))?;
                Ok(marked(&own, &other).map_or(Value::Null, Taken::new))
            }
            _ => fail(format!("'{name}' is not implemented for a picture")),
        }
    }
}

/// `Point`, `Rect` and `Size`: numbers with a name, that can be changed.
struct Numbers {
    what: &'static str,
    names: &'static [&'static str],
    values: Vec<Cell<i64>>,
}

fn numbers(what: &'static str, names: &'static [&'static str], values: &[i64]) -> Value {
    Value::obj(Numbers { what, names, values: names.iter().enumerate().map(|(i, _)| Cell::new(values.get(i).copied().unwrap_or(0))).collect() })
}

impl Numbers {
    fn at(&self, name: &str) -> Option<&Cell<i64>> {
        self.names.iter().position(|n| n.eq_ignore_ascii_case(name)).map(|i| &self.values[i])
    }
}

impl Object for Numbers {
    fn describe(&self) -> String {
        self.what.into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        let of = |n: &str| self.at(n).map_or(0, Cell::get);
        match (self.at(name), name.to_ascii_lowercase().as_str()) {
            (Some(v), _) => Ok(Value::Int(v.get())),
            (None, "width") if self.what == "rect" => Ok(Value::Int(of("Right") - of("Left"))),
            (None, "height") if self.what == "rect" => Ok(Value::Int(of("Bottom") - of("Top"))),
            _ => fail(format!("a {} has no '{name}'", self.what)),
        }
    }
    fn assign(&self, _rt: &Runtime, name: &str, _a: &[Value], value: Value) -> Res<()> {
        self.at(name).ok_or_else(|| Flow::Error(format!("a {} has no '{name}'", self.what)))?.set(value.to_int()?);
        Ok(())
    }
}

/// `Utils`: each time, a new one.
pub fn utils(name: &str) -> Option<Res<Value>> {
    Some(Ok(match name {
        "picture" => Taken::new(empty()),
        "point" => numbers("point", &["X", "Y"], &[]),
        "size" => numbers("size", &["Width", "Height"], &[]),
        "rect" => numbers("rect", &["Left", "Top", "Right", "Bottom"], &[]),
        _ => return None,
    }))
}

/// The picture that something is: one that has been taken, a control as it is seen now, the name of one of `Regions` or a file. Nothing when it is not there.
pub fn given(rt: &Runtime, v: &Value) -> Res<Option<Rc<Picture>>> {
    if let Value::Obj(o) = v {
        if let Some(t) = o.as_any().downcast_ref::<Taken>() {
            return Ok(Some(t.0.borrow().clone()));
        }
        return app::seen(rt, o).map(|p| Some(Rc::new(p)));
    }
    let name = v.text();
    let file = rt.project.pictures.get(&name.to_lowercase()).cloned().unwrap_or_else(|| readable(rt, &name));
    if !file.is_file() {
        return Ok(None);
    }
    screen::load(&file).map(|p| Some(Rc::new(p))).map_err(Flow::Error)
}

/// How many pixels are not the same, or nothing if the sizes are not. With `transparent`, the colour of the first pixel of the first one can be anything.
fn different(one: &Picture, other: &Picture, transparent: bool) -> Option<usize> {
    if (one.width, one.height) != (other.width, other.height) {
        return None;
    }
    let clear = one.rgb.get(..3).filter(|_| transparent);
    Some(one.rgb.chunks_exact(3).zip(other.rgb.chunks_exact(3)).filter(|(a, b)| a != b && Some(*a) != clear).count())
}

/// Where two pictures are not the same, in red over the first one, that is lighter. Nothing when their sizes are not.
fn marked(one: &Picture, other: &Picture) -> Option<Picture> {
    different(one, other, false)?;
    let rgb = one.rgb.chunks_exact(3).zip(other.rgb.chunks_exact(3)).flat_map(|(a, b)| if a == b { [a[0] / 4 + 190, a[1] / 4 + 190, a[2] / 4 + 190] } else { [220, 0, 0] }).collect();
    Some(Picture { rgb, ..*one })
}

/// Several, one next to the other, to see them at once.
fn together(all: &[&Picture]) -> Picture {
    const GAP: usize = 8;
    let (width, height) = (all.iter().map(|p| p.width + GAP).sum::<usize>().saturating_sub(GAP), all.iter().map(|p| p.height).max().unwrap_or(0));
    let mut rgb = vec![255; width * height * 3];
    let mut x = 0;
    for p in all {
        for (row, line) in p.rgb.chunks_exact((p.width * 3).max(1)).enumerate() {
            let at = (row * width + x) * 3;
            rgb[at..at + line.len()].copy_from_slice(line);
        }
        x += p.width + GAP;
    }
    Picture { left: 0, top: 0, width, height, rgb }
}

/// `Compare Pictures`, and `Regions.Compare`: the two pictures, whether the first colour is transparent, whether the mouse is in them, whether the difference is
/// shown, how many pixels may be different, and how it is said: not at all, or as a message, a warning or an error.
pub fn compare(rt: &Runtime, args: &[Value]) -> Res<Value> {
    let given_at = |i: usize| args.get(i).filter(|v| !v.is_empty());
    let mut both = Vec::new();
    for i in 0..2 {
        let v = arg(args, i);
        match given(rt, &v)? {
            Some(p) => both.push(p),
            // It is not a difference.
            None => {
                let name = v.text();
                rt.log.as_testcomplete(|| Some(format!("There is no item named \"{name}\".")));
                rt.note(Level::Error, format!("pictures: {name} is neither in Regions nor a file"), "");
                return Ok(Value::Bool(false));
            }
        }
    }
    let (one, other) = (&both[0], &both[1]);
    let (transparent, shown) = (given_at(2).map_or(Ok(false), Value::truthy)?, given_at(4).map_or(Ok(true), Value::truthy)?);
    let (allowed, how) = (given_at(5).map_or(Ok(0), Value::to_int)?, given_at(6).map_or(Ok(2), Value::to_int)?);
    let said = match different(one, other, transparent) {
        Some(n) if n as i64 <= allowed => {
            rt.log.as_testcomplete(|| Some("The regions are the same.".into()));
            rt.note(Level::Message, "pictures: they are the same", "");
            return Ok(Value::Bool(true));
        }
        Some(n) => format!("pictures: {n} different pixels of {}", one.width * one.height),
        None => format!("pictures: one measures {}×{} and the other one {}×{}", one.width, one.height, other.width, other.height),
    };
    if let Some(level) = [None, Some(Level::Message), Some(Level::Warning), Some(Level::Error)].get(how.max(0) as usize).copied().flatten() {
        let same_size = (one.width, one.height) == (other.width, other.height);
        rt.log.as_testcomplete(|| Some(if same_size { "The images are not equal.".into() } else { "The images are not equal. The size of the images is different.".into() }));
        let marks = marked(one, other).filter(|_| shown);
        let all: Vec<&Picture> = [&**one, &**other].into_iter().chain(marks.as_ref()).collect();
        rt.log.add_picture_as(level, said, String::new(), &together(&all));
    }
    Ok(Value::Bool(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(width: usize, dots: &[u8]) -> Picture {
        Picture { left: 0, top: 0, width, height: dots.len() / width, rgb: dots.iter().flat_map(|d| [*d; 3]).collect() }
    }

    #[test]
    fn two_pictures_are_compared() {
        let (one, other) = (picture(2, &[1, 2, 3, 4]), picture(2, &[9, 2, 3, 5]));
        assert_eq!((different(&one, &other, false), different(&one, &other, true), different(&one, &picture(4, &[1, 2, 3, 4]), false)), (Some(2), Some(1), None));
        let marks = marked(&one, &other).unwrap();
        assert_eq!((&marks.rgb[..3], &marks.rgb[9..]), (&[220, 0, 0][..], &[220, 0, 0][..]));
        let all = together(&[&one, &picture(1, &[7])]);
        assert_eq!((all.width, all.height, all.rgb[(2 + 8) * 3], all.rgb[(11 + 10) * 3]), (11, 2, 7, 255));
    }
}
