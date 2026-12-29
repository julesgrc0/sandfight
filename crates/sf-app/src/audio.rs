use crate::volume::Volume;
use raylib::core::error::LoadSoundError;
use raylib::prelude::*;
use sf_assets::{SAMPLE_RATE, Sfx, SynthParams, encode_wav, render};
use std::cell::RefCell;
use std::time::{Duration, Instant};

struct Shelf<T> {
    items: Vec<Option<T>>,
    failed: Vec<bool>,
}

impl<T> Shelf<T> {
    fn new(count: usize) -> Self {
        Self {
            items: (0..count).map(|_| None).collect(),
            failed: vec![false; count],
        }
    }

    fn missing(&self, index: usize) -> bool {
        self.items.get(index).is_some_and(Option::is_none) && !self.failed[index]
    }

    fn complete(&self) -> bool {
        (0..self.items.len()).all(|index| !self.missing(index))
    }

    fn make(&mut self, index: usize, make: &mut impl FnMut(usize) -> Option<T>) {
        if !self.missing(index) {
            return;
        }
        match make(index) {
            Some(item) => self.items[index] = Some(item),
            None => self.failed[index] = true,
        }
    }

    fn get(&mut self, index: usize, mut make: impl FnMut(usize) -> Option<T>) -> Option<&T> {
        self.make(index, &mut make);
        self.items.get(index)?.as_ref()
    }

    fn put(&mut self, index: usize, item: T) {
        if let Some(slot) = self.items.get_mut(index) {
            *slot = Some(item);
            self.failed[index] = false;
        }
    }

    fn fill(
        &mut self,
        first: usize,
        budget: Duration,
        mut spent: impl FnMut() -> Duration,
        mut make: impl FnMut(usize) -> Option<T>,
    ) -> bool {
        for index in std::iter::once(first).chain(0..self.items.len()) {
            if !self.missing(index) {
                continue;
            }
            self.make(index, &mut make);
            if spent() >= budget {
                break;
            }
        }
        self.complete()
    }
}

pub struct SoundBank {
    device: &'static RaylibAudio,
    sounds: RefCell<Shelf<Sound<'static>>>,
    preview: Option<Sound<'static>>,
}

const LARGE_EXPLOSION_RADIUS: i32 = 20;

fn load_sound(
    audio: &'static RaylibAudio,
    params: &SynthParams,
) -> Result<Sound<'static>, LoadSoundError> {
    let bytes = encode_wav(&render(params), SAMPLE_RATE);
    let wave = audio.new_wave_from_memory(".wav", &bytes)?;
    audio.new_sound_from_wave(&wave)
}

