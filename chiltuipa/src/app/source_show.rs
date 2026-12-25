//! The `:source` command (#244): how a search row shows where it comes from, kept in the program's own settings.

use super::App;
use crate::config::SourceShow;
use chilpa_api::navigation::Screen;

impl App {
    /// `source icon | word | off` sets and saves it and says which; `source` alone says which is on.
    pub(super) fn set_source(&mut self, name: &str) -> Result<(), String> {
        if !name.is_empty() {
            let Some(show) = SourceShow::parse(name) else {
                return Err(self.api.t("source icon, source word or source off"));
            };
            self.config.source = show;
            self.config.save()?;
        }
        self.notice = format!("{}: {}", self.api.t("Source of a result"), self.config.source.name());
        Ok(())
    }

    /// How the source is shown: the word in screen reader mode whatever was chosen, because a reader says the
    /// row's words and no picture.
    pub fn source_show(&self) -> SourceShow {
        if self.reader.on { SourceShow::Word } else { self.config.source }
    }

    /// One line of the keys sheet on a search page: what the signs before the titles mean.
    pub(super) fn source_help(&mut self, lines: &mut Vec<(String, String)>) {
        if self.tabs.current().screen == Screen::Search && self.source_show() == SourceShow::Icon {
            lines.push((self.api.t("Sign before a title"), self.api.t("The icon or letters say where the result comes from; the line of the row under the cursor names it; :source word shows the words")));
        }
    }
}
