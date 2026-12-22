//! Background playback engine built on Rodio 0.23.
//!
//! [`Engine`] is a cheap-to-clone handle.  All audio work happens on a worker
//! thread and the UI only exchanges commands and clonable snapshots through
//! channels and mutex-protected state.  [`EngineCore`] is the synchronous,
//! backend-agnostic state machine used by the worker and by tests.

use crate::decode;
use crate::dsp::{DspSource, SharedDsp};
use crate::spectrum::{compute_spectrum, SpectrumTap, FFT_SIZE, SPECTRUM_BANDS};
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player, Source};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tuneunseal_core::model::{
    sanitize_playback_speed, DspSettings, PlayMode, QueueItem,
};
use tuneunseal_core::queue::PlayQueue;

/// How often the worker wakes up to advance position and detect track end.
pub const TICK_INTERVAL: Duration = Duration::from_millis(30);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn clamp_volume(volume: f32) -> f32 {
    if volume.is_finite() {
        volume.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Convert a media-time seek target to the coordinate expected by Rodio
/// `Player::try_seek`, which places `TrackPosition` above `Speed` and
/// therefore expects a speed-scaled output coordinate.
pub fn player_seek_from_media_position(position: Duration, speed: f32) -> Duration {
    if speed.is_finite() && speed > 0.0 {
        Duration::from_secs_f64(position.as_secs_f64() / speed as f64)
    } else {
        position
    }
}

/// Public state snapshot consumed by the playback bar, queue drawer and tests.
#[derive(Clone, Debug, PartialEq)]
pub struct EngineSnapshot {
    pub current: Option<QueueItem>,
    pub queue_index: Option<usize>,
    pub queue_len: usize,
    pub is_playing: bool,
    pub position: Duration,
    pub duration: Duration,
    pub volume: f32,
    pub muted: bool,
    pub mode: PlayMode,
    pub speed: f32,
    pub sleep_remaining_ms: Option<u64>,
    pub sleep_after_current: bool,
    pub dsp: DspSettings,
    pub last_error: Option<String>,
}

/// Audio backend abstraction used by [`EngineCore`].
///
/// Every method is synchronous.  Command failures are returned as readable
/// error strings and recorded in `EngineSnapshot::last_error` by the core.
pub trait AudioOutput {
    /// Replaces the loaded stream with the file at `path` and prepares it for
    /// playback.  The stream is not started until [`AudioOutput::play`].
    fn load(&mut self, path: &Path) -> Result<(), String>;
    /// Resumes or starts the loaded stream.
    fn play(&mut self) -> Result<(), String>;
    /// Pauses playback while keeping the stream and position.
    fn pause(&mut self) -> Result<(), String>;
    /// Stops playback and resets the stream position to zero.
    fn stop(&mut self) -> Result<(), String>;
    /// Seeks to `position`; the core has already clamped it to the duration.
    fn seek(&mut self, position: Duration) -> Result<(), String>;
    /// Applies the effective output volume (already muted/limited by the core).
    fn set_volume(&mut self, volume: f32);
    /// Applies the playback speed factor.
    fn set_speed(&mut self, _speed: f32) {}
    /// Publishes DSP settings without reloading the stream.
    fn update_dsp(&mut self, dsp: &DspSettings);
    /// Current playback position.
    fn position(&self) -> Duration;
    /// Decoded duration of the loaded stream, or zero when unknown.
    fn duration(&self) -> Duration {
        Duration::ZERO
    }
    /// Whether the loaded stream has reached its natural end.
    fn is_finished(&self) -> bool;
    /// Latest 32 spectrum levels, in `0.0..=1.0`.
    fn spectrum(&self) -> [f32; SPECTRUM_BANDS];
}

/// Returns a non-zero seed for the shuffle mode.
fn fresh_seed() -> u64 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0);
    let stack = &now as *const u64 as usize as u64;
    let seed = now ^ stack.rotate_left(17) ^ 0x9E37_79B9_7F4A_7C15;
    if seed == 0 {
        0x9E37_79B9_7F4A_7C15
    } else {
        seed
    }
}

/// Synchronous playback state machine.
///
/// `EngineCore` owns the [`PlayQueue`], the volume/mute/DSP state and a boxed
/// [`AudioOutput`].  It has no timers or threads of its own: the worker (or a
/// test) drives it by calling command methods and [`EngineCore::tick`].
pub struct EngineCore {
    output: Box<dyn AudioOutput>,
    queue: PlayQueue,
    is_playing: bool,
    loaded: bool,
    position: Duration,
    duration: Duration,
    volume: f32,
    muted: bool,
    speed: f32,
    sleep_deadline: Option<Instant>,
    sleep_remaining: Option<Duration>,
    sleep_after_current: bool,
    dsp: DspSettings,
    last_error: Option<String>,
}

impl EngineCore {
    /// Creates a core with a deterministic shuffle seed.
    pub fn new(
        output: Box<dyn AudioOutput>,
        volume: f32,
        muted: bool,
        mode: PlayMode,
        dsp: DspSettings,
    ) -> Self {
        Self::with_seed(output, volume, muted, mode, dsp, 0x5EED_1234_9ABC_DEF0)
    }