fn make_sound(audio: &'static RaylibAudio, index: usize) -> Option<Sound<'static>> {
    let sfx = Sfx::ALL.get(index)?;
    load_sound(audio, &sfx.params())
        .map_err(|error| log::warn!("son indisponible : {error}"))
        .ok()
}

fn index_of(sfx: Sfx) -> Option<usize> {
    Sfx::ALL.iter().position(|candidate| *candidate == sfx)
}

pub fn sounds_wait_for_terrain(in_battle: bool, terrain_upload_pending: bool) -> bool {
    in_battle && terrain_upload_pending
}

impl SoundBank {
    pub fn new() -> Option<Self> {
        let device = match RaylibAudio::init_audio_device() {
            Ok(device) => device,
            Err(error) => {
                log::warn!("audio indisponible : {error}");
                return None;
            }
        };
        Some(Self {
            device: Box::leak(Box::new(device)),
            sounds: RefCell::new(Shelf::new(Sfx::ALL.len())),
            preview: None,
        })
    }

    pub fn ready(&self) -> bool {
        self.sounds.borrow().complete()
    }

    pub fn prepare(&mut self, budget: Duration) -> bool {
        let started = Instant::now();
        let device = self.device;
        self.sounds.get_mut().fill(
            index_of(Sfx::UiClick).unwrap_or(0),
            budget,
            || started.elapsed(),
            |index| make_sound(device, index),
        )
    }

    pub fn set_volume(&self, volume: Volume) {
        self.device.set_master_volume(volume.gain());
    }

    pub fn play(&self, sfx: Sfx) {
        let Some(index) = index_of(sfx) else {
            return;
        };
        let device = self.device;
        if let Some(sound) = self
            .sounds
            .borrow_mut()
            .get(index, |index| make_sound(device, index))
        {
            sound.play();
        }
    }

    pub fn replace(&mut self, sfx: Sfx, params: &SynthParams) {
        let Some(index) = index_of(sfx) else {
            return;
        };
        match load_sound(self.device, params) {
            Ok(sound) => self.sounds.get_mut().put(index, sound),
            Err(error) => log::warn!("son non remplacé : {error}"),
        }
    }

    pub fn preview(&mut self, params: &SynthParams) {
        match load_sound(self.device, params) {
            Ok(sound) => {
                sound.play();
                self.preview = Some(sound);
            }
            Err(error) => log::warn!("aperçu indisponible : {error}"),
        }
    }

    pub fn click(&self) {
        self.play(Sfx::UiClick);
    }

    pub fn paint(&self) {
        self.play(Sfx::Paint);
    }

    pub fn explosion(&self, radius: i32) {
        if radius < LARGE_EXPLOSION_RADIUS {
            self.play(Sfx::ExplosionSmall);
        } else {
            self.play(Sfx::ExplosionLarge);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spent_per_call(step_ms: u64) -> impl FnMut() -> Duration {
        let mut calls = 0;
        move || {
            calls += 1;
            Duration::from_millis(calls * step_ms)
        }
    }

    fn filled(shelf: &mut Shelf<usize>, step_ms: u64, budget_ms: u64) -> (Vec<usize>, bool) {
        let mut made = Vec::new();
        let done = shelf.fill(
            2,
            Duration::from_millis(budget_ms),
            spent_per_call(step_ms),
            |index| {
                made.push(index);
                Some(index)
            },
        );
        (made, done)
    }

    #[test]
    fn the_first_item_comes_first_and_the_budget_stops_the_work() {
        let mut shelf = Shelf::new(5);
        assert_eq!(filled(&mut shelf, 2, 4), (vec![2, 0], false));
        assert_eq!(filled(&mut shelf, 2, 4), (vec![1, 3], false));
        assert_eq!(filled(&mut shelf, 2, 4), (vec![4], true));
        assert_eq!(filled(&mut shelf, 2, 4), (vec![], true));
    }

    #[test]
    fn sounds_wait_only_for_a_terrain_about_to_be_painted_in_battle() {
        assert!(sounds_wait_for_terrain(true, true));
        assert!(!sounds_wait_for_terrain(true, false));
        assert!(!sounds_wait_for_terrain(false, true));
        assert!(!sounds_wait_for_terrain(false, false));
    }

    #[test]
    fn each_call_makes_at_least_one_item() {
        let mut shelf = Shelf::new(3);
        assert_eq!(filled(&mut shelf, 100, 4), (vec![2], false));
        assert_eq!(filled(&mut shelf, 100, 0), (vec![0], false));
    }

    #[test]
    fn an_item_asked_for_is_made_once() {
        let mut shelf = Shelf::new(3);
        let mut made = Vec::new();
        for _ in 0..2 {
            let item = shelf.get(1, |index| {
                made.push(index);
                Some(index * 10)
            });
            assert_eq!(item, Some(&10));
        }
        assert_eq!(made, [1]);
        assert_eq!(filled(&mut shelf, 1, 100), (vec![2, 0], true));
    }

    #[test]
    fn a_failed_item_is_not_tried_again_and_does_not_hold_the_others_back() {
        let mut shelf: Shelf<usize> = Shelf::new(3);
        let mut tried = Vec::new();
        for _ in 0..2 {
            assert!(
                shelf.fill(0, Duration::from_millis(100), spent_per_call(1), |index| {
                    tried.push(index);
                    (index != 0).then_some(index)
                })
            );
        }
        assert_eq!(tried, [0, 1, 2]);
        assert_eq!(shelf.get(0, |_| Some(7)), None);
    }

    #[test]
    fn a_replaced_item_is_kept() {
        let mut shelf = Shelf::new(3);
        shelf.put(2, 42);
        assert_eq!(filled(&mut shelf, 1, 100), (vec![0, 1], true));
        assert_eq!(shelf.get(2, |_| Some(0)), Some(&42));
    }
}
