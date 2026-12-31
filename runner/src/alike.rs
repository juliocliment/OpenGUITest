//! Finds a picture that was taken with the screen at another scale. A program that adapts itself to the scale draws its texts and its boxes again, and no pixel is as it was:
//! they are compared by how alike they are, first whole and then in pieces, each of them in its place or very near it. A text that is another one fails in its piece, although
//! all the rest is the same.
//!
//! What is asked for was measured with a window of WinForms at 100 and at 150 % (31/12/2026): all the controls that were tried are found, in both directions, and none of them where it is not.

use crate::screen::Picture;
use std::ops::Range;

/// The scales that Windows offers, in dots per inch.
const SCALES: [u32; 5] = [96, 120, 144, 168, 192];
/// The width and the height do not grow the same: a text is as long as its letters.
const STRETCH: [f64; 3] = [0.96, 1.0, 1.04];
/// Side of each piece, and how far from its place it may be.
const PIECE: usize = 24;
const AWAY: usize = 3;
/// How alike the worst piece and all of them have to be; and what is so small that it has one or two pieces, where another text is not so different.
const WORST: f32 = 0.7;
const MEAN: f32 = 0.85;
const FEW: f32 = 0.88;
/// With less than this it is flat: there is nothing to compare.
const FLAT: f32 = 4.0;
/// How far the colour of all of it may be: the comparison of shapes does not see it.
const COLOUR: f32 = 25.0;
/// A picture smaller than this, once it has its size, is like many others.
const LEAST: usize = 12;

/// Where it is, how big it is there and by how much its size has been multiplied.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub left: usize,
    pub top: usize,
    pub width: usize,
    pub height: usize,
    pub scale: f64,
}

/// A picture in greys.
struct Grey {
    width: usize,
    height: usize,
    dots: Vec<f32>,
}

impl Grey {
    fn row(&self, y: usize, x: Range<usize>) -> &[f32] {
        &self.dots[y * self.width + x.start..y * self.width + x.end]
    }

    fn of(p: &Picture) -> Grey {
        Grey { width: p.width, height: p.height, dots: p.rgb.chunks_exact(3).map(|c| 0.299 * f32::from(c[0]) + 0.587 * f32::from(c[1]) + 0.114 * f32::from(c[2])).collect() }
    }

    /// Each row made again with `weights`, and turned: doing it twice does it all.
    fn turned(&self, weights: &[(usize, Vec<f32>)]) -> Grey {
        let mut out = Grey { width: self.height, height: weights.len(), dots: vec![0.0; self.height * weights.len()] };
        for y in 0..self.height {
            let row = self.row(y, 0..self.width);
            for (x, (from, w)) in weights.iter().enumerate() {
                out.dots[x * self.height + y] = row[*from..].iter().zip(w).map(|(a, b)| a * b).sum();
            }
        }
        out
    }

    /// With another size. When it is smaller, each point is the mean of those that it takes the place of.
    fn sized(&self, width: usize, height: usize) -> Grey {
        self.turned(&weights(self.width, width)).turned(&weights(self.height, height))
    }

    /// The edges of the letters are not as sharp in all the scales.
    fn soft(&self) -> Grey {
        self.turned(&softness(self.width)).turned(&softness(self.height))
    }

    /// With a frame of the colour of its edge.
    fn framed(&self, by: usize) -> Grey {
        let from = |n: usize, size: usize| n.saturating_sub(by).min(size - 1);
        let (width, height) = (self.width + 2 * by, self.height + 2 * by);
        Grey { width, height, dots: (0..height).flat_map(|y| (0..width).map(move |x| self.dots[from(y, self.height) * self.width + from(x, self.width)])).collect() }
    }

    fn part(&self, x: Range<usize>, y: Range<usize>) -> Grey {
        Grey { width: x.len(), height: y.len(), dots: y.flat_map(|y| self.row(y, x.clone()).iter().copied()).collect() }
    }

    /// Its mean, and how much its points go away from it.
    fn spread(&self) -> (f32, f32) {
        let n = self.dots.len().max(1) as f32;
        let mean = self.dots.iter().sum::<f32>() / n;
        (mean, (self.dots.iter().map(|d| (d - mean).powi(2)).sum::<f32>() / n).sqrt())
    }
}

