use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::AppError;
use crate::course::Exercise;
use crate::course_shard::VoiceEngineKind;
use crate::practice::{PASS_PROPORTION, PracticeModeKind, SessionScore};
use crate::progress::{OpenResponseTask, PausedPractice, PausedPracticeStateKind, SavedExerciseResult, SavedOpenResponse, SavedOpenResponseGrade};
use crate::review::ReviewCard;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewDirectionKind {
    TargetToSource,
    SourceToTarget,
    Mixed,
}

/// Which recorded voice set plays. `Auto` uses the Zonos voice, and for a clip without a Zonos recording the macOS voice for one- and
/// two-word clips and the Kokoro voice for longer ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioEngineKind {
    Auto,
    Kokoro,
    MacosSay,
    Zonos,
}

const AUTO_SHORT_CLIP_WORD_LIMIT: usize = 2;

impl AudioEngineKind {
    pub const ALL: [AudioEngineKind; 4] = [AudioEngineKind::Auto, AudioEngineKind::Kokoro, AudioEngineKind::MacosSay, AudioEngineKind::Zonos];

    /// `Auto` and each of `recorded_engines`, or none when fewer than two engines recorded the course's clips.
    pub fn choices_for_course(recorded_engines: &[VoiceEngineKind]) -> Vec<AudioEngineKind> {
        if recorded_engines.len() < 2 {
            return Vec::new();
        }

        let recorded_choices = recorded_engines.iter().copied().map(AudioEngineKind::from);

        std::iter::once(AudioEngineKind::Auto).chain(recorded_choices).collect()
    }

    /// Every engine for the clip, most preferred first and the rest in `VoiceEngineKind::ALL` order; every line of a dialogue gets
    /// the same order.
    pub fn voice_engine_preference_for_clip(self, spoken_text: &str, voice_choice: &VoiceChoiceKind) -> VoiceEnginePreference {
        let mut engines_in_order: Vec<VoiceEngineKind> = self.preferred_voice_engines(longest_word_count(spoken_text, voice_choice));
        let unpreferred_engines: Vec<VoiceEngineKind> =
            VoiceEngineKind::ALL.into_iter().filter(|engine| !engines_in_order.contains(engine)).collect();

        engines_in_order.extend(unpreferred_engines);

        VoiceEnginePreference { engines_in_order }
    }

    fn preferred_voice_engines(self, longest_word_count: usize) -> Vec<VoiceEngineKind> {
        match self {
            AudioEngineKind::Kokoro => vec![VoiceEngineKind::Kokoro],
            AudioEngineKind::MacosSay => vec![VoiceEngineKind::MacosSay],
            AudioEngineKind::Zonos => vec![VoiceEngineKind::Zonos],
            AudioEngineKind::Auto if longest_word_count <= AUTO_SHORT_CLIP_WORD_LIMIT => vec![VoiceEngineKind::Zonos, VoiceEngineKind::MacosSay],
            AudioEngineKind::Auto => vec![VoiceEngineKind::Zonos, VoiceEngineKind::Kokoro],
        }
    }
}

impl From<VoiceEngineKind> for AudioEngineKind {
    fn from(engine: VoiceEngineKind) -> AudioEngineKind {
        match engine {
            VoiceEngineKind::Kokoro => AudioEngineKind::Kokoro,
            VoiceEngineKind::MacosSay => AudioEngineKind::MacosSay,
            VoiceEngineKind::Zonos => AudioEngineKind::Zonos,
        }
    }
}

/// The engines whose recordings a clip plays from, most preferred first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceEnginePreference {
    engines_in_order: Vec<VoiceEngineKind>,
}

impl VoiceEnginePreference {
    /// The recording of the most preferred engine that has one.
    pub fn first_recorded<'a, Recording>(&self, recordings_by_engine: &'a BTreeMap<VoiceEngineKind, Recording>) -> Option<&'a Recording> {
        self.engines_in_order.iter().find_map(|engine| recordings_by_engine.get(engine))
    }
}

fn longest_word_count(spoken_text: &str, voice_choice: &VoiceChoiceKind) -> usize {
    match voice_choice {
        VoiceChoiceKind::OwnText => word_count(spoken_text),
        VoiceChoiceKind::WholeDialogue { line_texts } => line_texts.iter().map(|line_text| word_count(line_text)).max().unwrap_or(0),
    }
}

fn word_count(text: &str) -> usize {
    text.split_whitespace().count()
}

/// Which texts decide the recording set a clip plays from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum VoiceChoiceKind {
    #[default]
    OwnText,
    WholeDialogue {
        line_texts: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "default_show_translations")]
    pub show_translations: bool,
    #[serde(default)]
    pub slow_audio: bool,
    #[serde(default = "default_review_direction")]
    pub review_direction: ReviewDirectionKind,
    #[serde(default = "default_audio_engine")]
    pub audio_engine: AudioEngineKind,
    /// The course the learner opened last.
    #[serde(default)]
    pub last_course_id: Option<String>,
    /// Whether the web app downloads the grading model in the background.
    #[serde(default = "default_download_grading_model")]
    pub download_grading_model: bool,
}

fn default_download_grading_model() -> bool {
    true
}

fn default_audio_engine() -> AudioEngineKind {
    AudioEngineKind::Auto
}

fn default_show_translations() -> bool {
    true
}

