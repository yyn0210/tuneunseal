//! Pure playback queue and play-mode logic.

use crate::model::{PlayMode, QueueItem};

/// Owns the ordered play queue, current index and an injectable deterministic RNG.
#[derive(Clone, Debug)]
pub struct PlayQueue {
    items: Vec<QueueItem>,
    current: Option<usize>,
    mode: PlayMode,
    rng_state: u64,
    shuffle_history: Vec<usize>,
}

impl PlayQueue {
    pub fn new(mode: PlayMode, seed: u64) -> Self {
        Self {
            items: Vec::new(),
            current: None,
            mode,
            rng_state: normalize_seed(seed),
            shuffle_history: Vec::new(),
        }
    }

    pub fn with_items(items: Vec<QueueItem>, start: usize, mode: PlayMode, seed: u64) -> Self {
        let mut queue = Self::new(mode, seed);
        queue.replace(items, start);
        queue
    }

    /// Replace the queue content and set the current index.
    pub fn replace(&mut self, items: Vec<QueueItem>, start: usize) {
        self.shuffle_history.clear();
        self.items = items;
        self.current = if self.items.is_empty() || start >= self.items.len() {
            None
        } else {
            Some(start)
        };
    }

    pub fn items(&self) -> &[QueueItem] {
        &self.items
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn current_index(&self) -> Option<usize> {
        self.current
    }

    pub fn current(&self) -> Option<&QueueItem> {
        self.current.and_then(|index| self.items.get(index))
    }

    pub fn item(&self, index: usize) -> Option<&QueueItem> {
        self.items.get(index)
    }

    pub fn mode(&self) -> PlayMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: PlayMode) {
        if self.mode != mode {
            self.shuffle_history.clear();
        }
        self.mode = mode;
    }

    pub fn set_seed(&mut self, seed: u64) {
        self.rng_state = normalize_seed(seed);
    }

    /// Jump to an explicit queue index (used by the UI queue drawer).
    pub fn jump(&mut self, index: usize) -> Option<usize> {
        if index < self.items.len() {
            self.shuffle_history.clear();
            self.current = Some(index);
            Some(index)
        } else {
            None
        }
    }

    /// Insert a new item after the current item ("play next").
    ///
    /// When the queue is empty the item becomes the sole current item; it is
    /// not started. Returns the inserted index.
    pub fn insert_next(&mut self, item: QueueItem) -> usize {
        if let Some(current) = self.current {
            let index = (current + 1).min(self.items.len());
            self.items.insert(index, item);
            self.current = Some(current);
            self.shuffle_history.clear();
            index
        } else {
            let was_empty = self.items.is_empty();
            self.items.push(item);
            let index = self.items.len() - 1;
            if was_empty {
                self.current = Some(0);
            }
            self.shuffle_history.clear();
            index
        }
    }

    /// Insert a new item at an explicit index (clamped to the queue length).
    pub fn insert_at(&mut self, index: usize, item: QueueItem) -> usize {
        let index = index.min(self.items.len());
        self.items.insert(index, item);
        if let Some(current) = self.current {
            if index <= current {
                self.current = Some(current + 1);
            }
        }
        self.shuffle_history.clear();
        index
    }

    /// Remove the item at `index`. Returns the removed item, or `None` when
    /// the index is out of range. When the current item is removed, the
    /// successor becomes current, falling back to the previous item, or
    /// `None` when the queue becomes empty.
    pub fn remove_at(&mut self, index: usize) -> Option<QueueItem> {
        if index >= self.items.len() {
            return None;
        }
        let removed = self.items.remove(index);
        self.shuffle_history.clear();
        if let Some(current) = self.current {
            if index < current {
                self.current = Some(current - 1);
            } else if index == current {
                if self.items.is_empty() {
                    self.current = None;
                } else if index < self.items.len() {
                    self.current = Some(index);
                } else {
                    self.current = Some(self.items.len() - 1);
                }
            }
        }
        Some(removed)
    }

    /// Remove every item and clear the current index.
    pub fn clear(&mut self) {
        self.items.clear();
        self.current = None;
        self.shuffle_history.clear();
    }

