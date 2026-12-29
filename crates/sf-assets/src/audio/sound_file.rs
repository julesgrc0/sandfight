use super::decimal::parse_decimal;
use super::presets::Sfx;
use super::synth::{PARAM_FIELDS, SynthParams, Wave};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SoundFileError {
    #[error("ligne {line} : son inconnu \"{name}\"")]
    UnknownSound { line: usize, name: String },
    #[error("ligne {line} : champ inconnu \"{name}\"")]
    UnknownField { line: usize, name: String },
    #[error("ligne {line} : valeur invalide pour \"{field}\"")]
    InvalidValue { line: usize, field: String },
    #[error("ligne {line} : champ hors d'un bloc sound")]
    FieldOutsideSound { line: usize },
    #[error("ligne {line} : ligne mal formée")]
    Malformed { line: usize },
    #[error("son en double : {name}")]
    DuplicateSound { name: String },
    #[error("son manquant : {name}")]
    MissingSound { name: String },
}

const SOUND_KEYWORD: &str = "sound";
const WAVE_FIELD: &str = "wave";
const SEED_FIELD: &str = "seed";

pub fn parse_sounds(text: &str) -> Result<Vec<(Sfx, SynthParams)>, SoundFileError> {
    let mut found: Vec<Option<SynthParams>> = vec![None; Sfx::ALL.len()];
    let mut current: Option<(usize, SynthParams)> = None;
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let (Some(key), Some(value), None) = (parts.next(), parts.next(), parts.next()) else {
            return Err(SoundFileError::Malformed { line });
        };
        if key == SOUND_KEYWORD {
            store(&mut found, current.take())?;
            let sfx = Sfx::from_name(value).ok_or_else(|| SoundFileError::UnknownSound {
                line,
                name: value.to_string(),
            })?;
            current = Some((sfx_index(sfx), SynthParams::default()));
            continue;
        }
        let Some((_, params)) = current.as_mut() else {
            return Err(SoundFileError::FieldOutsideSound { line });
        };
        read_field(params, key, value, line)?;
    }
    store(&mut found, current.take())?;
    Sfx::ALL
        .iter()
        .zip(found)
        .map(|(sfx, params)| {
            params
                .map(|params| (*sfx, params))
                .ok_or_else(|| SoundFileError::MissingSound {
                    name: sfx.name().to_string(),
                })
        })
        .collect()
}

fn sfx_index(sfx: Sfx) -> usize {
    Sfx::ALL
        .iter()
        .position(|candidate| *candidate == sfx)
        .unwrap_or(0)
}

fn store(
    found: &mut [Option<SynthParams>],
    block: Option<(usize, SynthParams)>,
) -> Result<(), SoundFileError> {
    let Some((index, params)) = block else {
        return Ok(());
    };
    if found[index].is_some() {
        return Err(SoundFileError::DuplicateSound {
            name: Sfx::ALL[index].name().to_string(),
        });
    }
    found[index] = Some(params);
    Ok(())
}

fn read_field(
    params: &mut SynthParams,
    key: &str,
    value: &str,
    line: usize,
) -> Result<(), SoundFileError> {
    let invalid = || SoundFileError::InvalidValue {
        line,
        field: key.to_string(),
    };
    if key == WAVE_FIELD {
        params.wave = Wave::from_name(value).ok_or_else(invalid)?;
    } else if key == SEED_FIELD {
        params.seed = value.parse().map_err(|_| invalid())?;
    } else if PARAM_FIELDS.iter().any(|field| field.name == key) {
        let number = parse_decimal(value).ok_or_else(invalid)?;
        if !number.is_finite() {
            return Err(invalid());
        }
        params.set_value(key, number);
    } else {
        return Err(SoundFileError::UnknownField {
            line,
            name: key.to_string(),
        });
    }
    Ok(())
}

pub fn write_sounds(table: &[(Sfx, SynthParams)]) -> String {
    let default = SynthParams::default();
    let mut out = String::new();
    for (position, (sfx, params)) in table.iter().enumerate() {
        if position > 0 {
            out.push('\n');
        }
        out.push_str(&format!("{SOUND_KEYWORD} {}\n", sfx.name()));
        if params.wave != default.wave {
            out.push_str(&format!("{WAVE_FIELD} {}\n", params.wave.name()));
        }
        for field in PARAM_FIELDS.iter() {
            let value = params.value(field.name).unwrap_or(0.0);
            if Some(value) != default.value(field.name) {
                out.push_str(&format!("{} {value}\n", field.name));
            }
        }
        if params.seed != default.seed {
            out.push_str(&format!("{SEED_FIELD} {}\n", params.seed));
        }
    }
    out
}
