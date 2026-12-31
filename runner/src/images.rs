//! `ImageRepository` and the step `Image Based Action`: controls that are found by their picture. What each thing gives, how long it is waited for and what is said were
//! seen in TestComplete 15.86 (31/12/2026). Unlike there, the windows of the program are looked at also when something covers them, unless the real mouse is used.

use crate::absent::asked;
use crate::alike;
use crate::app;
use crate::host::arg;
use crate::pictures;
use crate::report::Level;
use crate::runtime::Runtime;
use crate::screen::{self, Picture};
use crate::value::{Flow, Object, Res, Value, fail};
use openguitest_formats::images::{Item, Look};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Some pixels of a picture, far from each other, to know soon that it is not in a place.
const FEW: usize = 64;

/// Where a picture is inside of another one: the place where it is the same or, with some tolerance, the one where it is most alike.
fn place(all: &Picture, what: &Picture, pixels: i64, colour: i64) -> Option<(usize, usize)> {
    if what.width == 0 || what.height == 0 || what.width > all.width || what.height > all.height {
        return None;
    }
    let total = what.width * what.height;
    // An odd step, so that they are not all of the same column.
    let few: Vec<usize> = (0..FEW.min(total)).map(|i| (i * (total / FEW.min(total)) + i * 7) % total).collect();
    let near = |a: &[u8], b: &[u8], colour: i64| a.iter().zip(b).all(|(a, b)| i64::from(a.abs_diff(*b)) <= colour);
    let same = |left: usize, top: usize, i: usize, colour: i64| {
        let (own, other) = (i * 3, ((top + i / what.width) * all.width + left + i % what.width) * 3);
        near(&what.rgb[own..own + 3], &all.rgb[other..other + 3], colour)
    };
    let (rows, columns) = (all.height - what.height + 1, all.width - what.width + 1);
    // How many are different, or nothing when they are more than those.
    let wrong = |left: usize, top: usize, most: i64, colour: i64| {
        // With many that may be different, a few say only whether it is very far from it.
        let allowed = if most == 0 { 0.0 } else { few.len() as f64 * (most as f64 / total as f64 + 0.3) };
        let mut n = 0;
        if few.iter().any(|i| { n += usize::from(!same(left, top, *i, colour)); n as f64 > allowed }) {
            return None;
        }
        let mut n = 0;
        (0..total).all(|i| { n += i64::from(!same(left, top, i, colour)); n <= most }).then_some(n)
    };
    let search = |most: i64, colour: i64| {
        let threads = std::thread::available_parallelism().map_or(1, usize::from).min(rows);
        std::thread::scope(|s| {
            let work: Vec<_> = (0..threads).map(|t| {
                let wrong = &wrong;
                s.spawn(move || {
                    let mut best: Option<(i64, usize, usize)> = None;
                    for top in (t..rows).step_by(threads) {
                        for left in 0..columns {
                            if let Some(n) = wrong(left, top, best.map_or(most, |b| (b.0 - 1).max(0)), colour).filter(|n| best.is_none_or(|b| *n < b.0)) {
                                best = Some((n, top, left));
                                if n == 0 {
                                    return best;
                                }
                            }
                        }
                    }
                    best
                })
            }).collect();
            work.into_iter().filter_map(|w| w.join().ok().flatten()).min()
        }).map(|(_, top, left)| (left, top))
    };
    search(0, 0).or_else(|| if pixels > 0 || colour > 0 { search(pixels.min(total as i64 - 1), colour) } else { None })
}

/// The part of a look that is the control.
fn control(l: &Look) -> Res<Picture> {
    let p = screen::load(&l.file).map_err(Flow::Error)?;
    let [left, top, width, height] = l.area;
    let (width, height) = (if width == 0 { p.width } else { width }, if height == 0 { p.height } else { height });
    p.part(p.left + left as i32, p.top + top as i32, width, height).ok_or_else(|| Flow::Error(format!("{}: the part that is looked for is outside the picture", l.file.display())))
}

/// Where it has been found: in what, that is a control or, without one, the whole screen; and its rectangle there, in its measures.
struct Found {
    of: Option<Rc<dyn Object>>,
    left: f64,
    top: f64,
    width: f64,
    height: f64,
    /// By how much its size was multiplied, when it was taken with the screen at another scale.
    scale: f64,
}