    /// Creates a core with an explicit shuffle seed.
    pub fn with_seed(
        mut output: Box<dyn AudioOutput>,
        volume: f32,
        muted: bool,
        mode: PlayMode,
        dsp: DspSettings,
        seed: u64,
    ) -> Self {
        let volume = clamp_volume(volume);
        let dsp = dsp.sanitized();
        output.set_volume(if muted { 0.0 } else { volume });
        output.update_dsp(&dsp);
        Self {
            output,
            queue: PlayQueue::new(mode, seed),
            is_playing: false,
            loaded: false,
            position: Duration::ZERO,
            duration: Duration::ZERO,
            volume,
            muted,
            speed: 1.0,
            sleep_deadline: None,
            sleep_remaining: None,
            sleep_after_current: false,
            dsp,
            last_error: None,
        }
    }

    /// Replaces the shuffle seed (useful for deterministic tests).
    pub fn set_seed(&mut self, seed: u64) {
        self.queue.set_seed(seed);
    }

    /// Read-only access to the underlying queue.
    pub fn queue(&self) -> &PlayQueue {
        &self.queue
    }

    /// Whether a stream is currently loaded in the backend (playing or paused).
    pub fn is_loaded(&self) -> bool {
        self.loaded
    }

    /// Current snapshot.
    pub fn snapshot(&self) -> EngineSnapshot {
        EngineSnapshot {
            current: self.queue.current().cloned(),
            queue_index: self.queue.current_index(),
            queue_len: self.queue.len(),
            is_playing: self.is_playing,
            position: self.position,
            duration: self.duration,
            volume: self.volume,
            muted: self.muted,
            mode: self.queue.mode(),
            speed: self.speed,
            sleep_remaining_ms: self
                .sleep_remaining
                .map(|remaining| remaining.as_millis().min(u64::MAX as u128) as u64),
            sleep_after_current: self.sleep_after_current,
            dsp: self.dsp.clone(),
            last_error: self.last_error.clone(),
        }
    }

    /// Latest spectrum snapshot, or all zeros while paused/stopped.
    pub fn spectrum(&self) -> [f32; SPECTRUM_BANDS] {
        let mut levels = [0.0_f32; SPECTRUM_BANDS];
        if !self.is_playing {
            return levels;
        }
        for (slot, value) in levels.iter_mut().zip(self.output.spectrum()) {
            *slot = if value.is_finite() {
                value.clamp(0.0, 1.0)
            } else {
                0.0
            };
        }
        levels
    }

    fn effective_volume(&self) -> f32 {
        if self.muted {
            0.0
        } else {
            self.volume
        }
    }

    fn clamp_position(&self, position: Duration) -> Duration {
        if self.duration.is_zero() {
            position
        } else {
            position.min(self.duration)
        }
    }

    fn set_stopped_state(&mut self) {
        self.is_playing = false;
        self.loaded = false;
        self.position = Duration::ZERO;
    }

    /// Loads the current queue item and starts it at `start_at`.
    fn load_and_play(&mut self, start_at: Duration) {
        let Some(item) = self.queue.current().cloned() else {
            self.set_stopped_state();
            return;
        };

        if let Err(error) = self.output.load(&item.path) {
            let _ = self.output.stop();
            self.set_stopped_state();
            self.duration = Duration::from_millis(item.duration_ms);
            self.last_error = Some(format!("播放「{}」失败：{}", item.title, error));
            return;
        }

        let actual_duration = self.output.duration();
        self.duration = if actual_duration.is_zero() {
            Duration::from_millis(item.duration_ms)
        } else {
            actual_duration
        };
        let mut start_at = self.clamp_position(start_at);
        let mut seek_error = None;
        if !start_at.is_zero() {
            if let Err(error) = self.output.seek(start_at) {
                seek_error = Some(format!("跳转播放位置失败：{}", error));
                start_at = Duration::ZERO;
            }
        }

        self.output.set_volume(self.effective_volume());
        self.output.update_dsp(&self.dsp);

        if let Err(error) = self.output.play() {
            let _ = self.output.stop();
            self.set_stopped_state();
            self.last_error = Some(format!("开始播放「{}」失败：{}", item.title, error));
            return;
        }

        self.loaded = true;
        self.is_playing = true;
        self.position = start_at;
        self.last_error = seek_error;
    }

    /// Replaces the queue and starts playing at `start`.
    pub fn play_queue(&mut self, items: Vec<QueueItem>, start: usize) {
        self.queue.replace(items, start);
        self.sleep_after_current = false;
        self.last_error = None;
        if self.queue.current().is_none() {
            let result = self.output.stop();
            self.set_stopped_state();
            self.duration = Duration::ZERO;
            if let Err(error) = result {
                self.last_error = Some(format!("停止播放失败：{}", error));
            }
            return;
        }
        self.load_and_play(Duration::ZERO);
    }

