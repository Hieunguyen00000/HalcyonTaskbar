//! Settings the control panel can change. Language applies immediately.
//! Saving writes the same schema the C# app reads. Closing with unsaved edits
//! is an explicit choice: save, discard, or cancel.

use crate::config::{persisted_eq, AppConfig};
use crate::i18n;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseChoice {
    Save,
    Discard,
    Cancel,
}

#[derive(Clone)]
pub struct Portal {
    pub saved: AppConfig,
    pub draft: AppConfig,
}

impl Portal {
    pub fn open(cfg: AppConfig) -> Self {
        i18n::set(&cfg.language);
        Self { saved: cfg.clone(), draft: cfg }
    }

    pub fn dirty(&self) -> bool {
        !persisted_eq(&self.saved, &self.draft)
    }

    pub fn set_language(&mut self, lang: &str) {
        self.draft.language = i18n::normalize(lang).to_string();
        i18n::set(&self.draft.language);
    }

    pub fn set_weather(&mut self, weather: &str) {
        self.draft.apply_weather_override_selection(weather);
    }

    pub fn set_season(&mut self, season: &str) {
        self.draft.apply_season_selection(season);
    }

    pub fn save(&mut self) {
        self.draft.normalize();
        self.saved = self.draft.clone();
    }

    pub fn close(&mut self, choice: CloseChoice) -> bool {
        match choice {
            CloseChoice::Cancel => false,
            CloseChoice::Discard => {
                self.draft = self.saved.clone();
                i18n::set(&self.draft.language);
                true
            }
            CloseChoice::Save => {
                self.save();
                true
            }
        }
    }
}
