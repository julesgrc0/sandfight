use super::card::{Card, NEARBY_VERSION};
use super::radio::{Radio, RadioCommand, RadioEvent};

const FORGET_AFTER_MS: u64 = 12_000;
const UNNAMED: &str = "Joueur";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub id: String,
    pub name: String,
    pub compatible: bool,
}

struct Known {
    place: Place,
    seen_ms: u64,
}

pub struct Finder<R: Radio> {
    radio: R,
    known: Vec<Known>,
    places: Vec<Place>,
    failure: Option<String>,
}

impl<R: Radio> Finder<R> {
    pub fn new(mut radio: R) -> Finder<R> {
        radio.execute(RadioCommand::Scan);
        Finder {
            radio,
            known: Vec::new(),
            places: Vec::new(),
            failure: None,
        }
    }

    pub fn poll(&mut self) {
        let mut events = Vec::new();
        self.radio.poll(&mut events);
        let now = self.radio.now_ms();
        for event in events {
            match event {
                RadioEvent::Found { place, card } => self.found(place, &card, now),
                RadioEvent::Seen { place } => {
                    if let Some(known) = self.known_as(&place) {
                        known.seen_ms = now;
                    }
                }
                RadioEvent::Failed(reason) => self.failure = Some(reason),
                _ => {}
            }
        }
        self.places = self
            .known
            .iter()
            .filter(|known| now.saturating_sub(known.seen_ms) < FORGET_AFTER_MS)
            .map(|known| known.place.clone())
            .collect();
    }

    fn known_as(&mut self, id: &str) -> Option<&mut Known> {
        self.known.iter_mut().find(|known| known.place.id == id)
    }

    fn found(&mut self, id: String, card: &[u8], now: u64) {
        let Some(card) = Card::decode(card) else {
            return;
        };
        let name: String = card.name.chars().filter(|c| !c.is_control()).collect();
        let name = match name.trim() {
            "" => UNNAMED,
            name => name,
        };
        let place = Place {
            id,
            name: name.to_string(),
            compatible: card.version == NEARBY_VERSION,
        };
        match self.known_as(&place.id) {
            Some(known) => {
                known.place = place;
                known.seen_ms = now;
            }
            None => self.known.push(Known {
                place,
                seen_ms: now,
            }),
        }
    }

    pub fn places(&self) -> &[Place] {
        &self.places
    }

    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    pub fn into_radio(mut self) -> R {
        self.radio.execute(RadioCommand::StopScan);
        self.radio
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nearby::{Card, MemoryRadios, NEARBY_VERSION, NearbyTransport};

    fn card(version: u8, name: &str) -> Card {
        Card {
            version,
            name: name.to_string(),
        }
    }

    fn run(radios: &MemoryRadios, finder: &mut Finder<crate::nearby::MemoryRadio>, ms: u64) {
        for _ in 0..ms / 100 {
            radios.advance(100);
            finder.poll();
        }
    }

    fn names<R: Radio>(finder: &Finder<R>) -> Vec<&str> {
        finder
            .places()
            .iter()
            .map(|place| place.name.as_str())
            .collect()
    }

    #[test]
    fn games_are_listed_in_order_of_appearance_and_expire_after_twelve_seconds() {
        let radios = MemoryRadios::new(1);
        let mut finder = Finder::new(radios.radio("chercheur"));
        let first = NearbyTransport::host(radios.radio("b"), &card(NEARBY_VERSION, "Bob"));
        run(&radios, &mut finder, 1500);
        let second = NearbyTransport::host(radios.radio("a"), &card(9, ""));
        run(&radios, &mut finder, 3000);
        assert_eq!(names(&finder), ["Bob", "Joueur"]);
        assert_eq!(finder.places()[0].id, "b");
        assert!(finder.places()[0].compatible);
        assert!(!finder.places()[1].compatible);
        drop(first);
        run(&radios, &mut finder, 10_000);
        assert_eq!(names(&finder), ["Bob", "Joueur"]);
        run(&radios, &mut finder, 3000);
        assert_eq!(names(&finder), ["Joueur"]);
        drop(second);
        run(&radios, &mut finder, 14_000);
        assert!(finder.places().is_empty());
        assert_eq!(finder.failure(), None);
    }

    #[derive(Default)]
    struct Scripted {
        commands: Vec<RadioCommand>,
        events: Vec<RadioEvent>,
        now: u64,
    }

    impl Radio for Scripted {
        fn execute(&mut self, command: RadioCommand) {
            self.commands.push(command);
        }

        fn poll(&mut self, out: &mut Vec<RadioEvent>) {
            out.append(&mut self.events);
        }

        fn now_ms(&self) -> u64 {
            self.now
        }
    }

    #[test]
    fn a_game_seen_again_comes_back_and_a_failure_is_kept() {
        let mut finder = Finder::new(Scripted::default());
        let place = "x".to_string();
        finder.radio.events.push(RadioEvent::Found {
            place: place.clone(),
            card: card(NEARBY_VERSION, "Zoé\n\0").encode(),
        });
        finder.poll();
        assert_eq!(names(&finder), ["Zoé"]);
        finder.radio.now = 12_000;
        finder.poll();
        assert!(finder.places().is_empty());
        finder.radio.events.push(RadioEvent::Seen { place });
        finder.radio.events.push(RadioEvent::Seen {
            place: "inconnu".to_string(),
        });
        finder
            .radio
            .events
            .push(RadioEvent::Failed("éteint".to_string()));
        finder.poll();
        assert_eq!(names(&finder), ["Zoé"]);
        assert_eq!(finder.failure(), Some("éteint"));
        let radio = finder.into_radio();
        assert_eq!(radio.commands, [RadioCommand::Scan, RadioCommand::StopScan]);
    }
}
