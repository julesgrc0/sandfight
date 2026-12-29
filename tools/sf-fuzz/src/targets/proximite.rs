use super::{kind, label, pack, unpack};
use crate::engine::Target;
use sf_net::{
    Card, HOST, MemoryRadio, MemoryRadios, NEARBY_VERSION, NearbyTransport, Radio, RadioCommand,
    RadioEvent, Transport, TransportEvent,
};
use std::cell::RefCell;
use std::rc::Rc;

const GUEST_LINK: u32 = 1;
const ROOMS: [usize; 5] = [20, 23, 100, 182, 512];
const SETTLE_POLLS: u32 = 200;

pub fn target() -> Target {
    Target {
        name: "proximite",
        corpus,
        run,
    }
}

type Frames = Rc<RefCell<Vec<Vec<u8>>>>;

struct Tapped {
    inner: MemoryRadio,
    frames: Frames,
}

impl Radio for Tapped {
    fn execute(&mut self, command: RadioCommand) {
        if let RadioCommand::Send { frame, .. } = &command {
            self.frames.borrow_mut().push(frame.clone());
        }
        self.inner.execute(command);
    }

    fn poll(&mut self, out: &mut Vec<RadioEvent>) {
        self.inner.poll(out);
    }

    fn now_ms(&self) -> u64 {
        self.inner.now_ms()
    }
}

fn card() -> Card {
    Card {
        version: NEARBY_VERSION,
        name: "Hote".to_string(),
    }
}

fn corpus() -> Vec<Vec<u8>> {
    let radios = MemoryRadios::new(3);
    let from_host = Frames::default();
    let from_guest = Frames::default();
    let mut host = NearbyTransport::host(
        Tapped {
            inner: radios.radio("hote"),
            frames: from_host.clone(),
        },
        &card(),
    );
    let mut guest = NearbyTransport::join(
        Tapped {
            inner: radios.radio("invite"),
            frames: from_guest.clone(),
        },
        "hote",
    );
    let mut events = Vec::new();
    for step in 0..400 {
        radios.advance(16);
        host.poll(&mut events);
        guest.poll(&mut events);
        events.clear();
        if step == 40 {
            for size in [10, 400, 6000] {
                host.send(1, &vec![7; size]);
                guest.send(HOST, &vec![9; size]);
            }
            host.send_fast(1, &[1; 60]);
            guest.send_fast(HOST, &[2; 60]);
        }
    }
    let host_frames = from_host.borrow().clone();
    let guest_frames = from_guest.borrow().clone();
    let mut corpus = vec![pack(0, &guest_frames), pack(1, &host_frames)];
    corpus.push(pack(0, &guest_frames[..guest_frames.len().min(6)]));
    corpus.push(pack(1, &host_frames[..host_frames.len().min(6)]));
    let mut card_entry = vec![0x10];
    card_entry.extend(card().encode());
    corpus.push(card_entry);
    corpus
}

struct Shared {
    events: Vec<RadioEvent>,
    clock: u64,
}

struct Scripted(Rc<RefCell<Shared>>);

impl Radio for Scripted {
    fn execute(&mut self, _command: RadioCommand) {}

    fn poll(&mut self, out: &mut Vec<RadioEvent>) {
        out.append(&mut self.0.borrow_mut().events);
    }

    fn now_ms(&self) -> u64 {
        self.0.borrow().clock
    }
}

fn note(trace: &mut String, events: &mut Vec<TransportEvent>) {
    for event in events.drain(..) {
        let step = kind(&event);
        if !trace.ends_with(&step) && trace.len() < 160 {
            trace.push_str(&step);
            trace.push(',');
        }
    }
}

fn run(input: &[u8]) -> u64 {
    let Some(&flags) = input.first() else {
        return label("vide");
    };
    if flags & 0x10 != 0 {
        return label(&format!("carte:{}", Card::decode(&input[1..]).is_some()));
    }
    let (_, frames) = unpack(input);
    let shared = Rc::new(RefCell::new(Shared {
        events: Vec::new(),
        clock: 0,
    }));
    let guest = flags & 1 == 1;
    let radio = Scripted(shared.clone());
    let mut transport = if guest {
        NearbyTransport::join(radio, "lieu")
    } else {
        NearbyTransport::host(radio, &card())
    };
    let link = if guest { GUEST_LINK } else { 1 };
    shared.borrow_mut().events.push(RadioEvent::Opened {
        link,
        room: ROOMS[usize::from(flags >> 1) % ROOMS.len()],
    });
    let mut events = Vec::new();
    let mut trace = String::new();
    transport.poll(&mut events);
    for frame in frames {
        {
            let mut shared = shared.borrow_mut();
            shared.events.push(RadioEvent::Frame {
                link,
                frame: frame.to_vec(),
            });
            shared.clock += 20;
        }
        transport.poll(&mut events);
        note(&mut trace, &mut events);
    }
    for peer in transport.peers() {
        transport.send(peer, &[7; 700]);
        transport.send_fast(peer, &[3; 40]);
    }
    for _ in 0..SETTLE_POLLS {
        shared.borrow_mut().clock += 25;
        transport.poll(&mut events);
        note(&mut trace, &mut events);
    }
    label(&trace)
}
