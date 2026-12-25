use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use super::objects::{Node, To, Unit, hash_of};

const ROUNDS: usize = 4;
const UNSEEN: u32 = u32::MAX;
const HIDDEN_POSITION: u8 = 0xA5;

pub struct Graph<'a> {
    units: &'a [&'a Unit],
    first: Vec<u32>,
    homes: HashMap<u64, Vec<u32>>,
    nodes: Vec<(usize, &'a Node)>,
}

pub struct Solved {
    hashes: Vec<u64>,
    touches: Vec<u16>,
}

struct Walk {
    order: Vec<u32>,
    low: Vec<u32>,
    waiting: Vec<bool>,
    component: Vec<u32>,
    stack: Vec<u32>,
    counter: u32,
    components: u32,
}

impl Walk {
    fn new(size: usize) -> Walk {
        Walk {
            order: vec![UNSEEN; size],
            low: vec![0; size],
            waiting: vec![false; size],
            component: vec![UNSEEN; size],
            stack: Vec::new(),
            counter: 0,
            components: 0,
        }
    }

    fn enter(&mut self, node: u32) {
        let at = node as usize;
        self.order[at] = self.counter;
        self.low[at] = self.counter;
        self.counter += 1;
        self.stack.push(node);
        self.waiting[at] = true;
    }

    fn take_component(&mut self, root: u32) -> Vec<u32> {
        let from = self
            .stack
            .iter()
            .rposition(|&other| other == root)
            .expect("la racine est sur la pile");
        let members = self.stack.split_off(from);
        for &member in &members {
            self.waiting[member as usize] = false;
            self.component[member as usize] = self.components;
        }
        members
    }
}