    /// Restores a saved queue and position without starting playback.
    pub fn restore_queue(&mut self, items: Vec<QueueItem>, start: usize, position: Duration) {
        self.queue.replace(items, start);
        let result = self.output.stop();
        self.set_stopped_state();
        self.sleep_after_current = false;
        self.last_error = None;
        if let Some(item) = self.queue.current() {
            self.duration = Duration::from_millis(item.duration_ms);
            let duration = self.duration;
            self.position = if duration.is_zero() {
                position
            } else {
                position.min(duration)
            };
        } else {
            self.duration = Duration::ZERO;
            self.position = Duration::ZERO;
        }
        if let Err(error) = result {
            self.last_error = Some(format!("停止播放失败：{}", error));
        }
    }

    /// Inserts a new item right after the current item ("play next").
    pub fn play_next(&mut self, item: QueueItem) {
        let had_current = self.queue.current().is_some();
        self.queue.insert_next(item.clone());
        if !had_current {
            // Empty queue: the item becomes the stopped current item.
            let _ = self.output.stop();
            self.set_stopped_state();
            self.duration = Duration::from_millis(item.duration_ms);
            self.last_error = None;
        }
    }

    /// Removes one queue item. Removing the current item stops playback and
    /// selects the successor (or previous item) as the paused current item.
    pub fn remove_from_queue(&mut self, index: usize) {
        if index >= self.queue.len() {
            return;
        }
        let was_current = self.queue.current_index() == Some(index);
        let _ = self.queue.remove_at(index);
        if was_current {
            let result = self.output.stop();
            self.set_stopped_state();
            self.sleep_after_current = false;
            self.last_error = None;
            self.duration = self
                .queue
                .current()
                .map(|item| Duration::from_millis(item.duration_ms))
                .unwrap_or(Duration::ZERO);
            if let Err(error) = result {
                self.last_error = Some(format!("停止播放失败：{}", error));
            }
        }
    }

    /// Removes all queue items, stops playback and clears every sleep timer.
    pub fn clear_queue(&mut self) {
        let result = self.output.stop();
        self.queue.clear();
        self.set_stopped_state();
        self.duration = Duration::ZERO;
        self.sleep_deadline = None;
        self.sleep_remaining = None;
        self.sleep_after_current = false;
        self.last_error = None;
        if let Err(error) = result {
            self.last_error = Some(format!("停止播放失败：{}", error));
        }
    }

    /// Refresh display metadata for matching queue items (tag edits).
    pub fn update_track_metadata(
        &mut self,
        id: &str,
        title: &str,
        artist: &str,
        album: &str,
    ) -> bool {
        self.queue.update_metadata(id, title, artist, album)
    }

    /// Changes the playback speed without reloading or resetting the stream.
    pub fn set_speed(&mut self, speed: f32) {
        let speed = sanitize_playback_speed(speed);
        self.speed = speed;
        self.output.set_speed(speed);
    }

    /// Starts (or replaces) a wall-clock sleep countdown.
    pub fn set_sleep_countdown(&mut self, duration: Duration) {
        self.set_sleep_countdown_at(duration, Instant::now());
    }

    /// Deterministic variant of [`EngineCore::set_sleep_countdown`].
    pub fn set_sleep_countdown_at(&mut self, duration: Duration, now: Instant) {
        if duration.is_zero() {
            self.sleep_deadline = None;
            self.sleep_remaining = None;
            return;
        }
        self.sleep_deadline = Some(now + duration);
        self.sleep_remaining = Some(duration);
        self.sleep_after_current = false;
    }

    /// Arm or disarm the "stop after the current track ends" sleep option.
    pub fn set_sleep_after_current(&mut self, enabled: bool) {
        if enabled {
            self.sleep_deadline = None;
            self.sleep_remaining = None;
        }
        self.sleep_after_current = enabled;
    }

    /// Cancel both countdown and after-current sleep options.
    pub fn clear_sleep_timer(&mut self) {
        self.sleep_deadline = None;
        self.sleep_remaining = None;
        self.sleep_after_current = false;
    }

    /// Toggles between playing and paused.  With a stopped but current queue
    /// item, the item is loaded again and playback resumes from its last
    /// remembered position.
    pub fn toggle_pause(&mut self) {
        if self.queue.current().is_none() {
            return;
        }
        if self.is_playing {
            match self.output.pause() {
                Ok(()) => {
                    self.is_playing = false;
                    self.position = self.clamp_position(self.output.position());
                }
                Err(error) => {
                    self.last_error = Some(format!("暂停播放失败：{}", error));
                }
            }
        } else if self.loaded {
            match self.output.play() {
                Ok(()) => {
                    self.is_playing = true;
                    self.last_error = None;
                }
                Err(error) => {
                    self.is_playing = false;
                    self.last_error = Some(format!("继续播放失败：{}", error));
                }
            }
        } else {
            let resume_at = self.position;
            self.load_and_play(resume_at);
        }
    }

    /// Manual next-track action, including "next" in repeat-one mode.
    pub fn next(&mut self) {
        if self.queue.current().is_none() {
            return;
        }
        if self.queue.next_manual().is_some() {
            self.sleep_after_current = false;
            self.load_and_play(Duration::ZERO);
        }
    }

    /// Manual previous-track action.
    pub fn previous(&mut self) {
        if self.queue.current().is_none() {
            return;
        }
        if self.queue.previous_manual().is_some() {
            self.sleep_after_current = false;
            self.load_and_play(Duration::ZERO);
        }
    }