fn is_screen(o: &Rc<dyn Object>) -> bool {
    ["Sys", "Sys.Desktop"].contains(&o.describe().as_str())
}

fn look(rt: &Runtime, looks: &[Picture], item: &Item, area: Option<&Rc<dyn Object>>) -> Res<Option<Found>> {
    let search = |p: &Picture| looks.iter().zip(&item.looks).find_map(|(l, i)| place(p, l, i.pixels, i.colour).map(|at| (at, l)));
    let own = match area {
        Some(o) => vec![o.clone()],
        // The one in front goes first.
        None => app::windows_in_use(rt),
    };
    for o in own {
        let seen = match app::picture_of(rt, &o) {
            Ok(p) => p,
            Err(Flow::Error(_)) if area.is_none() => continue,
            Err(e) => return Err(e),
        };
        // Drawn again by its program for another screen, when it is not as it was taken.
        let other = || {
            let dpi = if rt.config.settings.any_scale { app::dpi_of(rt, &o) } else { return None };
            let best = looks.iter().find_map(|l| alike::find(&seen, l, dpi))?;
            rt.note(Level::Message, format!("the image '{}' has been found at {} % of its size: the screen had another scale when it was taken", item.name, (best.scale * 100.0).round()), "");
            Some(([best.left, best.top, best.width, best.height], best.scale))
        };
        if let Some((place, scale)) = search(&seen).map(|((x, y), l)| ([x, y, l.width, l.height], 1.0)).or_else(other) {
            let (across, down) = app::scale_of(rt, &o, (seen.width, seen.height));
            let [left, top, width, height] = place.map(|n| n as f64);
            return Ok(Some(Found { of: Some(o), left: left * across, top: top * down, width: width * across, height: height * down, scale }));
        }
    }
    if area.is_some() {
        return Ok(None);
    }
    Ok(screen::desktop().and_then(|d| search(&d).map(|((x, y), l)| Found { of: None, left: f64::from(d.left) + x as f64, top: f64::from(d.top) + y as f64, width: l.width as f64, height: l.height as f64, scale: 1.0 })))
}