fn weights(from: usize, to: usize) -> Vec<(usize, Vec<f32>)> {
    let step = from as f64 / to as f64;
    let reach = step.max(1.0);
    (0..to).map(|i| {
        let middle = (i as f64 + 0.5) * step - 0.5;
        let (first, last) = ((middle - reach).ceil().max(0.0) as usize, ((middle + reach).floor() as usize).min(from - 1));
        normal(first.min(from - 1), (first.min(from - 1)..=last).map(|x| (1.0 - (x as f64 - middle).abs() / reach).max(1e-6) as f32).collect())
    }).collect()
}

fn softness(size: usize) -> Vec<(usize, Vec<f32>)> {
    (0..size).map(|i| {
        let first = i.saturating_sub(3);
        normal(first, (first..=(i + 3).min(size - 1)).map(|x| (-0.5 * (x as f32 - i as f32).powi(2)).exp()).collect())
    }).collect()
}

fn normal(first: usize, mut w: Vec<f32>) -> (usize, Vec<f32>) {
    let all: f32 = w.iter().sum();
    w.iter_mut().for_each(|x| *x /= all);
    (first, w)
}

/// The sums of all the rectangles that begin in the corner, of the points and of their squares.
struct Sums {
    width: usize,
    one: Vec<f64>,
    two: Vec<f64>,
}

impl Sums {
    fn of(g: &Grey) -> Sums {
        let width = g.width + 1;
        let (mut one, mut two) = (vec![0.0; width * (g.height + 1)], vec![0.0; width * (g.height + 1)]);
        for y in 0..g.height {
            let (mut a, mut b) = (0.0, 0.0);
            for (x, d) in g.row(y, 0..g.width).iter().enumerate() {
                (a, b) = (a + f64::from(*d), b + f64::from(*d) * f64::from(*d));
                (one[(y + 1) * width + x + 1], two[(y + 1) * width + x + 1]) = (one[y * width + x + 1] + a, two[y * width + x + 1] + b);
            }
        }
        Sums { width, one, two }
    }

    fn within(&self, all: &[f64], x: usize, y: usize, w: usize, h: usize) -> f64 {
        all[(y + h) * self.width + x + w] + all[y * self.width + x] - all[y * self.width + x + w] - all[(y + h) * self.width + x]
    }
}

/// How alike `what` is to each place of `all`, from -1 to 1, in those rows. `each` receives it with where it is.
fn compare(all: &Grey, sums: &Sums, what: &Grey, rows: impl Iterator<Item = usize>, columns: Range<usize>, mut each: impl FnMut(f32, usize, usize)) {
    let (mean, spread) = what.spread();
    let n = what.dots.len() as f64;
    let own: Vec<f32> = what.dots.iter().map(|d| d - mean).collect();
    for y in rows {
        for x in columns.clone() {
            let sum = sums.within(&sums.one, x, y, what.width, what.height);
            let other = ((sums.within(&sums.two, x, y, what.width, what.height) - sum * sum / n) / n).max(0.0).sqrt();
            // A flat place is not like anything.
            if other < 1.0 || spread < 1.0 {
                each(0.0, x, y);
                continue;
            }
            let together: f32 = (0..what.height).map(|r| {
                all.row(y + r, x..x + what.width).iter().zip(&own[r * what.width..(r + 1) * what.width]).map(|(a, b)| a * b).sum::<f32>()
            }).sum();
            each((f64::from(together) / (n * other * f64::from(spread))) as f32, x, y);
        }
    }
}