    /// Refresh display metadata for every queue item with the given track id.
    pub fn update_metadata(&mut self, id: &str, title: &str, artist: &str, album: &str) -> bool {
        let mut changed = false;
        for item in &mut self.items {
            if item.id == id {
                item.title = title.to_string();
                item.artist = artist.to_string();
                item.album = album.to_string();
                changed = true;
            }
        }
        changed
    }

    /// Advance when the current track ends naturally.
    pub fn next_for_end(&mut self) -> Option<usize> {
        let cur = self.current?;
        if self.items.is_empty() {
            return None;
        }
        match self.mode {
            PlayMode::Sequential => {
                let next = cur + 1;
                if next < self.items.len() {
                    self.current = Some(next);
                    Some(next)
                } else {
                    None
                }
            }
            PlayMode::RepeatAll => {
                let next = (cur + 1) % self.items.len();
                self.current = Some(next);
                Some(next)
            }
            PlayMode::RepeatOne => Some(cur),
            PlayMode::Shuffle => {
                let next = self.random_other(cur)?;
                self.shuffle_history.push(cur);
                self.current = Some(next);
                Some(next)
            }
        }
    }

    /// Manual "next track" action.
    pub fn next_manual(&mut self) -> Option<usize> {
        let cur = self.current?;
        if self.items.is_empty() {
            return None;
        }
        match self.mode {
            PlayMode::Sequential => {
                let next = cur + 1;
                if next < self.items.len() {
                    self.current = Some(next);
                    Some(next)
                } else {
                    None
                }
            }
            PlayMode::RepeatAll | PlayMode::RepeatOne => {
                let next = (cur + 1) % self.items.len();
                self.current = Some(next);
                Some(next)
            }
            PlayMode::Shuffle => {
                let next = self.random_other(cur)?;
                self.shuffle_history.push(cur);
                self.current = Some(next);
                Some(next)
            }
        }
    }

    /// Manual "previous track" action.
    pub fn previous_manual(&mut self) -> Option<usize> {
        let cur = self.current?;
        if self.items.is_empty() {
            return None;
        }
        match self.mode {
            PlayMode::Sequential => {
                if cur > 0 {
                    self.current = Some(cur - 1);
                    Some(cur - 1)
                } else {
                    None
                }
            }
            PlayMode::RepeatAll | PlayMode::RepeatOne => {
                let prev = if cur == 0 { self.items.len() - 1 } else { cur - 1 };
                self.current = Some(prev);
                Some(prev)
            }
            PlayMode::Shuffle => {
                if let Some(prev) = self.shuffle_history.pop() {
                    self.current = Some(prev);
                    Some(prev)
                } else {
                    let prev = self.random_other(cur)?;
                    self.current = Some(prev);
                    Some(prev)
                }
            }
        }
    }

    fn random_other(&mut self, cur: usize) -> Option<usize> {
        let len = self.items.len();
        if len == 0 {
            return None;
        }
        if len == 1 {
            return Some(cur);
        }
        let pick = (self.next_random() % (len as u64 - 1)) as usize;
        Some(if pick >= cur { pick + 1 } else { pick })
    }