impl<'a> Graph<'a> {
    pub fn new(units: &'a [&'a Unit]) -> Graph<'a> {
        let mut first = Vec::with_capacity(units.len());
        let mut homes: HashMap<u64, Vec<u32>> = HashMap::new();
        let mut nodes = Vec::new();
        for (number, unit) in units.iter().enumerate() {
            let start = nodes.len() as u32;
            first.push(start);
            for &(name, node) in &unit.definitions {
                homes.entry(name).or_default().push(start + node);
            }
            nodes.extend(unit.nodes.iter().map(|node| (number, node)));
        }
        Graph {
            units,
            first,
            homes,
            nodes,
        }
    }

    fn index(&self, unit: usize, node: u32) -> u32 {
        self.first[unit] + node
    }

    fn homes(&self, name: u64) -> &[u32] {
        self.homes.get(&name).map_or(&[], Vec::as_slice)
    }

    fn targets(&self, member: u32) -> impl Iterator<Item = u32> {
        let (unit, node) = self.nodes[member as usize];
        node.links.iter().flat_map(move |link| {
            let (here, named) = match link.to {
                To::Here(to) => (Some(self.index(unit, to)), &[][..]),
                To::Named { name, .. } => (None, self.homes(name)),
                To::Text(_) | To::Nothing => (None, &[][..]),
            };
            here.into_iter().chain(named.iter().copied())
        })
    }

    pub fn starters(&self, solved: &Solved) -> Vec<u64> {
        let mut found: Vec<u64> = self
            .units
            .iter()
            .enumerate()
            .flat_map(|(unit, content)| {
                content
                    .starters
                    .iter()
                    .map(move |&node| solved.hashes[self.index(unit, node) as usize])
            })
            .collect();
        found.sort_unstable();
        found.dedup();
        found
    }

    pub fn solve(&self) -> Solved {
        let size = self.nodes.len();
        let mut edges = Vec::with_capacity(size);
        let mut targets = Vec::new();
        for member in 0..size as u32 {
            let start = targets.len();
            targets.extend(self.targets(member));
            edges.push((start, targets.len()));
        }
        let mut solved = Solved {
            hashes: vec![0; size],
            touches: vec![0; size],
        };
        let mut walk = Walk::new(size);
        let mut calls: Vec<(u32, usize)> = Vec::new();
        for root in 0..size as u32 {
            if walk.order[root as usize] != UNSEEN {
                continue;
            }
            walk.enter(root);
            calls.push((root, edges[root as usize].0));
            while let Some(&mut (node, ref mut next)) = calls.last_mut() {
                let at = node as usize;
                if *next < edges[at].1 {
                    let to = targets[*next];
                    *next += 1;
                    let target = to as usize;
                    if walk.order[target] == UNSEEN {
                        walk.enter(to);
                        calls.push((to, edges[target].0));
                    } else if walk.waiting[target] {
                        walk.low[at] = walk.low[at].min(walk.order[target]);
                    }
                    continue;
                }
                calls.pop();
                if let Some(&(parent, _)) = calls.last() {
                    let parent = parent as usize;
                    walk.low[parent] = walk.low[parent].min(walk.low[at]);
                }
                if walk.low[at] == walk.order[at] {
                    let members = walk.take_component(node);
                    self.close(&members, &walk, &mut solved);
                    walk.components += 1;
                }
            }
        }
        solved
    }

    fn close(&self, members: &[u32], walk: &Walk, solved: &mut Solved) {
        let own = walk.components;
        let inside = |to: u32| walk.component[to as usize] == own;
        let mut looped = members.len() > 1;
        let mut touches = 0;
        for &member in members {
            for to in self.targets(member) {
                if inside(to) {
                    looped = true;
                } else {
                    touches |= solved.touches[to as usize];
                }
            }
            for link in &self.nodes[member as usize].1.links {
                if let To::Named {
                    name,
                    touches: outside,
                } = link.to
                    && self.homes(name).is_empty()
                {
                    touches |= outside;
                }
            }
        }
        if let [member] = *members
            && !looped
        {
            let of = |to: u32| solved.hashes[to as usize];
            solved.hashes[member as usize] = self.label(member, looped, of);
            solved.touches[member as usize] = touches;
            return;
        }
        let mut labels: HashMap<u32, u64> = members
            .iter()
            .map(|&member| (member, self.nodes[member as usize].1.name.unwrap_or(0)))
            .collect();
        for _ in 0..ROUNDS {
            labels = members
                .iter()
                .map(|&member| {
                    let of = |to: u32| {
                        if inside(to) {
                            labels[&to]
                        } else {
                            solved.hashes[to as usize]
                        }
                    };
                    (member, self.label(member, true, of))
                })
                .collect();
        }
        let mut all: Vec<u64> = labels.values().copied().collect();
        all.sort_unstable();
        let whole = hash_of(all);
        for &member in members {
            solved.hashes[member as usize] = hash_of((labels[&member], whole));
            solved.touches[member as usize] = touches;
        }
    }

    fn label(&self, member: u32, looped: bool, of: impl Fn(u32) -> u64) -> u64 {
        let (unit, node) = self.nodes[member as usize];
        let mut hasher = DefaultHasher::new();
        if looped {
            node.name.hash(&mut hasher);
        }
        node.base.hash(&mut hasher);
        for link in &node.links {
            (link.place, link.kind, link.addend).hash(&mut hasher);
            match link.to {
                To::Here(to) => of(self.index(unit, to)).hash(&mut hasher),
                To::Text(text) => text.hash(&mut hasher),
                To::Nothing => 0u8.hash(&mut hasher),
                To::Named { name, .. } => {
                    let homes = self.homes(name);
                    if homes.is_empty() {
                        name.hash(&mut hasher);
                    } else {
                        let mut all: Vec<u64> = homes.iter().map(|&to| of(to)).collect();
                        all.sort_unstable();
                        all.dedup();
                        all.hash(&mut hasher);
                    }
                }
            }
        }
        hasher.finish()
    }

    pub fn descriptor(
        &self,
        solved: &Solved,
        unit: usize,
        node: u32,
        positions: [u64; 4],
    ) -> Option<(u64, u16)> {
        let own = &self.units[unit].nodes[node as usize];
        let descriptor = own.descriptor.as_ref()?;
        let mut bytes = descriptor.bytes.clone();
        let mut seen = Vec::new();
        for (number, word) in bytes.as_chunks_mut::<8>().0.iter_mut().enumerate() {
            let value = u64::from_le_bytes(*word);
            let place = number as u64 * 8;
            if positions.contains(&value) && !own.links.iter().any(|link| link.place == place) {
                seen.push(value);
                word.fill(HIDDEN_POSITION);
            }
        }
        if !positions.iter().all(|position| seen.contains(position)) {
            return None;
        }
        let mut hasher = DefaultHasher::new();
        (descriptor.seed, bytes).hash(&mut hasher);
        let mut touches = 0;
        for link in &own.links {
            (link.place, link.kind, link.addend).hash(&mut hasher);
            match link.to {
                To::Here(to) => {
                    let to = self.index(unit, to) as usize;
                    solved.hashes[to].hash(&mut hasher);
                    touches |= solved.touches[to];
                }
                To::Text(text) => text.hash(&mut hasher),
                To::Nothing => 0u8.hash(&mut hasher),
                To::Named {
                    name,
                    touches: outside,
                } => {
                    let homes = self.homes(name);
                    if homes.is_empty() {
                        name.hash(&mut hasher);
                        touches |= outside;
                    }
                    for &to in homes {
                        solved.hashes[to as usize].hash(&mut hasher);
                        touches |= solved.touches[to as usize];
                    }
                }
            }
        }
        Some((hasher.finish(), touches))
    }
}