/// How alike each piece is, near its place: the worst one, and the mean of all of them, where those that have more in them count more.
fn pieces(all: &Grey, what: &Grey, left: usize, top: usize) -> (f32, f32) {
    let many = |size: usize| ((size as f64 / PIECE as f64).round() as usize).max(1);
    let (columns, rows) = (many(what.width), many(what.height));
    let (mut worst, mut sum, mut weight) = (1.0f32, 0.0, 0.0);
    for r in 0..rows {
        for c in 0..columns {
            let (x, y) = (c * what.width / columns..(c + 1) * what.width / columns, r * what.height / rows..(r + 1) * what.height / rows);
            let piece = what.part(x.clone(), y.clone());
            let near = |from: usize, to: usize, end: usize| from.saturating_sub(AWAY)..(to + AWAY).min(end);
            let around = all.part(near(left + x.start, left + x.end, all.width), near(top + y.start, top + y.end, all.height));
            if around.width < piece.width || around.height < piece.height {
                return (0.0, 0.0);
            }
            let (mean, spread) = piece.spread();
            let mut best = 0.0f32;
            if spread < FLAT {
                let (other, its) = all.part((left + x.start).min(all.width - 1)..(left + x.end).min(all.width), (top + y.start).min(all.height - 1)..(top + y.end).min(all.height)).spread();
                best = if (mean - other).abs() < 20.0 && its < 12.0 { 1.0 } else { 0.0 };
            } else {
                compare(&around, &Sums::of(&around), &piece, 0..around.height - piece.height + 1, 0..around.width - piece.width + 1, |s, _, _| best = best.max(s));
            }
            worst = worst.min(best);
            if worst < WORST {
                return (worst, 0.0);
            }
            let w = spread.max(FLAT);
            (sum, weight) = (sum + best * w, weight + w);
        }
    }
    let mean = sum / weight;
    (worst, if rows * columns <= 2 && mean < FEW { 0.0 } else { mean })
}

fn colour(p: &Picture, x: Range<usize>, y: Range<usize>) -> [f32; 3] {
    let n = (x.len() * y.len()).max(1) as f32;
    let mut out = [0.0; 3];
    for y in y {
        for dot in p.rgb[(y * p.width + x.start) * 3..(y * p.width + x.end) * 3].chunks_exact(3) {
            (0..3).for_each(|i| out[i] += f32::from(dot[i]));
        }
    }
    out.map(|c| c / n)
}

/// Where a picture is, in another one that was taken with a screen of `dpi`, when that of the picture had another scale. The most alike.
pub fn find(all: &Picture, what: &Picture, dpi: u32) -> Option<Place> {
    let (whole, own) = (Grey::of(all), Grey::of(what));
    if own.spread().1 < FLAT || all.width == 0 || all.height == 0 {
        return None;
    }
    let soft = whole.soft();
    let shade = colour(what, 0..what.width, 0..what.height);
    let sums = Sums::of(&soft);
    // All that is looked for, each size apart.
    let mut work = Vec::new();
    for from in SCALES.iter().filter(|s| **s != dpi) {
        let scale = f64::from(dpi) / f64::from(*from);
        let size = |n: usize, stretch: f64| (n as f64 * scale * stretch).round() as usize;
        if size(what.width, 1.0) >= LEAST && size(what.height, 1.0) >= LEAST {
            work.extend(STRETCH.map(|x| (scale, size(what.width, x), size(what.height, 1.0))));
        }
    }
    // First with fewer points, to know where to look.
    let small: Vec<(usize, Grey, Sums)> = (1..=4).map(|by| {
        let g = soft.sized((soft.width / by).max(1), (soft.height / by).max(1));
        let s = Sums::of(&g);
        (by, g, s)
    }).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let look = |&(scale, width, height): &(f64, usize, usize)| -> Option<(f32, Place)> {
        let (by, few, sums_few) = &small[(width.min(height) / 8).clamp(1, 4) - 1];
        let sample = own.sized(width, height).soft().sized((width / by).max(1), (height / by).max(1));
        if sample.width > few.width || sample.height > few.height {
            return None;
        }
        let mut near: Vec<(f32, usize, usize)> = Vec::new();
        compare(few, sums_few, &sample, 0..few.height - sample.height + 1, 0..few.width - sample.width + 1, |s, x, y| {
            const MOST: usize = 8;
            if s < 0.5 || near.len() == MOST && s <= near[MOST - 1].0 {
                return;
            }
            // Only the best one of those that are together.
            if let Some(i) = near.iter().position(|n| n.1.abs_diff(x) <= 3 && n.2.abs_diff(y) <= 3) {
                if near[i].0 >= s {
                    return;
                }
                near.remove(i);
            }
            near.push((s, x, y));
            near.sort_by(|a, b| b.0.total_cmp(&a.0));
            near.truncate(MOST);
        });
        let mut best: Option<(f32, Place)> = None;
        for tall in STRETCH {
            let high = (height as f64 * tall).round() as usize;
            let sample = own.sized(width, high).soft();
            if width > soft.width || high > soft.height {
                continue;
            }
            for (_, x, y) in &near {
                let around = |at: usize, end: usize| (at * by).saturating_sub(by + 2).min(end)..(at * by + by + 3).min(end + 1);
                let mut at = (0.0f32, 0, 0);
                compare(&soft, &sums, &sample, around(*y, soft.height - high), around(*x, soft.width - width), |s, x, y| if s > at.0 { at = (s, x, y) });
                let (_, left, top) = at;
                if at.0 < 0.6 {
                    continue;
                }
                let (worst, mean) = pieces(&soft, &sample, left, top);
                let there = colour(all, left..left + width, top..top + high);
                if worst >= WORST && mean >= MEAN && (0..3).all(|i| (shade[i] - there[i]).abs() <= COLOUR) && best.is_none_or(|b| worst + mean > b.0) {
                    best = Some((worst + mean, Place { left, top, width, height: high, scale }));
                }
            }
        }
        best
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(work.len());
    std::thread::scope(|s| {
        let all: Vec<_> = (0..threads).map(|_| s.spawn(|| {
            let mut best: Option<(f32, Place)> = None;
            while let Some(w) = work.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                best = best.into_iter().chain(look(w)).max_by(|a, b| a.0.total_cmp(&b.0));
            }
            best
        })).collect();
        all.into_iter().filter_map(|t| t.join().ok().flatten()).max_by(|a, b| a.0.total_cmp(&b.0))
    }).map(|b| b.1)
}