    fn next_random(&mut self) -> u64 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

fn normalize_seed(seed: u64) -> u64 {
    if seed == 0 {
        0x9E37_79B9_7F4A_7C15
    } else {
        seed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(i: usize) -> QueueItem {
        QueueItem {
            id: format!("t{i}"),
            title: format!("Track {i}"),
            artist: "Artist".into(),
            album: "Album".into(),
            path: format!("C:/music/{i}.mp3").into(),
            duration_ms: 1000,
            source_label: None,
        }
    }

    fn queue(mode: PlayMode) -> PlayQueue {
        PlayQueue::with_items(vec![item(0), item(1), item(2)], 0, mode, 42)
    }

    #[test]
    fn sequential_stops_at_end() {
        let mut q = queue(PlayMode::Sequential);
        assert_eq!(q.next_for_end(), Some(1));
        assert_eq!(q.next_for_end(), Some(2));
        assert_eq!(q.next_for_end(), None);
        assert_eq!(q.current_index(), Some(2));
        assert_eq!(q.current().unwrap().id, "t2");
    }

    #[test]
    fn repeat_all_wraps() {
        let mut q = queue(PlayMode::RepeatAll);
        assert_eq!(q.next_for_end(), Some(1));
        assert_eq!(q.next_for_end(), Some(2));
        assert_eq!(q.next_for_end(), Some(0));
    }

    #[test]
    fn repeat_one_replays_current() {
        let mut q = queue(PlayMode::RepeatOne);
        q.jump(1);
        assert_eq!(q.next_for_end(), Some(1));
        assert_eq!(q.next_manual(), Some(2));
    }

    #[test]
    fn shuffle_never_repeats_current_immediately() {
        let mut q = queue(PlayMode::Shuffle);
        let mut prev = 0usize;
        for _ in 0..100 {
            let next = q.next_for_end().unwrap();
            assert_ne!(next, prev);
            prev = next;
        }
        assert_eq!(q.items().len(), 3);
    }

    #[test]
    fn shuffle_previous_uses_history() {
        let mut q = queue(PlayMode::Shuffle);
        let first = q.current_index().unwrap();
        let second = q.next_manual().unwrap();
        assert_ne!(first, second);
        assert_eq!(q.previous_manual(), Some(first));
    }

    #[test]
    fn previous_wraps_for_repeat_all() {
        let mut q = queue(PlayMode::RepeatAll);
        assert_eq!(q.previous_manual(), Some(2));
        assert_eq!(q.previous_manual(), Some(1));
    }

    #[test]
    fn jump_and_replace_validation() {
        let mut q = queue(PlayMode::Sequential);
        assert_eq!(q.jump(9), None);
        assert_eq!(q.jump(2), Some(2));
        q.replace(vec![item(7)], 5);
        assert_eq!(q.current_index(), None);
        q.replace(Vec::new(), 0);
        assert!(q.is_empty());
        assert_eq!(q.next_for_end(), None);
    }

    #[test]
    fn insert_next_after_current_and_on_empty_queue() {
        let mut q = queue(PlayMode::Sequential);
        q.jump(1);
        let inserted = q.insert_next(item(9));
        assert_eq!(inserted, 2);
        assert_eq!(q.items().len(), 4);
        assert_eq!(q.current().unwrap().id, "t1");
        assert_eq!(q.items().iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), vec!["t0", "t1", "t9", "t2"]);

        let mut empty = PlayQueue::new(PlayMode::RepeatAll, 1);
        let index = empty.insert_next(item(5));
        assert_eq!(index, 0);
        assert_eq!(empty.current_index(), Some(0));
        assert_eq!(empty.items().len(), 1);
    }

    #[test]
    fn remove_at_adjusts_current_index() {
        let mut q = queue(PlayMode::Sequential);
        q.jump(1);
        // Removing an item before current shifts the index down.
        assert!(q.remove_at(0).is_some());
        assert_eq!(q.current_index(), Some(0));
        assert_eq!(q.current().unwrap().id, "t1");
        // Removing the current item selects its successor.
        assert!(q.remove_at(0).is_some());
        assert_eq!(q.current_index(), Some(0));
        assert_eq!(q.current().unwrap().id, "t2");
        // Removing the last current item selects the previous one.
        assert!(q.remove_at(0).is_some());
        assert_eq!(q.current_index(), None);
        assert!(q.is_empty());
        assert!(q.remove_at(0).is_none());
    }

    #[test]
    fn remove_middle_preserves_current_and_clear_resets() {
        let mut q = queue(PlayMode::Shuffle);
        q.jump(0);
        let _ = q.next_manual();
        q.jump(0);
        assert!(q.remove_at(2).is_some());
        assert_eq!(q.current_index(), Some(0));
        assert_eq!(q.items().len(), 2);
        q.clear();
        assert!(q.is_empty());
        assert_eq!(q.current_index(), None);
    }
}
