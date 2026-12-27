//! Messages exchanged with the runner: a list of values, preceded by its length in bytes.
//! The runner has the same code in `agent.rs`.

use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Debug)]
pub enum Val {
    Nil,
    Int(i64),
    Float(f64),
    Bool(bool),
    Date(f64),
    Str(String),
    /// Address of a Delphi object.
    Obj(u32),
    List(Vec<Val>),
}

impl Val {
    pub fn int(&self) -> i64 {
        match self {
            Val::Int(i) => *i,
            Val::Bool(b) => i64::from(*b),
            Val::Obj(o) => i64::from(*o),
            Val::Float(f) | Val::Date(f) => *f as i64,
            _ => 0,
        }
    }
    pub fn str(&self) -> &str {
        if let Val::Str(s) = self { s } else { "" }
    }
    pub fn list(&self) -> &[Val] {
        if let Val::List(l) = self { l } else { &[] }
    }
}

pub fn write(v: &Val, out: &mut Vec<u8>) {
    match v {
        Val::Nil => out.push(0),
        Val::Int(i) => {
            out.push(1);
            out.extend(i.to_le_bytes());
        }
        Val::Float(f) => {
            out.push(2);
            out.extend(f.to_le_bytes());
        }
        Val::Bool(b) => out.extend([3, u8::from(*b)]),
        Val::Str(s) => {
            out.push(4);
            out.extend((s.len() as u32).to_le_bytes());
            out.extend(s.as_bytes());
        }
        Val::Obj(o) => {
            out.push(5);
            out.extend(o.to_le_bytes());
        }
        Val::List(l) => {
            out.push(6);
            out.extend((l.len() as u32).to_le_bytes());
            l.iter().for_each(|v| write(v, out));
        }
        Val::Date(d) => {
            out.push(7);
            out.extend(d.to_le_bytes());
        }
    }
}

pub fn read(b: &mut &[u8]) -> Option<Val> {
    fn take<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
        if b.len() < n {
            return None;
        }
        let (head, tail) = b.split_at(n);
        *b = tail;
        Some(head)
    }
    let size = |b: &mut &[u8]| Some(u32::from_le_bytes(take(b, 4)?.try_into().ok()?) as usize);
    Some(match take(b, 1)?[0] {
        0 => Val::Nil,
        1 => Val::Int(i64::from_le_bytes(take(b, 8)?.try_into().ok()?)),
        2 => Val::Float(f64::from_le_bytes(take(b, 8)?.try_into().ok()?)),
        3 => Val::Bool(take(b, 1)?[0] != 0),
        4 => {
            let n = size(b)?;
            Val::Str(String::from_utf8_lossy(take(b, n)?).into_owned())
        }
        5 => Val::Obj(u32::from_le_bytes(take(b, 4)?.try_into().ok()?)),
        6 => {
            let n = size(b)?;
            let mut l = Vec::new();
            for _ in 0..n {
                l.push(read(b)?);
            }
            Val::List(l)
        }
        7 => Val::Date(f64::from_le_bytes(take(b, 8)?.try_into().ok()?)),
        _ => return None,
    })
}