    /// Seeks, clamping to `0..=duration`.
    pub fn seek(&mut self, position: Duration) {
        if self.queue.current().is_none() {
            return;
        }
        let target = self.clamp_position(position);
        if !self.loaded {
            self.position = target;
            return;
        }
        let previous = self.position;
        match self.output.seek(target) {
            Ok(()) => self.position = target,
            Err(error) => {
                self.position = previous;
                self.last_error = Some(format!("跳转播放位置失败：{}", error));
            }
        }
    }

    /// Changes the volume (clamped to `0..=1`).  Muted output stays silent.
    pub fn set_volume(&mut self, volume: f32) {
        self.volume = clamp_volume(volume);
        self.output.set_volume(self.effective_volume());
    }

    /// Mutes or unmutes while keeping the stored volume.
    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        self.output.set_volume(self.effective_volume());
    }

    /// Stops playback and clears the position; the current item is retained.
    pub fn stop(&mut self) {
        let result = self.output.stop();
        self.set_stopped_state();
        if let Err(error) = result {
            self.last_error = Some(format!("停止播放失败：{}", error));
        }
    }

    /// Switches the play mode without changing the queue.
    pub fn set_mode(&mut self, mode: PlayMode) {
        self.queue.set_mode(mode);
    }

    /// Publishes new DSP settings without reloading the current stream.
    pub fn set_dsp(&mut self, dsp: DspSettings) {
        let dsp = dsp.sanitized();
        self.dsp = dsp.clone();
        self.output.update_dsp(&dsp);
    }

    /// Advances the state machine: syncs position and handles natural endings.
    pub fn tick(&mut self) {
        self.tick_at(Instant::now());
    }

    /// Advances the state machine using an explicit wall-clock instant.
    pub fn tick_at(&mut self, now: Instant) {
        if let Some(deadline) = self.sleep_deadline {
            if now >= deadline {
                self.sleep_deadline = None;
                self.sleep_remaining = None;
                if self.is_playing {
                    match self.output.pause() {
                        Ok(()) => {
                            self.is_playing = false;
                            self.position = self.clamp_position(self.output.position());
                        }
                        Err(error) => {
                            self.last_error = Some(format!("暂停播放失败：{}", error));
                        }
                    }
                }
            } else {
                self.sleep_remaining = Some(deadline.saturating_duration_since(now));
            }
        }
        if self.queue.current().is_none() || !self.loaded || !self.is_playing {
            // A paused position is frozen at the value captured by the pause
            // command; the device may still settle by a few buffered samples.
            return;
        }
        if self.output.is_finished() {
            if self.sleep_after_current {
                self.sleep_after_current = false;
                let result = self.output.stop();
                self.set_stopped_state();
                if let Err(error) = result {
                    self.last_error = Some(format!("停止播放失败：{}", error));
                }
            } else if self.queue.next_for_end().is_some() {
                self.load_and_play(Duration::ZERO);
            } else {
                let result = self.output.stop();
                self.set_stopped_state();
                if let Err(error) = result {
                    self.last_error = Some(format!("停止播放失败：{}", error));
                }
            }
            return;
        }
        self.position = self.clamp_position(self.output.position());
    }
}

/// Test/backend double for [`AudioOutput`].
///
/// Clones share one state, so a test keeps a handle while the engine owns the
/// boxed backend.  The fake never touches audio hardware.
#[derive(Clone, Debug)]
pub struct FakeOutput {
    state: Arc<Mutex<FakeState>>,
}

#[derive(Debug)]
struct FakeState {
    loaded: Option<PathBuf>,
    playing: bool,
    position: Duration,
    duration: Duration,
    volume: f32,
    speed: f32,
    dsp: DspSettings,
    finished: bool,
    spectrum: [f32; 32],
    fail_next_load: Option<String>,
    fail_next_play: Option<String>,
    fail_next_pause: Option<String>,
    fail_next_stop: Option<String>,
    fail_next_seek: Option<String>,
    load_count: usize,
    play_count: usize,
}

