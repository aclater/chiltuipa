//! The outputs page's seam: opens it, hands it the keys, and carries out
//! what it asks through the facade.
//!
//! Invariants: the page is `Some` exactly while it is open and then takes
//! every key; a choice goes through `use_output_as_chosen`, so the facade
//! alone writes Chilpa's settings and moves what is playing; while the page
//! is open the facade keeps the list current (`watch_outputs`); a failure to
//! list outputs is kept in `outputs_trouble` and drawn in the bar.

use super::App;
use chilpa_outputs::{Model, Request};
use crossterm::event::KeyEvent;

impl App {
    pub(super) fn open_outputs(&mut self) {
        self.sheet = None;
        self.menu = None;
        self.queue = None;
        self.api.watch_outputs(true);
        let (chosen, _) = self.api.chosen_output();
        self.outputs = Some(Model::new(chilpa_outputs::read(&self.api), chosen, self.api.output_route()));
    }

    pub(super) fn outputs_key(&mut self, event: KeyEvent) {
        let (Some(input), Some(mut page)) = (chilpa_tui_outputs::input(event), self.outputs.take()) else { return };
        match page.input(input) {
            Request::Nothing => {}
            Request::Close => {
                self.api.watch_outputs(false);
                return;
            }
            Request::Use(id) => {
                let name = page.current().map(|i| i.label.clone()).unwrap_or_default();
                self.api.use_output_as_chosen(&id);
                self.outputs_seen = u64::MAX;
                page.notice = chilpa_i18n::t_args("Asked Chilpa to use \"{}\".", &[&name]);
            }
        }
        self.outputs = Some(page);
    }

    /// The lists, the choice and the route again, from the facade; what the engine said about the last choice goes under the list.
    pub(super) fn outputs_refresh(&mut self) {
        let (chosen, _) = self.api.chosen_output();
        let (groups, route, error) = (chilpa_outputs::read(&self.api), self.api.output_route(), self.now.error.clone());
        if let Some(page) = &mut self.outputs {
            page.update(groups, chosen, route);
            if !error.is_empty() {
                page.notice = error;
            }
        }
    }
}
