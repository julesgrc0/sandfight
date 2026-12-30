use crate::reactions::Emote;
use sf_assets::{ChatData, POOL_NAMES, Team, chat_data};
use sf_lang::tr;
use std::sync::{OnceLock, RwLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuickMessage {
    pub id: &'static str,
    pub text: &'static str,
    pub emote: Emote,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatPool {
    Hurt,
    Relief,
    Miss,
    Mock,
    Hit,
    Friendly,
    Mourn,
    Panic,
    Drown,
    Hot,
    Cold,
    Kill,
    Vow,
    Betrayed,
    SelfHit,
    Wary,
}

impl ChatPool {
    pub const ALL: [ChatPool; 16] = [
        ChatPool::Hurt,
        ChatPool::Relief,
        ChatPool::Miss,
        ChatPool::Mock,
        ChatPool::Hit,
        ChatPool::Friendly,
        ChatPool::Mourn,
        ChatPool::Panic,
        ChatPool::Drown,
        ChatPool::Hot,
        ChatPool::Cold,
        ChatPool::Kill,
        ChatPool::Vow,
        ChatPool::Betrayed,
        ChatPool::SelfHit,
        ChatPool::Wary,
    ];

    pub fn name(self) -> &'static str {
        POOL_NAMES[self as usize]
    }

    pub fn emote(self) -> Emote {
        match self {
            ChatPool::Hurt | ChatPool::Panic | ChatPool::Vow | ChatPool::Wary => Emote::Alert,
            ChatPool::Relief => Emote::Sweat,
            ChatPool::Miss
            | ChatPool::Friendly
            | ChatPool::Mourn
            | ChatPool::Betrayed
            | ChatPool::SelfHit => Emote::Sad,
            ChatPool::Mock => Emote::Laugh,
            ChatPool::Hit | ChatPool::Kill => Emote::Heart,
            ChatPool::Drown => Emote::Bubbles,
            ChatPool::Hot => Emote::Hot,
            ChatPool::Cold => Emote::Cold,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ChatPool::Hurt => "Blessé",
            ChatPool::Relief => "Soulagé",
            ChatPool::Miss => "Tir raté",
            ChatPool::Mock => "Moquerie",
            ChatPool::Hit => "Tir réussi",
            ChatPool::Friendly => "Tir ami",
            ChatPool::Mourn => "Deuil",
            ChatPool::Panic => "Panique",
            ChatPool::Drown => "Noyade",
            ChatPool::Hot => "Chaud",
            ChatPool::Cold => "Froid",
            ChatPool::Kill => "Élimination",
            ChatPool::Vow => "Vengeance",
            ChatPool::Betrayed => "Trahison",
            ChatPool::SelfHit => "Maladresse",
            ChatPool::Wary => "Méfiance",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoolLine {
    pub text: &'static str,
    pub weight: u8,
    pub cooldown: u8,
}

pub const RIVAL: &str = "{rival}";

#[derive(Debug)]
struct Addressed {
    line: &'static str,
    by_team: [&'static str; Team::ALL.len()],
}

#[derive(Debug)]
pub struct ChatTable {
    data: ChatData,
    messages: Vec<QuickMessage>,
    texts: Vec<Vec<&'static str>>,
    lines: Vec<Vec<PoolLine>>,
    addressed: Vec<Addressed>,
}

fn leak(text: &str) -> &'static str {
    Box::leak(text.to_string().into_boxed_str())
}

impl ChatTable {
    pub fn build(data: &ChatData) -> ChatTable {
        let messages = data
            .quick
            .iter()
            .filter_map(|entry| {
                Some(QuickMessage {
                    id: leak(&entry.id),
                    text: leak(&entry.text),
                    emote: Emote::from_name(&entry.emote)?,
                })
            })
            .collect();
        let lines: Vec<Vec<PoolLine>> = POOL_NAMES
            .iter()
            .map(|name| {
                data.pool(name)
                    .map(|pool| {
                        pool.lines
                            .iter()
                            .map(|line| PoolLine {
                                text: leak(&line.text),
                                weight: line.weight,
                                cooldown: line.cooldown,
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            })
            .collect();
        let texts = lines
            .iter()
            .map(|pool| pool.iter().map(|line| line.text).collect())
            .collect();
        let addressed = lines
            .iter()
            .flatten()
            .filter(|line| line.text.contains(RIVAL))
            .map(|line| Addressed {
                line: line.text,
                by_team: Team::ALL.map(|team| leak(&line.text.replace(RIVAL, team.name()))),
            })
            .collect();
        ChatTable {
            data: data.clone(),
            messages,
            texts,
            lines,
            addressed,
        }
    }

    pub fn data(&self) -> &ChatData {
        &self.data
    }

    pub fn messages(&self) -> &[QuickMessage] {
        &self.messages
    }

    pub fn message(&self, index: usize) -> Option<QuickMessage> {
        self.messages.get(index).copied()
    }

    pub fn message_for_text(&self, text: &str) -> Option<QuickMessage> {
        self.messages
            .iter()
            .find(|message| message.text == text)
            .copied()
    }

    pub fn texts(&self, pool: ChatPool) -> &[&'static str] {
        &self.texts[pool as usize]
    }

    pub fn addressed(&self, line: &'static str, team: Team) -> &'static str {
        self.addressed
            .iter()
            .find(|entry| entry.line == line)
            .map_or(line, |entry| entry.by_team[team.index()])
    }

    pub fn shown(&self, line: &str) -> String {
        self.addressed
            .iter()
            .find_map(|entry| {
                let index = entry.by_team.iter().position(|spoken| *spoken == line)?;
                let rival = tr(Team::ALL[index].name());
                Some(tr(entry.line).replace(RIVAL, rival))
            })
            .unwrap_or_else(|| tr(line).to_string())
    }

    pub fn line(&self, text: &str) -> Option<PoolLine> {
        self.lines
            .iter()
            .flatten()
            .find(|line| line.text == text)
            .copied()
    }
}

fn slot() -> &'static RwLock<&'static ChatTable> {
    static SLOT: OnceLock<RwLock<&'static ChatTable>> = OnceLock::new();
    SLOT.get_or_init(|| RwLock::new(Box::leak(Box::new(ChatTable::build(chat_data())))))
}

pub fn table() -> &'static ChatTable {
    match slot().read() {
        Ok(guard) => *guard,
        Err(poisoned) => *poisoned.into_inner(),
    }
}

pub fn current_data() -> ChatData {
    table().data().clone()
}

pub fn reload(data: &ChatData) {
    let fresh: &'static ChatTable = Box::leak(Box::new(ChatTable::build(data)));
    match slot().write() {
        Ok(mut guard) => *guard = fresh,
        Err(poisoned) => *poisoned.into_inner() = fresh,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_assets::{Team, valid_text};

    #[test]
    fn addressed_lines_stay_valid_for_every_colour() {
        let table = table();
        let mut templates = 0;
        for pool in ChatPool::ALL {
            for line in table.texts(pool) {
                for team in Team::ALL {
                    let spoken = table.addressed(line, team);
                    assert!(valid_text(spoken), "{spoken}");
                    assert!(!spoken.contains("{rival}"), "{spoken}");
                    if line.contains("{rival}") {
                        assert!(spoken.contains(team.name()), "{spoken}");
                    } else {
                        assert_eq!(spoken, *line);
                    }
                }
                templates += usize::from(line.contains("{rival}"));
            }
        }
        assert!(templates >= 6);
    }
}
