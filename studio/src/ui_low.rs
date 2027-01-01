//! What is below the middle: the run, the problems and the search share the place, each one in its tab.

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Low {
    Run,
    Problems,
    Search,
    Stops,
}

/// Which one is seen, and where `F4` goes.
#[derive(Default)]
pub(super) struct Lows {
    pub now: Option<Low>,
    /// Of the problems and the search, the last one seen: a run that comes in front does not change it.
    pub found: Option<Low>,
    /// Somebody is typing in the search: a pause does not take its box away, or the keys would reach the steps.
    pub typing: bool,
}

impl Lows {
    /// With another suite, only the run stays.
    pub fn forget(&mut self) {
        *self = Lows { now: self.now.filter(|l| *l == Low::Run), ..Default::default() };
    }
}

impl Studio {
    /// The one that is seen. Without a suite there is only the run.
    pub(super) fn low(&self) -> Option<Low> {
        self.lows.now.filter(|l| *l == Low::Run || self.session.suite.is_some())
    }

    /// Puts one in front of the others.
    pub(super) fn show_low(&mut self, which: Low) {
        self.lows.now = Some(which);
        if matches!(which, Low::Problems | Low::Search) {
            self.lows.found = Some(which);
        }
    }

    /// Its button: it opens it, or closes it when it is the one in front.
    pub(super) fn press_low(&mut self, which: Low) {
        if self.low() == Some(which) { self.close_low() } else { self.show_low(which) }
    }

    pub(super) fn close_low(&mut self) {
        if self.lows.now == self.lows.found {
            self.lows.found = None;
        }
        self.lows.now = None;
    }

    pub(super) fn low_side(&mut self, ui: &mut Ui) {
        let now = self.low();
        self.lows.typing = now == Some(Low::Search) && ui.memory(|m| m.focused().is_some());
        let Some(now) = now else { return };
        // Stopped there is more to see: it has its own height, nearly half of the window.
        let stopped = now == Low::Run && self.halt_shown().is_some();
        let (name, height, least) = if stopped { ("run stopped", (ui.available_height() * 0.45).clamp(260.0, 560.0), 200.0) } else { ("low", 260.0, 150.0) };
        low_panel(ui, name, Frame::new().fill(look().panel), height, least, |ui| {
            if self.session.suite.is_some() {
                let problems = match self.health.errors().unwrap_or(0) {
                    0 => t!("Problems").to_string(),
                    n => format!("{} ({n})", t!("Problems")),
                };
                let stops = match self.how_many_stops() {
                    0 => t!("Breakpoints").to_string(),
                    n => format!("{} ({n})", t!("Breakpoints")),
                };
                let all = [(Low::Run, icon::ACTIVITY, t!("Run¦noun").to_string()), (Low::Problems, icon::WARNING, problems), (Low::Search, icon::SEARCH, t!("Search¦noun").to_string()), (Low::Stops, icon::RECORD, stops)];
                let pressed = ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    theme::sides(ui, &all.each_ref().map(|(which, symbol, name)| (*symbol, name.clone(), *which == now)))
                }).inner;
                if let Some(i) = pressed {
                    self.show_low(all[i].0);
                }
            }
            Frame::new().inner_margin(Margin::symmetric(12, 6)).show(ui, |ui| match now {
                Low::Run => self.run_panel(ui),
                Low::Problems => self.health_panel(ui),
                Low::Search => self.search_panel(ui),
                Low::Stops => self.stops_panel(ui),
            });
        });
    }
}