impl Default for FakeOutput {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeOutput {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(FakeState {
                loaded: None,
                playing: false,
                position: Duration::ZERO,
                duration: Duration::ZERO,
                volume: 1.0,
                speed: 1.0,
                dsp: DspSettings::default(),
                finished: false,
                spectrum: [0.0; 32],
                fail_next_load: None,
                fail_next_play: None,
                fail_next_pause: None,
                fail_next_stop: None,
                fail_next_seek: None,
                load_count: 0,
                play_count: 0,
            })),
        }
    }

    /// Creates a fake whose loaded duration is known (used for seek/end tests).
    pub fn with_duration(duration: Duration) -> Self {
        let fake = Self::new();
        fake.set_duration(duration);
        fake
    }

    fn update(&self, f: impl FnOnce(&mut FakeState)) {
        let mut state = lock(&self.state);
        f(&mut state);
    }

    /// Sets the duration reported after future/current loads.
    pub fn set_duration(&self, duration: Duration) {
        self.update(|state| state.duration = duration);
    }

    pub fn set_spectrum(&self, spectrum: [f32; 32]) {
        self.update(|state| state.spectrum = spectrum);
    }

    /// Fails the next `load` call with `message`.
    pub fn fail_next_load(&self, message: impl Into<String>) {
        self.update(|state| state.fail_next_load = Some(message.into()));
    }

    pub fn fail_next_play(&self, message: impl Into<String>) {
        self.update(|state| state.fail_next_play = Some(message.into()));
    }

    pub fn fail_next_pause(&self, message: impl Into<String>) {
        self.update(|state| state.fail_next_pause = Some(message.into()));
    }

    pub fn fail_next_stop(&self, message: impl Into<String>) {
        self.update(|state| state.fail_next_stop = Some(message.into()));
    }

    pub fn fail_next_seek(&self, message: impl Into<String>) {
        self.update(|state| state.fail_next_seek = Some(message.into()));
    }

    /// Advances a playing fake by `delta`, marking it finished at the duration.
    pub fn advance(&self, delta: Duration) {
        let mut state = lock(&self.state);
        if !state.playing || state.finished {
            return;
        }
        state.position = state.position.saturating_add(delta);
        if !state.duration.is_zero() && state.position >= state.duration {
            state.position = state.duration;
            state.playing = false;
            state.finished = true;
        }
    }

    /// Simulates a stream reaching its natural end.
    pub fn complete(&self) {
        self.update(|state| {
            state.finished = true;
            state.playing = false;
            if !state.duration.is_zero() {
                state.position = state.duration;
            }
        });
    }

    pub fn loaded_path(&self) -> Option<PathBuf> {
        lock(&self.state).loaded.clone()
    }

    pub fn is_playing(&self) -> bool {
        lock(&self.state).playing
    }

    pub fn position(&self) -> Duration {
        lock(&self.state).position
    }

    pub fn duration(&self) -> Duration {
        lock(&self.state).duration
    }

    pub fn volume(&self) -> f32 {
        lock(&self.state).volume
    }

    pub fn speed(&self) -> f32 {
        lock(&self.state).speed
    }

    pub fn dsp(&self) -> DspSettings {
        lock(&self.state).dsp.clone()
    }

    pub fn finished(&self) -> bool {
        lock(&self.state).finished
    }

    pub fn load_count(&self) -> usize {
        lock(&self.state).load_count
    }

    pub fn play_count(&self) -> usize {
        lock(&self.state).play_count
    }
}

impl AudioOutput for FakeOutput {
    fn load(&mut self, path: &Path) -> Result<(), String> {
        let mut state = lock(&self.state);
        if let Some(message) = state.fail_next_load.take() {
            return Err(message);
        }
        state.loaded = Some(path.to_path_buf());
        state.playing = false;
        state.position = Duration::ZERO;
        state.finished = false;
        state.load_count += 1;
        Ok(())
    }

    fn play(&mut self) -> Result<(), String> {
        let mut state = lock(&self.state);
        if let Some(message) = state.fail_next_play.take() {
            return Err(message);
        }
        if state.loaded.is_none() {
            return Err("没有已加载的音频".into());
        }
        state.playing = true;
        state.play_count += 1;
        Ok(())
    }

    fn pause(&mut self) -> Result<(), String> {
        let mut state = lock(&self.state);
        if let Some(message) = state.fail_next_pause.take() {
            return Err(message);
        }
        state.playing = false;
        Ok(())
    }

    fn stop(&mut self) -> Result<(), String> {
        let mut state = lock(&self.state);
        if let Some(message) = state.fail_next_stop.take() {
            return Err(message);
        }
        state.playing = false;
        state.position = Duration::ZERO;
        state.finished = false;
        Ok(())
    }

    fn seek(&mut self, position: Duration) -> Result<(), String> {
        let mut state = lock(&self.state);
        if let Some(message) = state.fail_next_seek.take() {
            return Err(message);
        }
        let target = if state.duration.is_zero() {
            Duration::ZERO
        } else {
            position.min(state.duration)
        };
        state.position = target;
        state.finished = !state.duration.is_zero() && target >= state.duration;
        if state.finished {
            state.playing = false;
        }
        Ok(())
    }

    fn set_volume(&mut self, volume: f32) {
        self.update(|state| state.volume = volume);
    }

    fn set_speed(&mut self, speed: f32) {
        self.update(|state| state.speed = speed);
    }

    fn update_dsp(&mut self, dsp: &DspSettings) {
        self.update(|state| state.dsp = dsp.clone());
    }

    fn position(&self) -> Duration {
        lock(&self.state).position
    }

    fn duration(&self) -> Duration {
        lock(&self.state).duration
    }

    fn is_finished(&self) -> bool {
        lock(&self.state).finished
    }

    fn spectrum(&self) -> [f32; SPECTRUM_BANDS] {
        lock(&self.state).spectrum
    }
}

/// Production Rodio backend.  The output device is opened lazily on the first
/// successful `load`, and opening is retried on subsequent loads after failure.
pub struct RodioOutput {
    shared_dsp: Arc<SharedDsp>,
    volume: f32,
    speed: f32,
    active: Option<ActiveRodio>,
}