/// How alike two pictures of a control are, each one whole, from 0 to 1. They may have been taken at another scale, but not have another shape. Nothing when one of them is flat, as an empty
/// box: it says nothing.
pub fn likeness(a: &Picture, b: &Picture) -> Option<f64> {
    let (one, other) = (Grey::of(a), Grey::of(b));
    if a.width.min(a.height).min(b.width).min(b.height) < LEAST || one.spread().1 < FLAT || other.spread().1 < FLAT {
        return None;
    }
    let by = |n: usize, m: usize| m as f64 / n as f64;
    let (wide, high) = (by(a.width, b.width), by(a.height, b.height));
    let (shade, there) = (colour(a, 0..a.width, 0..a.height), colour(b, 0..b.width, 0..b.height));
    if !(0.9..=1.1).contains(&(wide / high)) || !(0.45..=2.2).contains(&wide) || (0..3).any(|i| (shade[i] - there[i]).abs() > COLOUR) {
        return Some(0.0);
    }
    // To the size of the smallest one: what a picture does not have cannot be made up.
    let (own, all) = if wide < 1.0 { (&one, &other) } else { (&other, &one) };
    let same = (a.width.abs_diff(b.width), a.height.abs_diff(b.height)) <= (1, 1);
    // Each scale leaves another border around.
    let edge = if same { 2 } else { 8 };
    let all = all.framed(edge).soft();
    let sums = Sums::of(&all);
    let mut best = 0.0f64;
    let stretch: &[f64] = if same { &[1.0] } else { &STRETCH };
    for (x, y) in stretch.iter().flat_map(|x| stretch.iter().map(move |y| (x, y))) {
        let size = |n: usize, by: f64| (((n - 2 * edge) as f64 * by).round() as usize).min(n);
        let sample = own.sized(size(all.width, *x), size(all.height, *y)).soft();
        let mut at = (0.0f32, 0, 0);
        compare(&all, &sums, &sample, 0..all.height - sample.height + 1, 0..all.width - sample.width + 1, |s, x, y| if s > at.0 { at = (s, x, y) });
        let (worst, mean) = if at.0 < 0.6 { (0.0, 0.0) } else { pieces(&all, &sample, at.1, at.2) };
        if worst >= WORST && mean >= MEAN {
            best = best.max(f64::from(mean));
        }
    }
    Some(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same window at 100 and at 150 %. The things of the second one: from where, and how big.
    const THINGS: [(&str, [usize; 4]); 13] = [
        ("add", [190, 725, 300, 51]), ("pay", [1118, 764, 184, 58]), ("extra", [190, 480, 175, 22]), ("card", [190, 312, 205, 22]), ("drink", [190, 372, 300, 36]), ("regular", [190, 433, 95, 22]),
        ("large", [318, 433, 140, 22]), ("logo", [30, 90, 55, 60]), ("title", [105, 90, 195, 34]), ("quantity", [190, 563, 105, 34]), ("customer", [54, 270, 82, 24]), ("extras", [54, 482, 52, 22]), ("order", [18, 46, 56, 24]),
    ];

    fn windows() -> [Picture; 2] {
        ["100", "150"].map(|n| crate::screen::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("src/scales/{n}.png"))).unwrap())
    }

    fn part(p: &Picture, [x, y, w, h]: [usize; 4]) -> Picture {
        p.part(p.left + x as i32, p.top + y as i32, w, h).unwrap()
    }

    #[test]
    fn a_control_is_found_at_another_scale() {
        let [small, big] = windows();
        let mut wrong = Vec::new();
        for (name, area) in THINGS {
            let less = area.map(|n| (n as f64 / 1.5).round() as usize);
            for (all, what, dpi, there) in [(&small, part(&big, area), 96, less), (&big, part(&small, less), 144, area)] {
                let found = find(all, &what, dpi);
                // The middle, where it is clicked, has to be inside of it.
                let right = found.is_some_and(|f| {
                    let middle = |from: usize, size: usize| from + size / 2;
                    middle(f.left, f.width).abs_diff(middle(there[0], there[2])) * 4 < there[2] && middle(f.top, f.height).abs_diff(middle(there[1], there[3])) * 3 < there[3]
                });
                if !right {
                    wrong.push((name, dpi, found));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Each control is like itself, and never like another one. At another scale some of them are not recognised: then nothing is chosen.
    #[test]
    fn a_control_is_like_itself() {
        let [small, big] = windows();
        let (mut wrong, mut known) = (Vec::new(), 0);
        // Where each one is in the other window: not exactly where the scale says.
        let there = THINGS.map(|(name, area)| (name, find(&small, &part(&big, area), 96).map(|f| part(&small, [f.left, f.top, f.width, f.height])).unwrap()));
        for (name, area) in THINGS {
            for (other, its) in &there {
                let alike = likeness(&part(&big, area), its);
                match alike.is_some_and(|a| a > 0.0) {
                    true if name == *other => known += 1,
                    true => wrong.push((name, *other, alike)),
                    false => {}
                }
            }
            assert!(likeness(&part(&big, area), &part(&big, area)).is_some_and(|a| a > 0.99), "{name}");
        }
        assert!(wrong.is_empty() && known >= 10, "{known} {wrong:#?}");
        // An empty box says nothing.
        let flat = |shade: u8| Picture { left: 0, top: 0, width: 40, height: 20, rgb: vec![shade; 2400] };
        assert_eq!(likeness(&flat(250), &flat(250)), None);
    }

    #[test]
    fn what_is_not_there_is_not_found() {
        let [small, big] = windows();
        let mut wrong = Vec::new();
        for (name, area) in THINGS {
            // The window, without it: painted as what is around.
            let mut without = part(&small, [0, 0, small.width, small.height]);
            let less = area.map(|n| (n as f64 / 1.5).round() as usize);
            let shade = { let at = ((less[1] - 6) * small.width + less[0] - 7) * 3; small.rgb[at..at + 3].to_vec() };
            for y in less[1] - 8..less[1] + less[3] + 3 {
                for x in less[0] - 6..less[0] + less[2] + 6 {
                    without.rgb[(y * small.width + x) * 3..][..3].copy_from_slice(&shade);
                }
            }
            wrong.extend(find(&without, &part(&big, area), 96).map(|f| (name, f)));
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
