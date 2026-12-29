use sf_profile::{Event, NameInfo, Recording, Shape};

const SPAN: u8 = 0;
const INTERVAL: u8 = 2;
const COUNTER: u8 = 4;
const MARK: u8 = 5;
const FRAME_START: u8 = 6;

const IDLE_GAP_NS: u64 = 1_000;

pub enum Part {
    Span(&'static str, u64, Vec<Part>),
    Count(&'static str, &'static str, u32),
    Mark(&'static str, u32),
    CountOn(&'static str, u8, u32),
}

pub fn us(microseconds: u64) -> u64 {
    microseconds * 1_000
}

pub fn span(key: &'static str, duration_us: u64, parts: Vec<Part>) -> Part {
    Part::Span(key, us(duration_us), parts)
}

#[derive(Default)]
pub struct Builder {
    recording: Recording,
    now_ns: u64,
}

fn track_of(key: &str) -> u8 {
    match key.split('.').next() {
        Some("simulation") => 1,
        Some("rendu") => 2,
        Some("reseau") => 3,
        _ => 0,
    }
}

impl Builder {
    pub fn new() -> Builder {
        let mut builder = Builder::default();
        builder.recording.tracks = [(0, "Image"), (1, "Simulation"), (2, "Rendu"), (3, "Réseau")]
            .map(|(number, label)| (number, label.to_string()))
            .to_vec();
        builder
    }

    pub fn info(mut self, key: &str, value: &str) -> Builder {
        self.recording.set(key, value);
        self
    }

    pub fn track(mut self, number: u8, label: &str) -> Builder {
        self.recording.tracks.push((number, label.to_string()));
        self
    }

    fn name(&mut self, key: &str, shape: Shape, unit: &str) -> u16 {
        self.recording.index_of(key).unwrap_or_else(|| {
            self.recording.names.push(NameInfo {
                key: key.to_string(),
                track: track_of(key),
                shape,
                unit: unit.to_string(),
            });
            self.recording.index_of(key).expect("name just added")
        })
    }

    fn push(&mut self, at_ns: u64, name: u16, sort: u8, depth: u8, value: u64) {
        let track = self.recording.names[usize::from(name)].track;
        self.recording.events.push(Event {
            at_ns,
            value: u32::try_from(value).expect("short event"),
            name,
            track,
            kind: sort | (depth << 4),
        });
    }

    fn part(&mut self, part: &Part, depth: u8) {
        match part {
            Part::Span(key, duration_ns, parts) => {
                let name = self.name(key, Shape::Span, "");
                let start_ns = self.now_ns;
                for part in parts {
                    self.part(part, depth + 1);
                }
                self.now_ns = start_ns + duration_ns;
                self.push(start_ns, name, SPAN, depth, *duration_ns);
            }
            Part::Count(key, unit, value) => {
                let name = self.name(key, Shape::Counter, unit);
                self.push(self.now_ns, name, COUNTER, depth, u64::from(*value));
            }
            Part::CountOn(key, track, value) => {
                let name = self.name(key, Shape::Counter, "ticks");
                self.push(self.now_ns, name, COUNTER, depth, u64::from(*value));
                self.recording
                    .events
                    .last_mut()
                    .expect("event just pushed")
                    .track = *track;
            }
            Part::Mark(key, value) => {
                let name = self.name(key, Shape::Mark, "");
                self.push(self.now_ns, name, MARK, depth, u64::from(*value));
            }
        }
    }

    pub fn frame(mut self, number: u32, root: Part) -> Builder {
        let name = self.name("image", Shape::Span, "");
        self.push(self.now_ns, name, FRAME_START, 0, u64::from(number));
        self.part(&root, 0);
        self.now_ns += IDLE_GAP_NS;
        self
    }

    pub fn loose(mut self, part: Part) -> Builder {
        self.part(&part, 0);
        self.now_ns += IDLE_GAP_NS;
        self
    }

    pub fn interval(mut self, key: &str, track: u8, at_us: u64, duration_us: u64) -> Builder {
        let name = self.name(key, Shape::Interval, "");
        self.recording.events.push(Event {
            at_ns: us(at_us),
            value: u32::try_from(us(duration_us)).expect("short interval"),
            name,
            track,
            kind: INTERVAL,
        });
        self
    }

    pub fn build(self) -> Recording {
        self.recording
    }
}

pub fn one_slow_call_among_thousands() -> Recording {
    let mut builder = Builder::new();
    for number in 1..=100 {
        let mut parts = vec![span("rendu.lourd", 4_000, vec![])];
        parts.extend((0..50).map(|_| span("rendu.bref", 2, vec![])));
        let mut duration = 4_100;
        if number == 1 {
            parts.push(span("rendu.bref", 20_000, vec![]));
            duration += 20_000;
        }
        builder = builder.frame(number, span("image", duration, parts));
    }
    builder.build()
}

const LATE_IMAGE: u32 = 62;

fn image(number: u32) -> Part {
    let late = number == LATE_IMAGE;
    let mut tick = vec![
        Part::Mark("simulation.numero", number),
        span(
            "simulation.monde",
            500,
            vec![Part::Count("simulation.visitees", "cellules", 5_000)],
        ),
    ];
    if number.is_multiple_of(60) {
        tick.push(span(
            "simulation.controle",
            200,
            vec![Part::Count("simulation.lues", "cellules", 100_000)],
        ));
    }
    if late {
        tick.push(span(
            "simulation.placement",
            12_000,
            vec![Part::Count("simulation.colonnes", "colonnes", 40_960)],
        ));
    }
    let tick_us = if late { 12_850 } else { 850 };
    let mut terrain = vec![span(
        "rendu.horizon",
        600,
        vec![Part::Count("rendu.colonnes", "colonnes", 1_280)],
    )];
    if late {
        terrain.push(span("rendu.texture", 7_000, vec![]));
    }
    let terrain_us = if late { 7_800 } else { 800 };
    let simulated_us = if number.is_multiple_of(10) { 3_000 } else { 0 };
    let mut network = vec![];
    if simulated_us > 0 {
        network.push(span("reseau.simules", simulated_us, vec![]));
    }
    let work_us = if late { 21_000 } else { 2_000 };
    span(
        "image",
        work_us + simulated_us + 10_000,
        vec![
            span("image.entrees", 50, vec![]),
            span(
                "image.ticks",
                tick_us + 50,
                vec![
                    Part::Count("image.ticks_joues", "ticks", 1),
                    span("simulation.tick", tick_us, tick),
                ],
            ),
            span("image.camera", 5, vec![]),
            span("rendu.terrain", terrain_us, terrain),
            span("rendu.monde", 50, vec![span("rendu.texte", 8, vec![])]),
            span("rendu.interface", 80, vec![span("rendu.texte", 30, vec![])]),
            span("reseau.tour", 40 + simulated_us, network),
            span(
                "image.presentation",
                10_030,
                vec![span("image.attente", 10_000, vec![])],
            ),
        ],
    )
}

pub fn recording() -> Recording {
    let mut builder = Builder::new()
        .info("scenario", "partie")
        .info("taille", "Immense")
        .info("plateforme", "web")
        .info("commit", "739254b")
        .info("horloge_ns", "5000")
        .loose(span("image", 2_000, vec![]));
    for number in 1..=121 {
        builder = builder.frame(number, image(number));
    }
    builder.build()
}

pub fn without_frames() -> Recording {
    let mut builder = Builder::new()
        .info("scenario", "réseau")
        .info("reseau", "mobile")
        .track(8, "Hôte")
        .track(9, "Pair 1");
    for turn in 0..20 {
        builder = builder.loose(Part::Count("reseau.tampon", "ticks", 2 + turn % 3));
    }
    builder
        .interval("reseau.commande", 8, 0, 40_000)
        .interval("reseau.commande", 8, 10_000, 60_000)
        .interval("reseau.blocage", 9, 20_000, 5_000)
        .build()
}