/// Looks for it until it is there or the time is over, also only to know whether it is, as in TestComplete.
fn found(rt: &Runtime, item: &Item, area: &Value) -> Res<Option<Found>> {
    let area = match area {
        Value::Obj(o) if !is_screen(o) => Some(o.clone()),
        _ => None,
    };
    app::finish(rt);
    let looks = item.looks.iter().map(control).collect::<Res<Vec<_>>>()?;
    let limit = Instant::now() + rt.config.patient(rt.config.auto_wait.get());
    crate::status::action(|| format!("{} · looking for its picture", item.name));
    loop {
        if let Some(f) = look(rt, &looks, item, area.as_ref())? {
            return Ok(Some(f));
        }
        if Instant::now() >= limit {
            return Ok(None);
        }
        rt.over()?;
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// What can be done with a control, with the name that it has when it is done with one of the program.
fn act(rt: &Runtime, item: &Item, name: &str, a: &[Value]) -> Res<Value> {
    let low = name.to_ascii_lowercase();
    let (drag, hover) = (low.starts_with("drag"), low == "hovermouse");
    // Where the area comes among its values.
    let last = match low.as_str() {
        "exists" | "findposition" => 0,
        _ if hover => 2,
        _ if drag => 5,
        "click" | "clickr" | "clickm" | "dblclick" | "dblclickr" | "dblclickm" => 3,
        _ => return fail(format!("'{name}' is not implemented for an image")),
    };
    let there = found(rt, item, &arg(a, last))?;
    match low.as_str() {
        "exists" => return Ok(Value::Bool(there.is_some())),
        "findposition" => return Ok(there.map_or(Value::Null, |f| {
            let whole = |n: f64| n.round() as i64;
            pictures::rect([whole(f.left), whole(f.top), whole(f.left + f.width), whole(f.top + f.height)])
        })),
        _ => {}
    }
    let Some(f) = there else {
        let area = if matches!(arg(a, last), Value::Obj(_)) { "" } else { "It has been looked for in the windows of the application and on the screen." };
        rt.log.as_testcomplete(|| Some(format!("Unable to simulate the {name} action. No image was found.")));
        rt.note(Level::Error, format!("the image '{}' has not been found: {name} is not done", item.name), area);
        return Ok(Value::Empty);
    };
    let given = |i: usize| a.get(i).filter(|v| !v.is_empty()).map_or(Ok(-1), Value::to_int);
    // From its corner or, without a point, in the middle.
    let at = |given: i64, from: f64, size: f64| if given == -1 { from + size / 2.0 } else { from + given as f64 * f.scale };
    let (x, y) = (at(given(0)?, f.left, f.width).round() as i64, at(given(1)?, f.top, f.height).round() as i64);
    let button = if low.ends_with('r') && low != "hover" { "right" } else if low.ends_with('m') { "middle" } else { "left" };
    let Some(o) = f.of else { return app::act_on_screen(rt, &low, (x as i32, y as i32)).map(|()| Value::Empty) };
    let more = if drag { a.get(2..5) } else if hover { None } else { a.get(2..3) }.unwrap_or_default();
    let (o, x, y) = app::what_is_at(rt, &o, x as i32, y as i32)?.map_or_else(|| (o.clone(), x, y), |(o, x, y)| (o, x.into(), y.into()));
    let all: Vec<Value> = [Value::Int(x), Value::Int(y)].into_iter().chain(more.iter().cloned()).collect();
    rt.log.as_testcomplete(|| Some(if drag { format!("The drag operation was performed with the {button} mouse button.") } else { format!("The image '{}' was clicked with the {button} mouse button.", item.name) }));
    asked(rt, &o, name, &all).map(|_| Value::Empty)
}

/// The set of a project, in any capitals.
fn items(rt: &Runtime, set: &str) -> Option<Rc<Vec<Item>>> {
    rt.project.images.get(&set.to_lowercase()).cloned()
}

/// `ImageRepository.Set`.
pub fn set(rt: &Runtime, name: &str) -> Option<Res<Value>> {
    items(rt, name).map(|items| Ok(Value::obj(Set { name: name.into(), items })))
}

/// The step, with its values in their order.
pub fn step(rt: &Runtime, set: &str, item: &str, action: &str, a: &[Value]) -> Res<Value> {
    let Some(items) = items(rt, set) else { return fail(format!("the project has no set of images '{set}'")) };
    let Some(i) = items.iter().find(|i| i.name.eq_ignore_ascii_case(item)) else { return fail(format!("the set of images '{set}' has no '{item}'")) };
    act(rt, i, action, a)
}

struct Set {
    name: String,
    items: Rc<Vec<Item>>,
}

impl Object for Set {
    fn describe(&self) -> String {
        format!("ImageRepository.{}", self.name)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        match self.items.iter().position(|i| i.name.eq_ignore_ascii_case(name)) {
            Some(at) => Ok(Value::obj(Control { set: self.name.clone(), items: self.items.clone(), at })),
            None => fail(format!("the set of images '{}' has no '{name}'", self.name)),
        }
    }
}

struct Control {
    set: String,
    items: Rc<Vec<Item>>,
    at: usize,
}

impl Object for Control {
    fn describe(&self) -> String {
        format!("ImageRepository.{}.{}", self.set, self.items[self.at].name)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        act(rt, &self.items[self.at], name, a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dots that do not repeat.
    fn noise(width: usize, height: usize) -> Picture {
        let mut n = 7u32;
        let rgb = (0..width * height * 3).map(|_| { n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345); (n >> 16) as u8 }).collect();
        Picture { left: 0, top: 0, width, height, rgb }
    }

    #[test]
    fn a_picture_is_found_in_another_one() {
        let all = noise(120, 90);
        let mut what = all.part(33, 41, 30, 12).unwrap();
        assert_eq!(place(&all, &what, 0, 0), Some((33, 41)));
        assert_eq!(place(&noise(20, 90), &what, 0, 0), None);
        // Ten pixels of another colour, and all of them a bit lighter.
        for i in 0..10 {
            let at = i * 97 % 360 * 3;
            what.rgb[at..at + 3].iter_mut().for_each(|c| *c = c.wrapping_add(128));
        }
        assert_eq!([(0, 0), (9, 0), (10, 0), (300, 0)].map(|(pixels, colour)| place(&all, &what, pixels, colour)), [None, None, Some((33, 41)), Some((33, 41))]);
        what.rgb.iter_mut().for_each(|c| *c = c.saturating_sub(3));
        assert_eq!((place(&all, &what, 10, 2), place(&all, &what, 10, 3)), (None, Some((33, 41))));
    }
}
