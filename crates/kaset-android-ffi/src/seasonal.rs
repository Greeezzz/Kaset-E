//! Permukaan FFI untuk Seasonal Events, Daily Quest, Collectible Bertahun, dan Profile Border.
//!
//! Seluruh logika bisnis berada di `kaset_core::seasonal_event`.

use super::*;

use kaset_core::seasonal_event::{
    self, ActiveSeasonalEvent, DailyQuestStatus, ProfileRewards, RegionalEventMode,
    SeasonalEvaluationResult, SeasonalSettings,
};

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidDailyQuest {
    pub id: String,
    pub title: String,
    pub current: i64,
    pub target: i64,
    pub points: u32,
    pub completed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidSeasonalEvent {
    pub event_key: String,
    pub kind: String,
    pub year: i32,
    pub title: String,
    pub accent_hex: String,
    pub start_date: String,
    pub end_date: String,
    pub points: u32,
    pub collectible_id: String,
    pub collectible_unlocked: bool,
    pub border_id: String,
    pub border_unlocked: bool,
    pub daily_quests: Vec<AndroidDailyQuest>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidSeasonalEvaluation {
    pub active_events: Vec<AndroidSeasonalEvent>,
    pub newly_unlocked_collectibles: Vec<String>,
    pub newly_unlocked_borders: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidProfileRewards {
    pub equipped_border: Option<String>,
    pub unlocked_borders: Vec<String>,
    pub unlocked_collectibles: Vec<String>,
    pub featured_collectibles: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidSeasonalSettings {
    pub enabled: bool,
    pub theme_override: bool,
    /// `"auto"` | `"always"` | `"off"`
    pub include_id_events: String,
}

fn map_quest(q: DailyQuestStatus) -> AndroidDailyQuest {
    AndroidDailyQuest {
        id: q.id,
        title: q.title,
        current: q.current,
        target: q.target,
        points: q.points,
        completed: q.completed,
    }
}

fn map_event(e: ActiveSeasonalEvent) -> AndroidSeasonalEvent {
    AndroidSeasonalEvent {
        event_key: e.event_key,
        kind: e.kind.slug().to_string(),
        year: e.year,
        title: e.title,
        accent_hex: e.accent_hex,
        start_date: e.start_date,
        end_date: e.end_date,
        points: e.points,
        collectible_id: e.collectible_id,
        collectible_unlocked: e.collectible_unlocked,
        border_id: e.border_id,
        border_unlocked: e.border_unlocked,
        daily_quests: e.daily_quests.into_iter().map(map_quest).collect(),
    }
}

fn map_eval(r: SeasonalEvaluationResult) -> AndroidSeasonalEvaluation {
    AndroidSeasonalEvaluation {
        active_events: r.active_events.into_iter().map(map_event).collect(),
        newly_unlocked_collectibles: r.newly_unlocked_collectibles,
        newly_unlocked_borders: r.newly_unlocked_borders,
    }
}

fn map_rewards(r: ProfileRewards) -> AndroidProfileRewards {
    AndroidProfileRewards {
        equipped_border: r.equipped_border,
        unlocked_borders: r.unlocked_borders,
        unlocked_collectibles: r.unlocked_collectibles,
        featured_collectibles: r.featured_collectibles,
    }
}

fn map_settings(s: SeasonalSettings) -> AndroidSeasonalSettings {
    AndroidSeasonalSettings {
        enabled: s.enabled,
        theme_override: s.theme_override,
        include_id_events: s.include_id_events.as_str().to_string(),
    }
}

fn now_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[uniffi::export]
impl KasetCoreHandle {
    /// Evaluasi event aktif hari ini, progres Daily Quest, dan buka hadiah Collectible/Border.
    pub fn evaluate_seasonal_events(
        &self,
        tz_offset_min: i32,
        lang: String,
    ) -> Result<AndroidSeasonalEvaluation, FfiError> {
        let res = seasonal_event::evaluate_seasonal_events(
            &self.state.db,
            now_epoch_ms(),
            tz_offset_min,
            &lang,
        )
        .map_err(FfiError::from)?;
        Ok(map_eval(res))
    }

    /// Catat interaksi harian (like / tambah ke playlist) untuk Daily Quest.
    pub fn record_seasonal_interaction(&self, tz_offset_min: i32) -> Result<(), FfiError> {
        seasonal_event::record_daily_interaction(&self.state.db, now_epoch_ms(), tz_offset_min)
            .map_err(FfiError::from)
    }

    /// Ambil daftar border & collectible profil saat ini.
    pub fn get_profile_rewards(&self) -> AndroidProfileRewards {
        map_rewards(seasonal_event::get_profile_rewards(&self.state.db))
    }

    /// Pasang atau lepas border profil (`None` / string kosong = lepas).
    pub fn set_equipped_border(
        &self,
        border_id: Option<String>,
    ) -> Result<AndroidProfileRewards, FfiError> {
        seasonal_event::set_equipped_border(&self.state.db, border_id.as_deref())
            .map_err(FfiError::from)?;
        Ok(map_rewards(seasonal_event::get_profile_rewards(
            &self.state.db,
        )))
    }

    /// Atur collectible yang dipajang di profil (maksimal 3).
    pub fn set_featured_collectibles(
        &self,
        collectible_ids: Vec<String>,
    ) -> Result<AndroidProfileRewards, FfiError> {
        seasonal_event::set_featured_collectibles(&self.state.db, &collectible_ids)
            .map_err(FfiError::from)?;
        Ok(map_rewards(seasonal_event::get_profile_rewards(
            &self.state.db,
        )))
    }

    /// Ambil pengaturan Seasonal Events.
    pub fn get_seasonal_settings(&self) -> AndroidSeasonalSettings {
        map_settings(seasonal_event::load_seasonal_settings(&self.state.db))
    }

    /// Simpan pengaturan Seasonal Events.
    pub fn set_seasonal_settings(
        &self,
        settings: AndroidSeasonalSettings,
    ) -> Result<AndroidSeasonalSettings, FfiError> {
        let core = SeasonalSettings {
            enabled: settings.enabled,
            theme_override: settings.theme_override,
            include_id_events: RegionalEventMode::from_str_lossy(&settings.include_id_events),
        };
        seasonal_event::save_seasonal_settings(&self.state.db, &core).map_err(FfiError::from)?;
        Ok(map_settings(core))
    }
}
