use crate::{Event, Shape};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recording {
    pub info: Vec<(String, String)>,
    pub names: Vec<NameInfo>,
    pub tracks: Vec<(u8, String)>,
    pub events: Vec<Event>,
    pub dropped: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NameInfo {
    pub key: String,
    pub track: u8,
    pub shape: Shape,
    pub unit: String,
}

impl Recording {
    pub fn set(&mut self, key: &str, value: &str) {
        match self.info.iter_mut().find(|(known, _)| known == key) {
            Some((_, old)) => *old = value.to_string(),
            None => self.info.push((key.to_string(), value.to_string())),
        }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.info
            .iter()
            .find(|(known, _)| known == key)
            .map(|(_, value)| value.as_str())
    }

    pub fn index_of(&self, key: &str) -> Option<u16> {
        let index = self.names.iter().position(|name| name.key == key)?;
        u16::try_from(index).ok()
    }
}