struct ActiveRodio {
    // Field order matters: the player is dropped before the device sink.
    player: Player,
    _sink: MixerDeviceSink,
    tap: Arc<Mutex<SpectrumTap>>,
    duration: Duration,
    sample_rate: u32,
}

impl RodioOutput {
    /// Creates a backend without opening an audio device.
    pub fn new(dsp: DspSettings) -> Self {
        Self {
            shared_dsp: Arc::new(SharedDsp::new(dsp)),
            volume: 1.0,
            speed: 1.0,
            active: None,
        }
    }

    /// Shared DSP settings used by sources created by this backend.
    pub fn shared_dsp(&self) -> Arc<SharedDsp> {
        Arc::clone(&self.shared_dsp)
    }

    fn ensure_active(&mut self) -> Result<&mut ActiveRodio, String> {
        if self.active.is_none() {
            let mut sink = DeviceSinkBuilder::open_default_sink()
                .map_err(|error| format!("打开音频输出设备失败：{}", error))?;
            sink.log_on_drop(false);
            let player = Player::connect_new(sink.mixer());
            player.set_volume(self.volume);
            player.set_speed(self.speed);
            self.active = Some(ActiveRodio {
                player,
                _sink: sink,
                tap: Arc::new(Mutex::new(SpectrumTap::new())),
                duration: Duration::ZERO,
                sample_rate: 0,
            });
        }
        Ok(self.active.as_mut().expect("active output is set"))
    }
}

impl AudioOutput for RodioOutput {
    fn load(&mut self, path: &Path) -> Result<(), String> {
        let decoder = decode::open_decoder_checked(path).map_err(|error| error.to_string())?;
        let sample_rate = decoder.sample_rate().get();
        let duration = decoder.total_duration().unwrap_or(Duration::ZERO);
        let shared = Arc::clone(&self.shared_dsp);
        let volume = self.volume;
        let speed = self.speed;

        let active = self.ensure_active()?;
        active.player.clear();
        let tap = Arc::new(Mutex::new(SpectrumTap::new()));
        let source = DspSource::new(decoder, shared, Arc::clone(&tap));
        active.player.append(source);
        active.player.set_volume(volume);
        active.player.set_speed(speed);
        active.tap = tap;
        active.duration = duration;
        active.sample_rate = sample_rate;
        self.shared_dsp.reset_media_clock(Duration::ZERO, sample_rate);
        Ok(())
    }

    fn play(&mut self) -> Result<(), String> {
        let active = self
            .active
            .as_mut()
            .ok_or_else(|| "音频输出设备尚未打开".to_string())?;
        active.player.play();
        Ok(())
    }

    fn pause(&mut self) -> Result<(), String> {
        if let Some(active) = self.active.as_mut() {
            active.player.pause();
        }
        Ok(())
    }

    fn stop(&mut self) -> Result<(), String> {
        if let Some(active) = self.active.as_mut() {
            active.player.clear();
            active.tap = Arc::new(Mutex::new(SpectrumTap::new()));
        }
        self.shared_dsp.reset_media_position(Duration::ZERO);
        Ok(())
    }

    fn seek(&mut self, position: Duration) -> Result<(), String> {
        let active = self
            .active
            .as_mut()
            .ok_or_else(|| "音频输出设备尚未打开".to_string())?;
        let target = if active.duration.is_zero() {
            position
        } else {
            position.min(active.duration)
        };
        let player_target = player_seek_from_media_position(target, self.speed);
        active
            .player
            .try_seek(player_target)
            .map_err(|error| format!("跳转失败：{}", error))?;
        self.shared_dsp.reset_media_position(target);
        Ok(())
    }

    fn set_volume(&mut self, volume: f32) {
        self.volume = clamp_volume(volume);
        if let Some(active) = self.active.as_mut() {
            active.player.set_volume(self.volume);
        }
    }

    fn set_speed(&mut self, speed: f32) {
        self.speed = sanitize_playback_speed(speed);
        if let Some(active) = self.active.as_mut() {
            active.player.set_speed(self.speed);
        }
    }

    fn update_dsp(&mut self, dsp: &DspSettings) {
        self.shared_dsp.set(dsp.clone());
    }

    fn position(&self) -> Duration {
        if self.active.is_none() {
            return Duration::ZERO;
        }
        self.shared_dsp.media_position()
    }

    fn duration(&self) -> Duration {
        self.active
            .as_ref()
            .map(|active| active.duration)
            .unwrap_or(Duration::ZERO)
    }

    fn is_finished(&self) -> bool {
        self.active
            .as_ref()
            .map(|active| active.player.empty())
            .unwrap_or(false)
    }

    fn spectrum(&self) -> [f32; SPECTRUM_BANDS] {
        match self.active.as_ref() {
            Some(active) => {
                // Copy under the lock, then run the FFT after releasing it so the
                // audio thread never waits for the transform.
                let samples = {
                    let tap = lock(&active.tap);
                    tap.recent(FFT_SIZE)
                };
                compute_spectrum(&samples, active.sample_rate)
            }
            None => [0.0; SPECTRUM_BANDS],
        }
    }
}

