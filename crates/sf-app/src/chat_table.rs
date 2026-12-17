use crate::reactions::Emote;
use sf_assets::{ChatData, POOL_NAMES, chat_data};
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
}

impl ChatPool {
    pub const ALL: [ChatPool; 11] = [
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
    ];

    pub fn name(self) -> &'static str {
        POOL_NAMES[self as usize]
    }

    pub fn emote(self) -> Emote {
        match self {
            ChatPool::Hurt | ChatPool::Panic => Emote::Alert,
            ChatPool::Relief => Emote::Sweat,
            ChatPool::Miss | ChatPool::Friendly | ChatPool::Mourn => Emote::Sad,
            ChatPool::Mock => Emote::Laugh,
            ChatPool::Hit => Emote::Heart,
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
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoolLine {
    pub text: &'static str,
    pub weight: u8,
    pub cooldown: u8,
}

#[derive(Debug)]
pub struct ChatTable {
    data: ChatData,
    messages: Vec<QuickMessage>,
    texts: Vec<Vec<&'static str>>,
    lines: Vec<Vec<PoolLine>>,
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
        ChatTable {
            data: data.clone(),
            messages,
            texts,
            lines,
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

    pub fn pool_lines(&self, pool: ChatPool) -> &[PoolLine] {
        &self.lines[pool as usize]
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