fn default_review_direction() -> ReviewDirectionKind {
    ReviewDirectionKind::TargetToSource
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            show_translations: default_show_translations(),
            slow_audio: false,
            review_direction: default_review_direction(),
            audio_engine: default_audio_engine(),
            last_course_id: None,
            download_grading_model: default_download_grading_model(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnitStatusKind {
    #[default]
    NotStarted,
    InProgress,
    Completed,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "StoredUnitProgress")]
pub struct UnitProgress {
    pub status: UnitStatusKind,
    pub best_proportion: f64,
    pub attempt_count: u32,
}

impl UnitProgress {
    pub fn is_completed(&self) -> bool {
        self.status == UnitStatusKind::Completed
    }

    pub fn is_quiz_taken(&self) -> bool {
        self.attempt_count > 0
    }

    pub fn best_score_percent(&self) -> u32 {
        (self.best_proportion * 100.0).round() as u32
    }
}

/// A unit record as saved; records saved before `status` existed carry `started` and `completed` instead.
#[derive(Deserialize)]
struct StoredUnitProgress {
    #[serde(default)]
    status: Option<UnitStatusKind>,
    #[serde(default)]
    started: bool,
    #[serde(default)]
    completed: bool,
    #[serde(default)]
    best_proportion: f64,
    #[serde(default)]
    attempt_count: u32,
}

impl From<StoredUnitProgress> for UnitProgress {
    fn from(stored: StoredUnitProgress) -> UnitProgress {
        let status: UnitStatusKind = match stored.status {
            Some(status) => status,
            None if stored.completed => UnitStatusKind::Completed,
            None if stored.started || stored.attempt_count > 0 => UnitStatusKind::InProgress,
            None => UnitStatusKind::NotStarted,
        };

        UnitProgress {
            status,
            best_proportion: stored.best_proportion,
            attempt_count: stored.attempt_count,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuizResult {
    pub unit_id: String,
    pub best_score_percent: u32,
    pub attempt_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PracticeOutcome {
    pub passed: bool,
    pub words_added_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueuedCards {
    pub added_count: usize,
    pub made_due_count: usize,
}

/// One course's review deck and unit results.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CourseProgress {
    #[serde(default)]
    pub cards: BTreeMap<String, ReviewCard>,
    #[serde(default)]
    pub units: BTreeMap<String, UnitProgress>,
    /// By unit id.
    #[serde(default)]
    pub paused_practices: BTreeMap<String, PausedPractice>,
    /// By `open_response_task_key`.
    #[serde(default)]
    pub open_responses: BTreeMap<String, SavedOpenResponse>,
}

impl CourseProgress {
    pub fn unit_progress(&self, unit_id: &str) -> UnitProgress {
        self.units.get(unit_id).cloned().unwrap_or_default()
    }

    /// A pass completes the unit; any other attempt leaves a completed unit completed and an unfinished one in progress.
    pub fn record_unit_attempt(&mut self, unit_id: &str, proportion: f64, pass_proportion: f64) {
        let previous: UnitProgress = self.unit_progress(unit_id);
        let status: UnitStatusKind = if previous.is_completed() || proportion >= pass_proportion {
            UnitStatusKind::Completed
        } else {
            UnitStatusKind::InProgress
        };

        self.units.insert(
            unit_id.to_string(),
            UnitProgress {
                status,
                best_proportion: previous.best_proportion.max(proportion),
                attempt_count: previous.attempt_count + 1,
            },
        );
    }

    /// Moves a not started unit to in progress; leaves any other status as it is.
    pub fn start_unit(&mut self, unit_id: &str) {
        let unit_progress: &mut UnitProgress = self.units.entry(unit_id.to_string()).or_default();

        if unit_progress.status == UnitStatusKind::NotStarted {
            unit_progress.status = UnitStatusKind::InProgress;
        }
    }

    /// Keeps the best score and the attempt count.
    pub fn set_unit_status(&mut self, unit_id: &str, status: UnitStatusKind) {
        self.units.entry(unit_id.to_string()).or_default().status = status;
    }

    /// Replaces any paused practice of the unit.
    pub fn start_full_practice(&mut self, unit_id: &str, exercises: &[Exercise]) -> PausedPractice {
        let paused_practice: PausedPractice = PausedPractice::new(exercises);

        self.paused_practices.insert(unit_id.to_string(), paused_practice.clone());

        paused_practice
    }

    /// Does nothing when the unit has no paused practice.
    pub fn record_full_practice_result(&mut self, unit_id: &str, result: SavedExerciseResult) {
        if let Some(paused_practice) = self.paused_practices.get_mut(unit_id) {
            paused_practice.record_result(result);
        }
    }

    pub fn paused_practice_state(&self, unit_id: &str, exercises: &[Exercise]) -> PausedPracticeStateKind {
        match self.paused_practices.get(unit_id) {
            None => PausedPracticeStateKind::NotPaused,
            Some(paused_practice) if paused_practice.matches_exercises(exercises) => PausedPracticeStateKind::Resumable(paused_practice.clone()),
            Some(_) => PausedPracticeStateKind::ExercisesChanged,
        }
    }

    pub fn clear_paused_practice(&mut self, unit_id: &str) {
        self.paused_practices.remove(unit_id);
    }

    /// Replaces the task's saved answer and its grade.
    pub fn save_open_response_answer(&mut self, task_key: &str, task: OpenResponseTask, answer_text: &str, answered_milliseconds: i64) {
        let saved_open_response: SavedOpenResponse = SavedOpenResponse {
            task,
            answer_text: answer_text.to_string(),
            answered_milliseconds,
            grade: None,
        };

        self.open_responses.insert(task_key.to_string(), saved_open_response);
    }

    /// Does nothing once the answer given at `answered_milliseconds` is no longer the task's saved one.
    pub fn record_open_response_grade(&mut self, task_key: &str, answered_milliseconds: i64, grade: SavedOpenResponseGrade) {
        let saved_open_response: Option<&mut SavedOpenResponse> = self.open_responses.get_mut(task_key);

        let Some(saved_open_response) = saved_open_response
        else {
            return;
        };

        if saved_open_response.answered_milliseconds != answered_milliseconds {
            return;
        }

        saved_open_response.grade = Some(grade);
    }

    pub fn saved_open_response(&self, task_key: &str) -> Option<&SavedOpenResponse> {
        self.open_responses.get(task_key)
    }

    /// With their task keys, the earliest answered first.
    pub fn ungraded_open_responses(&self) -> Vec<(String, SavedOpenResponse)> {
        let mut ungraded_open_responses: Vec<(String, SavedOpenResponse)> = self
            .open_responses
            .iter()
            .filter(|(_, saved_open_response)| saved_open_response.grade.is_none())
            .map(|(task_key, saved_open_response)| (task_key.clone(), saved_open_response.clone()))
            .collect();

        ungraded_open_responses.sort_by_key(|(_, saved_open_response)| saved_open_response.answered_milliseconds);

        ungraded_open_responses
    }

    pub fn add_cards_if_missing(&mut self, card_ids: impl Iterator<Item = String>, now_milliseconds: i64) -> usize {
        let mut added_count: usize = 0;

        for card_id in card_ids {
            if !self.cards.contains_key(&card_id) {
                self.cards.insert(card_id.clone(), ReviewCard::new(card_id, now_milliseconds));
                added_count += 1;
            }
        }

        added_count
    }

    /// Adds missing cards and makes cards that are scheduled for later due now, keeping their box.
    pub fn queue_cards_for_review(&mut self, card_ids: impl Iterator<Item = String>, now_milliseconds: i64) -> QueuedCards {
        let mut queued: QueuedCards = QueuedCards {
            added_count: 0,
            made_due_count: 0,
        };

        for card_id in card_ids {
            match self.cards.get_mut(&card_id) {
                Some(card) if card.due_milliseconds > now_milliseconds => {
                    card.due_milliseconds = now_milliseconds;
                    queued.made_due_count += 1;
                },
                Some(_) => {},
                None => {
                    self.cards.insert(card_id.clone(), ReviewCard::new(card_id, now_milliseconds));
                    queued.added_count += 1;
                },
            }
        }

        queued
    }

    pub fn completed_unit_count_among<'a>(&self, unit_ids: impl IntoIterator<Item = &'a str>) -> usize {
        unit_ids.into_iter().filter(|unit_id| self.unit_progress(unit_id).is_completed()).count()
    }

    /// In the order of `unit_ids`; a unit whose quiz has not been taken has none.
    pub fn quiz_results<'a>(&self, unit_ids: impl IntoIterator<Item = &'a str>) -> Vec<QuizResult> {
        unit_ids
            .into_iter()
            .filter_map(|unit_id| {
                let unit_progress: UnitProgress = self.unit_progress(unit_id);

                unit_progress.is_quiz_taken().then(|| QuizResult {
                    unit_id: unit_id.to_string(),
                    best_score_percent: unit_progress.best_score_percent(),
                    attempt_count: unit_progress.attempt_count,
                })
            })
            .collect()
    }

    pub fn due_card_count(&self, now_milliseconds: i64) -> usize {
        self.cards.values().filter(|card| card.due_milliseconds <= now_milliseconds).count()
    }

    /// The earliest due time of the course's cards that is later than `now_milliseconds`; `None` when no card is due later.
    pub fn next_due_milliseconds_after(&self, now_milliseconds: i64) -> Option<i64> {
        self.cards
            .values()
            .map(|card| card.due_milliseconds)
            .filter(|due_milliseconds| *due_milliseconds > now_milliseconds)
            .min()
    }
}

/// Everything the learner has done, in every course.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    /// Each course's progress, by course id.
    #[serde(default)]
    pub courses: BTreeMap<String, CourseProgress>,
    #[serde(default)]
    pub settings: Settings,
}

impl Progress {
    pub fn from_json(text: &str) -> Result<Progress, AppError> {
        let progress: Progress = serde_json::from_str(text)?;

        Ok(progress)
    }

    pub fn to_json(&self) -> Result<String, AppError> {
        let text: String = serde_json::to_string_pretty(self)?;

        Ok(text)
    }

    /// The course's progress; empty for a course the learner has not started.
    pub fn course_progress(&self, course_id: &str) -> CourseProgress {
        self.courses.get(course_id).cloned().unwrap_or_default()
    }

    pub fn course_progress_mut(&mut self, course_id: &str) -> &mut CourseProgress {
        self.courses.entry(course_id.to_string()).or_default()
    }

    /// The earliest due time, in any course, of a card that is due later than `now_milliseconds`.
    pub fn next_due_milliseconds_after(&self, now_milliseconds: i64) -> Option<i64> {
        self.courses
            .values()
            .filter_map(|course_progress| course_progress.next_due_milliseconds_after(now_milliseconds))
            .min()
    }

    /// A quiz records an attempt at the unit, ends its paused practice and, when passed, adds the unit's
    /// words to the course's review deck; a quick practice only starts the unit.
    pub fn record_practice_session(
        &mut self,
        course_id: &str,
        unit_id: &str,
        mode: PracticeModeKind,
        score: SessionScore,
        vocabulary_count: usize,
        now_milliseconds: i64,
    ) -> PracticeOutcome {
        if mode == PracticeModeKind::Quick {
            self.course_progress_mut(course_id).start_unit(unit_id);

            return PracticeOutcome {
                passed: score.passed(),
                words_added_count: 0,
            };
        }

        let course_progress: &mut CourseProgress = self.course_progress_mut(course_id);

        course_progress.clear_paused_practice(unit_id);
        course_progress.record_unit_attempt(unit_id, score.proportion(), PASS_PROPORTION);

        let words_added_count: usize = if score.passed() {
            let card_ids = (0..vocabulary_count).map(|item_index| crate::course::vocabulary_card_id(unit_id, item_index));

            course_progress.add_cards_if_missing(card_ids, now_milliseconds)
        } else {
            0
        };

        PracticeOutcome {
            passed: score.passed(),
            words_added_count,
        }
    }

    /// Records the unit's paused practice as a quiz session; `None` while it has unanswered questions or when
    /// the unit has no paused practice.
    pub fn finish_full_practice(&mut self, course_id: &str, unit_id: &str, vocabulary_count: usize, now_milliseconds: i64) -> Option<PracticeOutcome> {
        let paused_practice: &PausedPractice = self.courses.get(course_id)?.paused_practices.get(unit_id)?;

        if !paused_practice.is_every_question_answered() {
            return None;
        }

        let score: SessionScore = paused_practice.score();
        let outcome: PracticeOutcome = self.record_practice_session(course_id, unit_id, PracticeModeKind::Full, score, vocabulary_count, now_milliseconds);

        Some(outcome)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::course_test_fixtures;
    use crate::grading::GraderPromptKind;
    use crate::practice::AnswerStatus;
    use crate::progress::SavedGraderFinding;

    const COURSE_ID: &str = "pt_br.en.foundations";

    fn unit_status_after(changes: impl FnOnce(&mut CourseProgress)) -> UnitStatusKind {
        let mut course_progress: CourseProgress = CourseProgress::default();

        changes(&mut course_progress);

        course_progress.unit_progress("u").status
    }

    fn unit_progress_from_json(text: &str) -> UnitProgress {
        let progress: Progress = Progress::from_json(&format!(r#"{{"courses": {{"{COURSE_ID}": {{"units": {{"u": {text}}}}}}}}}"#)).unwrap();

        progress.course_progress(COURSE_ID).unit_progress("u")
    }

    #[test]
    fn from_json_downloads_the_grading_model_for_settings_saved_without_the_setting() {
        let progress: Progress = Progress::from_json(r#"{"settings": {"slow_audio": true}}"#).unwrap();

        assert!(progress.settings.download_grading_model);
    }

    #[test]
    fn record_unit_attempt_keeps_best_proportion_and_completion() {
        let mut course_progress: CourseProgress = CourseProgress::default();

        course_progress.record_unit_attempt("u", 0.9, 0.8);
        course_progress.record_unit_attempt("u", 0.5, 0.8);

        let unit_progress: UnitProgress = course_progress.unit_progress("u");

        assert_eq!(unit_progress.status, UnitStatusKind::Completed);
        assert_eq!(unit_progress.best_proportion, 0.9);
        assert_eq!(unit_progress.attempt_count, 2);
    }

    #[test]
    fn record_unit_attempt_below_the_pass_mark_leaves_the_unit_in_progress() {
        let from_not_started: UnitStatusKind = unit_status_after(|course_progress| course_progress.record_unit_attempt("u", 0.5, 0.8));
        let from_in_progress: UnitStatusKind = unit_status_after(|course_progress| {
            course_progress.start_unit("u");
            course_progress.record_unit_attempt("u", 0.5, 0.8);
        });

        assert_eq!(from_not_started, UnitStatusKind::InProgress);
        assert_eq!(from_in_progress, UnitStatusKind::InProgress);
    }

    #[test]
    fn record_unit_attempt_at_the_pass_mark_completes_the_unit() {
        let status: UnitStatusKind = unit_status_after(|course_progress| course_progress.record_unit_attempt("u", 0.8, 0.8));

        assert_eq!(status, UnitStatusKind::Completed);
    }

    #[test]
    fn a_unit_is_not_started_until_it_is_started() {
        let course_progress: CourseProgress = CourseProgress::default();

        assert_eq!(course_progress.unit_progress("u").status, UnitStatusKind::NotStarted);
    }

    #[test]
    fn start_unit_moves_only_a_not_started_unit_to_in_progress() {
        let from_not_started: UnitStatusKind = unit_status_after(|course_progress| course_progress.start_unit("u"));
        let from_completed: UnitStatusKind = unit_status_after(|course_progress| {
            course_progress.set_unit_status("u", UnitStatusKind::Completed);
            course_progress.start_unit("u");
        });

        assert_eq!(from_not_started, UnitStatusKind::InProgress);
        assert_eq!(from_completed, UnitStatusKind::Completed);
    }

    #[test]
    fn set_unit_status_sets_any_status_and_keeps_the_score_and_attempts() {
        let mut course_progress: CourseProgress = CourseProgress::default();
        course_progress.record_unit_attempt("u", 0.9, 0.8);
        course_progress.record_unit_attempt("u", 0.5, 0.8);

        for status in [UnitStatusKind::NotStarted, UnitStatusKind::InProgress, UnitStatusKind::Completed, UnitStatusKind::NotStarted] {
            course_progress.set_unit_status("u", status);

            let unit_progress: UnitProgress = course_progress.unit_progress("u");

            assert_eq!(unit_progress.status, status);
            assert_eq!(unit_progress.best_proportion, 0.9);
            assert_eq!(unit_progress.attempt_count, 2);
        }
    }

    #[test]
    fn completed_unit_count_among_counts_only_the_given_completed_units() {
        let mut course_progress: CourseProgress = CourseProgress::default();
        course_progress.record_unit_attempt("passed", 0.9, 0.8);
        course_progress.record_unit_attempt("failed", 0.5, 0.8);
        course_progress.set_unit_status("other level", UnitStatusKind::Completed);

        assert_eq!(course_progress.completed_unit_count_among(["passed", "failed", "never opened"]), 1);
    }

    #[test]
    fn quiz_results_keep_the_given_order_and_leave_out_units_whose_quiz_was_not_taken() {
        let mut course_progress: CourseProgress = CourseProgress::default();
        course_progress.record_unit_attempt("second", 0.625, 0.8);
        course_progress.record_unit_attempt("second", 0.5, 0.8);
        course_progress.record_unit_attempt("first", 0.9, 0.8);
        course_progress.set_unit_status("marked", UnitStatusKind::Completed);

        let quiz_results: Vec<QuizResult> = course_progress.quiz_results(["first", "marked", "second", "never opened"]);

        assert_eq!(
            quiz_results,
            vec![
                QuizResult {
                    unit_id: "first".to_string(),
                    best_score_percent: 90,
                    attempt_count: 1,
                },
                QuizResult {
                    unit_id: "second".to_string(),
                    best_score_percent: 63,
                    attempt_count: 2,
                },
            ],
        );
    }

    #[test]
    fn unit_status_reads_from_legacy_flags() {
        assert_eq!(unit_progress_from_json(r#"{"completed": true, "started": true}"#).status, UnitStatusKind::Completed);
        assert_eq!(unit_progress_from_json(r#"{"completed": true}"#).status, UnitStatusKind::Completed);
        assert_eq!(unit_progress_from_json(r#"{"started": true, "completed": false}"#).status, UnitStatusKind::InProgress);
        assert_eq!(unit_progress_from_json(r#"{"best_proportion": 0.5, "attempt_count": 1}"#).status, UnitStatusKind::InProgress);
        assert_eq!(unit_progress_from_json(r#"{"started": false, "completed": false}"#).status, UnitStatusKind::NotStarted);
        assert_eq!(unit_progress_from_json("{}").status, UnitStatusKind::NotStarted);
    }

    #[test]
    fn legacy_unit_records_keep_their_score_and_attempts() {
        let unit_progress: UnitProgress = unit_progress_from_json(r#"{"completed": true, "best_proportion": 0.9, "attempt_count": 3}"#);

        assert_eq!(
            unit_progress,
            UnitProgress {
                status: UnitStatusKind::Completed,
                best_proportion: 0.9,
                attempt_count: 3,
            },
        );
    }

    #[test]
    fn a_stored_status_takes_precedence_over_legacy_flags() {
        assert_eq!(unit_progress_from_json(r#"{"status": "not_started", "completed": true}"#).status, UnitStatusKind::NotStarted);
    }

    #[test]
    fn unit_progress_round_trips_through_json() {
        let mut progress: Progress = Progress::default();
        progress.course_progress_mut(COURSE_ID).record_unit_attempt("u", 0.5, 0.8);
        progress.course_progress_mut(COURSE_ID).set_unit_status("v", UnitStatusKind::Completed);

        let text: String = progress.to_json().unwrap();
        let read_back: Progress = Progress::from_json(&text).unwrap();

        assert_eq!(read_back, progress);
        assert!(!text.contains("\"started\":"));
        assert!(!text.contains("\"completed\":"));
    }

    #[test]
    fn add_cards_if_missing_does_not_reset_existing_cards() {
        let mut course_progress: CourseProgress = CourseProgress::default();
        course_progress.add_cards_if_missing(["a:0".to_string()].into_iter(), 0);
        course_progress.cards.get_mut("a:0").unwrap().box_index = 3;

        let added_count: usize = course_progress.add_cards_if_missing(["a:0".to_string(), "a:1".to_string()].into_iter(), 10);

        assert_eq!(added_count, 1);
        assert_eq!(course_progress.cards["a:0"].box_index, 3);
    }

    #[test]
    fn queue_cards_for_review_makes_scheduled_cards_due_and_keeps_their_box() {
        let mut course_progress: CourseProgress = CourseProgress::default();
        course_progress.add_cards_if_missing(["a:0".to_string(), "a:1".to_string()].into_iter(), 0);
        let remembered: ReviewCard = course_progress.cards["a:0"].graded(true, 1_000);
        course_progress.cards.insert("a:0".to_string(), remembered);

        let queued: QueuedCards =
            course_progress.queue_cards_for_review(["a:0".to_string(), "a:1".to_string(), "a:2".to_string()].into_iter(), 2_000);

        assert_eq!(queued, QueuedCards { added_count: 1, made_due_count: 1 });
        assert_eq!(course_progress.cards["a:0"].due_milliseconds, 2_000);
        assert_eq!(course_progress.cards["a:0"].box_index, 1);
        assert_eq!(course_progress.due_card_count(2_000), 3);
    }

    fn course_progress_with_cards_due_at(due_milliseconds: &[i64]) -> CourseProgress {
        let mut course_progress: CourseProgress = CourseProgress::default();

        for (card_index, due) in due_milliseconds.iter().enumerate() {
            let card_id: String = format!("a:{card_index}");

            course_progress.cards.insert(card_id.clone(), ReviewCard::new(card_id, *due));
        }

        course_progress
    }

    #[test]
    fn next_due_milliseconds_after_is_the_earliest_card_due_later_than_now() {
        let course_progress: CourseProgress = course_progress_with_cards_due_at(&[500, 1_000, 3_000, 2_000]);

        assert_eq!(course_progress.next_due_milliseconds_after(1_000), Some(2_000));
        assert_eq!(course_progress.next_due_milliseconds_after(999), Some(1_000));
        assert_eq!(course_progress.next_due_milliseconds_after(0), Some(500));
    }

    #[test]
    fn next_due_milliseconds_after_is_none_when_every_card_is_due_by_now() {
        let course_progress: CourseProgress = course_progress_with_cards_due_at(&[500, 1_000]);

        assert_eq!(course_progress.next_due_milliseconds_after(1_000), None);
        assert_eq!(CourseProgress::default().next_due_milliseconds_after(0), None);
    }

    #[test]
    fn progress_next_due_milliseconds_after_is_the_earliest_across_courses() {
        let mut progress: Progress = Progress::default();
        progress.courses.insert(COURSE_ID.to_string(), course_progress_with_cards_due_at(&[5_000, 100]));
        progress.courses.insert("es.en.foundations".to_string(), course_progress_with_cards_due_at(&[3_000]));
        progress.courses.insert("fr.en.foundations".to_string(), CourseProgress::default());

        assert_eq!(progress.next_due_milliseconds_after(1_000), Some(3_000));
        assert_eq!(progress.next_due_milliseconds_after(5_000), None);
    }

    #[test]
    fn record_practice_session_adds_the_words_of_a_passed_full_practice_to_that_course_only() {
        let mut progress: Progress = Progress::default();
        let passing: SessionScore = SessionScore { correct_count: 9, total_count: 10 };
        let failing: SessionScore = SessionScore { correct_count: 2, total_count: 10 };

        let quick: PracticeOutcome = progress.record_practice_session(COURSE_ID, "u", PracticeModeKind::Quick, passing, 3, 0);
        let failed: PracticeOutcome = progress.record_practice_session(COURSE_ID, "u", PracticeModeKind::Full, failing, 3, 0);
        let passed: PracticeOutcome = progress.record_practice_session(COURSE_ID, "u", PracticeModeKind::Full, passing, 3, 0);

        assert_eq!(quick.words_added_count, 0);
        assert_eq!(failed, PracticeOutcome { passed: false, words_added_count: 0 });
        assert_eq!(passed, PracticeOutcome { passed: true, words_added_count: 3 });
        assert_eq!(progress.course_progress(COURSE_ID).unit_progress("u").attempt_count, 2);
        assert!(progress.course_progress("es.en.foundations").cards.is_empty());
    }

    #[test]
    fn record_practice_session_starts_the_unit_and_never_downgrades_a_completed_one() {
        let mut progress: Progress = Progress::default();
        let passing: SessionScore = SessionScore { correct_count: 9, total_count: 10 };
        let failing: SessionScore = SessionScore { correct_count: 2, total_count: 10 };

        progress.record_practice_session(COURSE_ID, "quick", PracticeModeKind::Quick, failing, 3, 0);
        progress.record_practice_session(COURSE_ID, "failed", PracticeModeKind::Full, failing, 3, 0);
        progress.record_practice_session(COURSE_ID, "passed", PracticeModeKind::Full, passing, 3, 0);
        progress.record_practice_session(COURSE_ID, "passed", PracticeModeKind::Full, failing, 3, 0);
        progress.record_practice_session(COURSE_ID, "passed", PracticeModeKind::Quick, failing, 3, 0);

        let course_progress: CourseProgress = progress.course_progress(COURSE_ID);

        assert_eq!(course_progress.unit_progress("quick").status, UnitStatusKind::InProgress);
        assert_eq!(course_progress.unit_progress("quick").attempt_count, 0);
        assert_eq!(course_progress.unit_progress("failed").status, UnitStatusKind::InProgress);
        assert_eq!(course_progress.unit_progress("passed").status, UnitStatusKind::Completed);
    }

    fn unit_exercises() -> Vec<Exercise> {
        course_test_fixtures::multiple_choice_exercises(&["a", "b", "c", "d", "e"])
    }

    fn result(status: AnswerStatus) -> SavedExerciseResult {
        SavedExerciseResult {
            status,
            answer_text: "sim".to_string(),
        }
    }

    fn resumable(state: PausedPracticeStateKind) -> PausedPractice {
        match state {
            PausedPracticeStateKind::Resumable(paused_practice) => paused_practice,
            other => panic!("expected a resumable paused practice; [state={other:?}]"),
        }
    }

    #[test]
    fn paused_practice_state_is_not_paused_until_a_full_practice_starts() {
        let course_progress: CourseProgress = CourseProgress::default();

        assert_eq!(course_progress.paused_practice_state("u", &unit_exercises()), PausedPracticeStateKind::NotPaused);
    }

    #[test]
    fn a_paused_practice_resumes_at_the_next_question_with_its_results() {
        let exercises: Vec<Exercise> = unit_exercises();
        let mut course_progress: CourseProgress = CourseProgress::default();
        course_progress.start_full_practice("u", &exercises);

        course_progress.record_full_practice_result("u", result(AnswerStatus::Correct));
        course_progress.record_full_practice_result("u", result(AnswerStatus::Wrong));

        let paused_practice: PausedPractice = resumable(course_progress.paused_practice_state("u", &exercises));

        assert_eq!(paused_practice.next_question_index(), 2);
        assert_eq!(paused_practice.question_count(), 5);
        assert_eq!(paused_practice.results, vec![result(AnswerStatus::Correct), result(AnswerStatus::Wrong)]);
        assert_eq!(course_progress.paused_practice_state("other", &exercises), PausedPracticeStateKind::NotPaused);
    }

    #[test]
    fn start_full_practice_replaces_the_paused_practice() {
        let exercises: Vec<Exercise> = unit_exercises();
        let mut course_progress: CourseProgress = CourseProgress::default();
        course_progress.start_full_practice("u", &exercises);
        course_progress.record_full_practice_result("u", result(AnswerStatus::Correct));

        course_progress.start_full_practice("u", &exercises);

        assert_eq!(resumable(course_progress.paused_practice_state("u", &exercises)).next_question_index(), 0);
    }

    #[test]
    fn record_full_practice_result_without_a_paused_practice_does_nothing() {
        let mut course_progress: CourseProgress = CourseProgress::default();

        course_progress.record_full_practice_result("u", result(AnswerStatus::Correct));

        assert_eq!(course_progress, CourseProgress::default());
    }

    #[test]
    fn paused_practice_state_reports_changed_exercises() {
        let mut course_progress: CourseProgress = CourseProgress::default();
        course_progress.start_full_practice("u", &unit_exercises());
        course_progress.record_full_practice_result("u", result(AnswerStatus::Correct));

        let mut changed_exercises: Vec<Exercise> = unit_exercises();
        changed_exercises[3] = course_test_fixtures::multiple_choice("rewritten");

        assert_eq!(course_progress.paused_practice_state("u", &changed_exercises), PausedPracticeStateKind::ExercisesChanged);
        assert_eq!(course_progress.paused_practice_state("u", &unit_exercises()[..4]), PausedPracticeStateKind::ExercisesChanged);
    }

    #[test]
    fn clear_paused_practice_leaves_the_other_units_paused() {
        let exercises: Vec<Exercise> = unit_exercises();
        let mut course_progress: CourseProgress = CourseProgress::default();
        course_progress.start_full_practice("u", &exercises);
        course_progress.start_full_practice("v", &exercises);

        course_progress.clear_paused_practice("u");

        assert_eq!(course_progress.paused_practice_state("u", &exercises), PausedPracticeStateKind::NotPaused);
        assert_eq!(resumable(course_progress.paused_practice_state("v", &exercises)).question_count(), 5);
    }

    #[test]
    fn progress_saved_before_paused_practices_existed_reads_without_any() {
        let text: String = format!(r#"{{"courses": {{"{COURSE_ID}": {{"cards": {{}}, "units": {{"u": {{"status": "in_progress"}}}}}}}}}}"#);
        let progress: Progress = Progress::from_json(&text).unwrap();
        let course_progress: CourseProgress = progress.course_progress(COURSE_ID);

        assert!(course_progress.paused_practices.is_empty());
        assert_eq!(course_progress.unit_progress("u").status, UnitStatusKind::InProgress);
    }

    #[test]
    fn a_paused_practice_round_trips_through_json() {
        let exercises: Vec<Exercise> = unit_exercises();
        let mut progress: Progress = Progress::default();
        progress.course_progress_mut(COURSE_ID).start_full_practice("u", &exercises);
        progress.course_progress_mut(COURSE_ID).record_full_practice_result("u", result(AnswerStatus::AccentMistake));

        let read_back: Progress = Progress::from_json(&progress.to_json().unwrap()).unwrap();

        assert_eq!(read_back, progress);
        assert_eq!(resumable(read_back.course_progress(COURSE_ID).paused_practice_state("u", &exercises)).next_question_index(), 1);
    }

    #[test]
    fn finishing_a_resumed_full_practice_matches_an_uninterrupted_one() {
        let exercises: Vec<Exercise> = unit_exercises();
        let statuses: [AnswerStatus; 5] =
            [AnswerStatus::Correct, AnswerStatus::AccentMistake, AnswerStatus::Correct, AnswerStatus::Correct, AnswerStatus::Wrong];
        let uninterrupted_score: SessionScore = SessionScore { correct_count: 4, total_count: 5 };

        let mut uninterrupted: Progress = Progress::default();
        let uninterrupted_outcome: PracticeOutcome =
            uninterrupted.record_practice_session(COURSE_ID, "u", PracticeModeKind::Full, uninterrupted_score, 3, 1_000);

        let mut before_pause: Progress = Progress::default();
        before_pause.course_progress_mut(COURSE_ID).start_full_practice("u", &exercises);

        for status in &statuses[..2] {
            before_pause.course_progress_mut(COURSE_ID).record_full_practice_result("u", result(*status));
        }

        let mut resumed: Progress = Progress::from_json(&before_pause.to_json().unwrap()).unwrap();

        for status in &statuses[2..] {
            resumed.course_progress_mut(COURSE_ID).record_full_practice_result("u", result(*status));
        }

        let resumed_outcome: Option<PracticeOutcome> = resumed.finish_full_practice(COURSE_ID, "u", 3, 1_000);

        assert_eq!(resumed_outcome, Some(uninterrupted_outcome));
        assert_eq!(uninterrupted_outcome, PracticeOutcome { passed: true, words_added_count: 3 });
        assert_eq!(resumed, uninterrupted);
        assert_eq!(resumed.course_progress(COURSE_ID).paused_practice_state("u", &exercises), PausedPracticeStateKind::NotPaused);
    }

    #[test]
    fn finish_full_practice_waits_for_every_question_to_be_answered() {
        let exercises: Vec<Exercise> = unit_exercises();
        let mut progress: Progress = Progress::default();
        progress.course_progress_mut(COURSE_ID).start_full_practice("u", &exercises);
        progress.course_progress_mut(COURSE_ID).record_full_practice_result("u", result(AnswerStatus::Correct));

        let outcome: Option<PracticeOutcome> = progress.finish_full_practice(COURSE_ID, "u", 3, 0);

        assert_eq!(outcome, None);
        assert_eq!(progress.course_progress(COURSE_ID).unit_progress("u").attempt_count, 0);
        assert_eq!(resumable(progress.course_progress(COURSE_ID).paused_practice_state("u", &exercises)).next_question_index(), 1);
        assert_eq!(progress.finish_full_practice(COURSE_ID, "unpaused", 3, 0), None);
    }

    #[test]
    fn a_quick_practice_keeps_the_paused_full_practice_and_a_full_one_ends_it() {
        let exercises: Vec<Exercise> = unit_exercises();
        let score: SessionScore = SessionScore { correct_count: 9, total_count: 10 };
        let mut progress: Progress = Progress::default();
        progress.course_progress_mut(COURSE_ID).start_full_practice("u", &exercises);
        progress.course_progress_mut(COURSE_ID).record_full_practice_result("u", result(AnswerStatus::Correct));

        progress.record_practice_session(COURSE_ID, "u", PracticeModeKind::Quick, score, 3, 0);

        assert_eq!(resumable(progress.course_progress(COURSE_ID).paused_practice_state("u", &exercises)).next_question_index(), 1);

        progress.record_practice_session(COURSE_ID, "u", PracticeModeKind::Full, score, 3, 0);

        assert_eq!(progress.course_progress(COURSE_ID).paused_practice_state("u", &exercises), PausedPracticeStateKind::NotPaused);
    }

    fn open_response_task(prompt_source: &str) -> OpenResponseTask {
        OpenResponseTask {
            level: "a1".to_string(),
            prompt_source: prompt_source.to_string(),
            context_source: None,
        }
    }

    fn open_response_grade(answers_the_question: bool) -> SavedOpenResponseGrade {
        SavedOpenResponseGrade {
            grader_prompt: GraderPromptKind::BrazilianPortugueseTaughtInEnglish.identity(),
            answers_the_question,
            written_in_target_language: true,
            findings: vec![SavedGraderFinding {
                quote: "chamo".to_string(),
                correction: "me chamo".to_string(),
                explanation: "The verb is reflexive.".to_string(),
                category: "pronoun".to_string(),
            }],
        }
    }

    #[test]
    fn save_open_response_answer_replaces_the_saved_answer_and_its_grade() {
        let mut course_progress: CourseProgress = CourseProgress::default();
        course_progress.save_open_response_answer("u:task", open_response_task("Introduce yourself."), "Eu chamo Pedro.", 1_000);
        course_progress.record_open_response_grade("u:task", 1_000, open_response_grade(true));

        course_progress.save_open_response_answer("u:task", open_response_task("Introduce yourself."), "Eu me chamo Pedro.", 2_000);

        assert_eq!(
            course_progress.saved_open_response("u:task"),
            Some(&SavedOpenResponse {
                task: open_response_task("Introduce yourself."),
                answer_text: "Eu me chamo Pedro.".to_string(),
                answered_milliseconds: 2_000,
                grade: None,
            }),
        );
        assert_eq!(course_progress.open_responses.len(), 1);
    }

    #[test]
    fn record_open_response_grade_grades_only_the_answer_still_saved() {
        let mut course_progress: CourseProgress = CourseProgress::default();
        course_progress.save_open_response_answer("u:task", open_response_task("Introduce yourself."), "Eu chamo Pedro.", 1_000);
        course_progress.save_open_response_answer("u:task", open_response_task("Introduce yourself."), "Eu me chamo Pedro.", 2_000);

        course_progress.record_open_response_grade("u:task", 1_000, open_response_grade(false));
        course_progress.record_open_response_grade("u:unsaved", 1_000, open_response_grade(false));

        assert_eq!(course_progress.saved_open_response("u:task").and_then(|saved| saved.grade.clone()), None);
        assert_eq!(course_progress.saved_open_response("u:unsaved"), None);

        course_progress.record_open_response_grade("u:task", 2_000, open_response_grade(true));

        assert_eq!(course_progress.saved_open_response("u:task").and_then(|saved| saved.grade.clone()), Some(open_response_grade(true)));
    }

    #[test]
    fn ungraded_open_responses_leaves_out_graded_answers_and_starts_with_the_earliest() {
        let mut course_progress: CourseProgress = CourseProgress::default();
        course_progress.save_open_response_answer("a:later", open_response_task("Later."), "Depois.", 3_000);
        course_progress.save_open_response_answer("b:graded", open_response_task("Graded."), "Sim.", 1_000);
        course_progress.save_open_response_answer("c:earlier", open_response_task("Earlier."), "Antes.", 2_000);
        course_progress.record_open_response_grade("b:graded", 1_000, open_response_grade(true));

        let ungraded_task_keys: Vec<String> = course_progress.ungraded_open_responses().into_iter().map(|(task_key, _)| task_key).collect();

        assert_eq!(ungraded_task_keys, vec!["c:earlier".to_string(), "a:later".to_string()]);
    }

    #[test]
    fn a_saved_open_response_and_its_grade_round_trip_through_json() {
        let mut progress: Progress = Progress::default();
        let course_progress: &mut CourseProgress = progress.course_progress_mut(COURSE_ID);
        course_progress.save_open_response_answer("u:graded", open_response_task("Introduce yourself."), "Eu chamo Pedro.", 1_000);
        course_progress.record_open_response_grade("u:graded", 1_000, open_response_grade(true));
        course_progress.save_open_response_answer("u:ungraded", open_response_task("Describe Paulo."), "O Paulo é alto.", 2_000);

        let text: String = progress.to_json().unwrap();
        let read_back: Progress = Progress::from_json(&text).unwrap();

        assert_eq!(read_back, progress);
    }

    #[test]
    fn progress_saved_before_open_responses_were_saved_reads_without_any() {
        let text: String = format!(r#"{{"courses": {{"{COURSE_ID}": {{"cards": {{}}, "units": {{}}, "paused_practices": {{}}}}}}}}"#);
        let progress: Progress = Progress::from_json(&text).unwrap();

        assert!(progress.course_progress(COURSE_ID).open_responses.is_empty());
    }

    #[test]
    fn from_json_reads_progress_with_fields_this_build_does_not_know() {
        let text: String = format!(
            r#"{{"courses": {{"{COURSE_ID}": {{"units": {{"u": {{"status": "completed", "streak": 3}}}}, "notes": {{}}}}}}, "devices": []}}"#
        );
        let progress: Progress = Progress::from_json(&text).unwrap();

        assert_eq!(progress.course_progress(COURSE_ID).unit_progress("u").status, UnitStatusKind::Completed);
    }

    fn recorded_engine(engine: AudioEngineKind, spoken_text: &str, voice_choice: &VoiceChoiceKind, recorded_engines: &[VoiceEngineKind]) -> VoiceEngineKind {
        let recordings_by_engine: BTreeMap<VoiceEngineKind, VoiceEngineKind> = recorded_engines.iter().map(|engine| (*engine, *engine)).collect();
        let preference: VoiceEnginePreference = engine.voice_engine_preference_for_clip(spoken_text, voice_choice);

        *preference.first_recorded(&recordings_by_engine).unwrap()
    }

    fn whole_dialogue(line_texts: &[&str]) -> VoiceChoiceKind {
        VoiceChoiceKind::WholeDialogue {
            line_texts: line_texts.iter().map(|line_text| line_text.to_string()).collect(),
        }
    }

    #[test]
    fn auto_engine_plays_the_zonos_recording_of_a_short_or_a_long_clip() {
        let every_engine: [VoiceEngineKind; 3] = VoiceEngineKind::ALL;

        assert_eq!(recorded_engine(AudioEngineKind::Auto, "o pé", &VoiceChoiceKind::OwnText, &every_engine), VoiceEngineKind::Zonos);
        assert_eq!(recorded_engine(AudioEngineKind::Auto, "Oi, tudo bem?", &VoiceChoiceKind::OwnText, &every_engine), VoiceEngineKind::Zonos);
    }

    #[test]
    fn auto_engine_without_a_zonos_recording_uses_the_macos_voice_for_short_clips_only() {
        let without_zonos: [VoiceEngineKind; 2] = [VoiceEngineKind::Kokoro, VoiceEngineKind::MacosSay];

        assert_eq!(recorded_engine(AudioEngineKind::Auto, "o pé", &VoiceChoiceKind::OwnText, &without_zonos), VoiceEngineKind::MacosSay);
        assert_eq!(recorded_engine(AudioEngineKind::Auto, "Oi, tudo bem?", &VoiceChoiceKind::OwnText, &without_zonos), VoiceEngineKind::Kokoro);
    }

    #[test]
    fn auto_engine_without_a_zonos_recording_uses_the_neural_voice_for_a_whole_dialogue_with_any_long_line() {
        let without_zonos: [VoiceEngineKind; 2] = [VoiceEngineKind::Kokoro, VoiceEngineKind::MacosSay];
        let dialogue: VoiceChoiceKind = whole_dialogue(&["Oi!", "Oi, tudo bem?", "Tudo."]);

        assert_eq!(recorded_engine(AudioEngineKind::Auto, "Oi!", &dialogue, &without_zonos), VoiceEngineKind::Kokoro);
    }

    #[test]
    fn auto_engine_without_a_zonos_recording_uses_the_macos_voice_for_a_whole_dialogue_of_short_lines() {
        let without_zonos: [VoiceEngineKind; 2] = [VoiceEngineKind::Kokoro, VoiceEngineKind::MacosSay];
        let dialogue: VoiceChoiceKind = whole_dialogue(&["Oi!", "Tudo bem?", "Tudo."]);

        assert_eq!(recorded_engine(AudioEngineKind::Auto, "Tudo bem?", &dialogue, &without_zonos), VoiceEngineKind::MacosSay);
    }

    #[test]
    fn auto_engine_without_a_preferred_recording_uses_the_first_recorded_engine() {
        assert_eq!(recorded_engine(AudioEngineKind::Auto, "o pé", &VoiceChoiceKind::OwnText, &[VoiceEngineKind::Kokoro]), VoiceEngineKind::Kokoro);
    }

    #[test]
    fn explicit_engine_is_kept_for_any_clip_it_recorded() {
        let every_engine: [VoiceEngineKind; 3] = VoiceEngineKind::ALL;
        let dialogue: VoiceChoiceKind = whole_dialogue(&["Oi!", "Eu moro aqui agora."]);

        assert_eq!(recorded_engine(AudioEngineKind::Kokoro, "o", &VoiceChoiceKind::OwnText, &every_engine), VoiceEngineKind::Kokoro);
        assert_eq!(recorded_engine(AudioEngineKind::MacosSay, "Oi!", &dialogue, &every_engine), VoiceEngineKind::MacosSay);
        assert_eq!(recorded_engine(AudioEngineKind::Zonos, "o", &VoiceChoiceKind::OwnText, &every_engine), VoiceEngineKind::Zonos);
    }

    #[test]
    fn explicit_engine_without_a_recording_uses_the_first_recorded_engine() {
        let without_zonos: [VoiceEngineKind; 2] = [VoiceEngineKind::Kokoro, VoiceEngineKind::MacosSay];

        assert_eq!(recorded_engine(AudioEngineKind::Zonos, "o", &VoiceChoiceKind::OwnText, &without_zonos), VoiceEngineKind::Kokoro);
    }

    #[test]
    fn choices_for_course_offers_auto_and_each_engine_only_when_two_engines_recorded_the_course() {
        let both_engines: [VoiceEngineKind; 2] = [VoiceEngineKind::Kokoro, VoiceEngineKind::MacosSay];

        assert_eq!(
            AudioEngineKind::choices_for_course(&both_engines),
            vec![AudioEngineKind::Auto, AudioEngineKind::Kokoro, AudioEngineKind::MacosSay],
        );
        assert!(AudioEngineKind::choices_for_course(&[VoiceEngineKind::MacosSay]).is_empty());
    }

    #[test]
    fn from_json_fills_missing_fields_with_defaults() {
        let progress: Progress = Progress::from_json("{}").unwrap();

        assert!(progress.settings.show_translations);
        assert!(progress.courses.is_empty());
        assert_eq!(progress.settings.last_course_id, None);
    }
}