enum Command {
    PlayQueue { items: Vec<QueueItem>, start: usize },
    RestoreQueue { items: Vec<QueueItem>, start: usize, position: Duration },
    TogglePause,
    Next,
    Previous,
    Seek(Duration),
    SetVolume(f32),
    SetMuted(bool),
    SetSpeed(f32),
    SetSleepCountdown(Duration),
    SetSleepAfterCurrent(bool),
    ClearSleepTimer,
    PlayNext(QueueItem),
    RemoveFromQueue(usize),
    ClearQueue,
    UpdateTrackMetadata {
        id: String,
        title: String,
        artist: String,
        album: String,
    },
    Stop,
    SetMode(PlayMode),
    SetDsp(DspSettings),
    Shutdown,
}

struct EngineInner {
    sender: Sender<Command>,
    snapshot: Arc<Mutex<EngineSnapshot>>,
    spectrum: Arc<Mutex<[f32; SPECTRUM_BANDS]>>,
    handle: Mutex<Option<JoinHandle<()>>>,
    shutdown_sent: AtomicBool,
}

impl Drop for EngineInner {
    fn drop(&mut self) {
        // Last handle going away: ask the worker to exit, but never join here.
        let _ = self.sender.send(Command::Shutdown);
    }
}

/// Cheap-to-clone handle to the background playback engine.
#[derive(Clone)]
pub struct Engine {
    inner: Arc<EngineInner>,
}

fn publish(
    core: &EngineCore,
    snapshot: &Mutex<EngineSnapshot>,
    spectrum: &Mutex<[f32; SPECTRUM_BANDS]>,
) {
    let next_snapshot = core.snapshot();
    let next_spectrum = core.spectrum();
    *lock(snapshot) = next_snapshot;
    *lock(spectrum) = next_spectrum;
}

fn apply_command(core: &mut EngineCore, command: Command) -> bool {
    match command {
        Command::PlayQueue { items, start } => core.play_queue(items, start),
        Command::RestoreQueue {
            items,
            start,
            position,
        } => core.restore_queue(items, start, position),
        Command::TogglePause => core.toggle_pause(),
        Command::Next => core.next(),
        Command::Previous => core.previous(),
        Command::Seek(position) => core.seek(position),
        Command::SetVolume(volume) => core.set_volume(volume),
        Command::SetMuted(muted) => core.set_muted(muted),
        Command::SetSpeed(speed) => core.set_speed(speed),
        Command::SetSleepCountdown(duration) => core.set_sleep_countdown(duration),
        Command::SetSleepAfterCurrent(enabled) => core.set_sleep_after_current(enabled),
        Command::ClearSleepTimer => core.clear_sleep_timer(),
        Command::PlayNext(item) => core.play_next(item),
        Command::RemoveFromQueue(index) => core.remove_from_queue(index),
        Command::ClearQueue => core.clear_queue(),
        Command::UpdateTrackMetadata {
            id,
            title,
            artist,
            album,
        } => {
            core.update_track_metadata(&id, &title, &artist, &album);
        }
        Command::Stop => core.stop(),
        Command::SetMode(mode) => core.set_mode(mode),
        Command::SetDsp(dsp) => core.set_dsp(dsp),
        Command::Shutdown => return true,
    }
    false
}

struct WorkerInit {
    snapshot: Arc<Mutex<EngineSnapshot>>,
    spectrum: Arc<Mutex<[f32; SPECTRUM_BANDS]>>,
    volume: f32,
    muted: bool,
    mode: PlayMode,
    dsp: DspSettings,
    speed: f32,
    seed: u64,
}

fn worker_loop(receiver: Receiver<Command>, init: WorkerInit) {
    let WorkerInit {
        snapshot,
        spectrum,
        volume,
        muted,
        mode,
        dsp,
        speed,
        seed,
    } = init;
    let output = RodioOutput::new(dsp.clone());
    let mut core = EngineCore::with_seed(Box::new(output), volume, muted, mode, dsp, seed);
    core.set_speed(speed);
    publish(&core, &snapshot, &spectrum);

    loop {
        let mut shutdown = false;
        match receiver.recv_timeout(TICK_INTERVAL) {
            Ok(command) => shutdown = apply_command(&mut core, command),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => shutdown = true,
        }
        if shutdown {
            core.stop();
            let mut final_snapshot = core.snapshot();
            final_snapshot.is_playing = false;
            final_snapshot.position = Duration::ZERO;
            *lock(&snapshot) = final_snapshot;
            *lock(&spectrum) = [0.0; SPECTRUM_BANDS];
            break;
        }

        core.tick();
        publish(&core, &snapshot, &spectrum);
    }
}

impl Engine {
    /// Starts the background worker without blocking on audio-device setup.
    ///
    /// Device, decoder and file errors are reported through `last_error`; they
    /// never panic, and later playback commands retry loading the backend.
    pub fn spawn(volume: f32, muted: bool, mode: PlayMode, dsp: DspSettings) -> Self {
        Self::spawn_with_speed(volume, muted, mode, dsp, 1.0)
    }

    /// Like [`Engine::spawn`] with an initial playback speed.
    pub fn spawn_with_speed(
        volume: f32,
        muted: bool,
        mode: PlayMode,
        dsp: DspSettings,
        speed: f32,
    ) -> Self {
        let volume = clamp_volume(volume);
        let dsp = dsp.sanitized();
        let speed = sanitize_playback_speed(speed);
        let initial_snapshot = EngineSnapshot {
            current: None,
            queue_index: None,
            queue_len: 0,
            is_playing: false,
            position: Duration::ZERO,
            duration: Duration::ZERO,
            volume,
            muted,
            mode,
            speed,
            sleep_remaining_ms: None,
            sleep_after_current: false,
            dsp: dsp.clone(),
            last_error: None,
        };
        let snapshot = Arc::new(Mutex::new(initial_snapshot));
        let spectrum = Arc::new(Mutex::new([0.0_f32; SPECTRUM_BANDS]));
        let (sender, receiver) = mpsc::channel();

        let worker_snapshot = Arc::clone(&snapshot);
        let worker_spectrum = Arc::clone(&spectrum);
        let seed = fresh_seed();
        let init = WorkerInit {
            snapshot: worker_snapshot,
            spectrum: worker_spectrum,
            volume,
            muted,
            mode,
            dsp,
            speed,
            seed,
        };
        let spawned = thread::Builder::new()
            .name("tuneunseal-player".into())
            .spawn(move || worker_loop(receiver, init));

        let handle = match spawned {
            Ok(handle) => Some(handle),
            Err(error) => {
                lock(&snapshot).last_error = Some(format!("启动播放线程失败：{}", error));
                None
            }
        };

        Self {
            inner: Arc::new(EngineInner {
                sender,
                snapshot,
                spectrum,
                handle: Mutex::new(handle),
                shutdown_sent: AtomicBool::new(false),
            }),
        }
    }

    fn send(&self, command: Command) {
        if self.inner.sender.send(command).is_err() {
            let mut snapshot = lock(&self.inner.snapshot);
            snapshot.is_playing = false;
            snapshot.last_error = Some("播放线程已停止".into());
            *lock(&self.inner.spectrum) = [0.0; SPECTRUM_BANDS];
        }
    }

    pub fn play_queue(&self, items: Vec<QueueItem>, start: usize) {
        self.send(Command::PlayQueue { items, start });
    }

    pub fn restore_queue(&self, items: Vec<QueueItem>, start: usize, position: Duration) {
        self.send(Command::RestoreQueue {
            items,
            start,
            position,
        });
    }

    pub fn play_next(&self, item: QueueItem) {
        self.send(Command::PlayNext(item));
    }

    pub fn remove_from_queue(&self, index: usize) {
        self.send(Command::RemoveFromQueue(index));
    }

    pub fn clear_queue(&self) {
        self.send(Command::ClearQueue);
    }

    pub fn update_track_metadata(&self, id: &str, title: &str, artist: &str, album: &str) {
        self.send(Command::UpdateTrackMetadata {
            id: id.to_string(),
            title: title.to_string(),
            artist: artist.to_string(),
            album: album.to_string(),
        });
    }

    pub fn toggle_pause(&self) {
        self.send(Command::TogglePause);
    }

    pub fn next(&self) {
        self.send(Command::Next);
    }

    pub fn previous(&self) {
        self.send(Command::Previous);
    }

    pub fn seek(&self, position: Duration) {
        self.send(Command::Seek(position));
    }

    pub fn set_volume(&self, volume: f32) {
        self.send(Command::SetVolume(volume));
    }

    pub fn set_muted(&self, muted: bool) {
        self.send(Command::SetMuted(muted));
    }

    pub fn set_speed(&self, speed: f32) {
        self.send(Command::SetSpeed(speed));
    }

    pub fn set_sleep_countdown(&self, duration: Duration) {
        self.send(Command::SetSleepCountdown(duration));
    }

    pub fn set_sleep_after_current(&self, enabled: bool) {
        self.send(Command::SetSleepAfterCurrent(enabled));
    }

    pub fn clear_sleep_timer(&self) {
        self.send(Command::ClearSleepTimer);
    }

    pub fn stop(&self) {
        self.send(Command::Stop);
    }

    pub fn set_mode(&self, mode: PlayMode) {
        self.send(Command::SetMode(mode));
    }

    pub fn set_dsp(&self, dsp: DspSettings) {
        self.send(Command::SetDsp(dsp));
    }

    /// Returns a cloned snapshot of the last published engine state.
    pub fn snapshot(&self) -> EngineSnapshot {
        lock(&self.inner.snapshot).clone()
    }

    /// Returns the latest 32 spectrum levels, all zero while not playing.
    pub fn spectrum(&self) -> [f32; SPECTRUM_BANDS] {
        if !lock(&self.inner.snapshot).is_playing {
            return [0.0; SPECTRUM_BANDS];
        }
        *lock(&self.inner.spectrum)
    }

    /// Requests worker shutdown and waits for the thread to exit.
    pub fn shutdown(&self) {
        if !self.inner.shutdown_sent.swap(true, Ordering::SeqCst) {
            let _ = self.inner.sender.send(Command::Shutdown);
        }
        // Hold the handle lock while joining so concurrent callers also wait.
        let mut handle = lock(&self.inner.handle);
        if let Some(handle) = handle.take() {
            let _ = handle.join();
        }
    }
}
