use sf_game::{BotLevel, CodeStep, Compare, Dial, Fact, Personality, WeaponKind};

pub const YES: &str = "oui";
pub const NO: &str = "non";
pub const OPEN_SOURCE: &str = "Ouvrir la source";

pub const MATCH_OVER: &str = "Partie terminée";
pub const STALE_BRAIN: [&str; 2] = ["Diagramme en erreur :", "dernier cerveau valide"];

pub fn trial_title(level: BotLevel, turn: u32) -> String {
    format!("Essai {level:?} : tour {turn}")
}

pub fn trial_player(player: u8, personality: Personality, step: CodeStep) -> String {
    format!(
        "Joueur {} : {}, {}",
        player + 1,
        personality_name(personality),
        code_name(step)
    )
}

pub fn follow_hint(level: BotLevel) -> String {
    format!("Onglet {level:?} pour suivre")
}

pub fn read_value(value: i32) -> String {
    format!("= {value}")
}

#[cfg(test)]
pub fn trial_longest_lines() -> Vec<String> {
    let mut lines = vec![
        trial_title(BotLevel::Faible, 999),
        follow_hint(BotLevel::Faible),
        MATCH_OVER.to_string(),
    ];
    lines.extend(STALE_BRAIN.map(str::to_string));
    for personality in Personality::ALL {
        lines.extend(
            CodeStep::ALL
                .into_iter()
                .map(|step| trial_player(3, personality, step)),
        );
    }
    lines
}

pub fn switch_name(on: bool) -> &'static str {
    if on { "Oui" } else { "Non" }
}

pub fn personality_name(personality: Personality) -> &'static str {
    match personality {
        Personality::Fonceur => "Fonceur",
        Personality::Prudent => "Prudent",
        Personality::Artilleur => "Artilleur",
        Personality::Farceur => "Farceur",
        Personality::Rancunier => "Rancunier",
    }
}

pub fn group_name(field: &str) -> &'static str {
    match field {
        "tick_budget" | "destinations" | "flood_destinations" | "sweeps" | "top" => "Recherche",
        "aim_noise" | "power_noise_percent" | "wind_known.0" | "wind_known.1" => "Précision",
        "long_walks"
        | "drives"
        | "height_sense"
        | "simple_retreat"
        | "weighs_knockback"
        | "reranks_shots"
        | "expects_noise"
        | "digs_in_when_spotted"
        | "spreads_bouncing_aims" => "Capacités",
        "low_health_percent" | "engage_gap" | "danger_percent" | "whim_percent" | "patience"
        | "grudge_percent" | "cover" => "Tempérament",
        _ if field.starts_with("forbidden.") => "Armes interdites",
        _ if field.starts_with("tastes.") => "Goûts",
        _ => "Jugement",
    }
}

pub fn code_name(step: CodeStep) -> &'static str {
    match step {
        CodeStep::Assess => "Évaluer",
        CodeStep::Vehicles => "Engins",
        CodeStep::Plan => "Planifier",
        CodeStep::Choose => "Choisir",
        CodeStep::Move => "Se déplacer",
        CodeStep::Aim => "Viser",
        CodeStep::Check => "Vérifier",
        CodeStep::Forecast => "Prévoir",
        CodeStep::Fire => "Tirer",
        CodeStep::Retreat => "Se replier",
        CodeStep::EndTurn => "Finir le tour",
    }
}

pub fn code_role(step: CodeStep) -> &'static str {
    match step {
        CodeStep::Assess => "Regarde la partie au début du tour.",
        CodeStep::Vehicles => "Regarde si un engin peut servir.",
        CodeStep::Plan => "Simule les tirs et les trajets possibles.",
        CodeStep::Choose => "Garde le meilleur plan trouvé.",
        CodeStep::Move => "Marche ou saute vers la destination.",
        CodeStep::Aim => "Règle l'angle et la puissance du tir.",
        CodeStep::Check => "Vérifie que le tir ne blesse pas son camp.",
        CodeStep::Forecast => "Simule le tir avant de le lancer.",
        CodeStep::Fire => "Lance l'arme choisie.",
        CodeStep::Retreat => "S'éloigne après le tir.",
        CodeStep::EndTurn => "Termine le tour.",
    }
}

fn weapon_name(weapon: WeaponKind) -> &'static str {
    weapon.spec().name_fr
}

pub fn fact_name(fact: Fact) -> String {
    let plain = match fact {
        Fact::OwnHealthPercent => "Vie",
        Fact::UnitsLeft => "Unités restantes",
        Fact::EnemyCount => "Nombre d'ennemis",
        Fact::NearestEnemy => "Ennemi le plus proche",
        Fact::NearestCrate => "Caisse la plus proche",
        Fact::Danger => "Danger",
        Fact::Flood => "Montée de la lave",
        Fact::FruitlessTurns => "Tours sans effet",
        Fact::HealthLead => "Avance de vie",
        Fact::BestScore => "Meilleur tir",
        Fact::KillAvailable => "Élimination possible",
        Fact::Ammo(weapon) => weapon_name(weapon),
    };
    plain.to_string()
}

pub fn compare_name(compare: Compare) -> &'static str {
    match compare {
        Compare::Below => "Sous",
        Compare::AtLeast => "Au moins",
    }
}

pub fn value_step(fact: Fact) -> i32 {
    match fact {
        Fact::OwnHealthPercent | Fact::BestScore => 5,
        Fact::NearestEnemy | Fact::NearestCrate | Fact::Flood | Fact::HealthLead => 10,
        Fact::Danger => 5,
        Fact::UnitsLeft
        | Fact::EnemyCount
        | Fact::FruitlessTurns
        | Fact::Ammo(_)
        | Fact::KillAvailable => 1,
    }
}

fn threshold(subject: &str, compare: Compare, value: i32, unit: &str) -> String {
    match compare {
        Compare::Below => format!("{subject} sous {value}{unit}"),
        Compare::AtLeast => format!("{subject} à {value}{unit} ou plus"),
    }
}

fn count(compare: Compare, value: i32, noun: &str) -> String {
    let plural = if value > 1 { "s" } else { "" };
    match compare {
        Compare::Below => format!("Moins de {value} {noun}{plural}"),
        Compare::AtLeast => format!("{value} {noun}{plural} ou plus"),
    }
}

fn distance(subject: &str, compare: Compare, value: i32) -> String {
    match compare {
        Compare::Below => format!("{subject} à moins de {value} cases"),
        Compare::AtLeast => format!("{subject} à {value} cases ou plus"),
    }
}

fn amount(subject: &str, compare: Compare, value: i32) -> String {
    match compare {
        Compare::Below => format!("{subject} sous {value}"),
        Compare::AtLeast => format!("{subject} de {value} ou plus"),
    }
}

pub fn sentence(fact: Fact, compare: Compare, value: i32) -> String {
    match fact {
        Fact::OwnHealthPercent => threshold("Vie", compare, value, " %"),
        Fact::UnitsLeft => count(compare, value, "unité"),
        Fact::EnemyCount => count(compare, value, "ennemi"),
        Fact::NearestEnemy => distance("Ennemi", compare, value),
        Fact::NearestCrate => distance("Caisse", compare, value),
        Fact::Danger => amount("Danger", compare, value),
        Fact::Flood => amount("Montée de lave", compare, value),
        Fact::FruitlessTurns => match compare {
            Compare::Below => format!("Moins de {value} tours sans effet"),
            Compare::AtLeast => format!("{value} tours sans effet ou plus"),
        },
        Fact::HealthLead => amount("Avance de vie", compare, value),
        Fact::BestScore => threshold("Meilleur tir", compare, value, " points"),
        Fact::KillAvailable => match (compare, value) {
            (Compare::AtLeast, 1) => "Élimination possible".to_string(),
            (Compare::Below, 1) => "Aucune élimination possible".to_string(),
            _ => amount("Élimination", compare, value),
        },
        Fact::Ammo(weapon) => {
            let name = weapon_name(weapon);
            match compare {
                Compare::Below => format!("{name} : moins de {value} munitions"),
                Compare::AtLeast => format!("{name} : {value} munitions ou plus"),
            }
        }
    }
}

pub fn dial_name(dial: Dial) -> String {
    let plain = match dial {
        Dial::Danger => "Craindre le danger",
        Dial::Engage => "Aller au contact",
        Dial::Crates => "Chercher les caisses",
        Dial::Cover => "Se mettre à l'abri",
        Dial::Whim => "Fantaisie",
        Dial::Attack => "Attaquer",
        Dial::Collect => "Ramasser",
        Dial::Reposition => "Se replacer",
        Dial::Retreat => "Se replier",
        Dial::Weapon(weapon) => return format!("Arme {}", weapon_name(weapon)),
    };
    plain.to_string()
}

pub fn adjust_sentence(dial: Dial, percent: i32) -> String {
    format!("{} {percent} %", dial_name(dial))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_block_has_a_french_text() {
        for step in CodeStep::ALL {
            assert!(!code_name(step).is_empty());
            assert!(code_role(step).ends_with('.'));
        }
        for fact in Fact::all() {
            assert!(!fact_name(fact).is_empty());
            assert!(value_step(fact) > 0);
            for compare in [Compare::Below, Compare::AtLeast] {
                assert!(!sentence(fact, compare, 30).is_empty());
            }
        }
        for dial in Dial::all() {
            assert!(!dial_name(dial).is_empty());
        }
        for compare in [Compare::Below, Compare::AtLeast] {
            assert!(!compare_name(compare).is_empty());
        }
        let names: std::collections::BTreeSet<String> =
            Fact::all().into_iter().map(fact_name).collect();
        assert_eq!(names.len(), Fact::all().len());
        let names: std::collections::BTreeSet<String> =
            Dial::all().into_iter().map(dial_name).collect();
        assert_eq!(names.len(), Dial::all().len());
    }

    #[test]
    fn tests_read_as_sentences() {
        assert_eq!(
            sentence(Fact::OwnHealthPercent, Compare::Below, 30),
            "Vie sous 30 %"
        );
        assert_eq!(
            sentence(Fact::NearestEnemy, Compare::AtLeast, 80),
            "Ennemi à 80 cases ou plus"
        );
        assert_eq!(
            sentence(Fact::KillAvailable, Compare::AtLeast, 1),
            "Élimination possible"
        );
        assert_eq!(
            sentence(Fact::KillAvailable, Compare::Below, 1),
            "Aucune élimination possible"
        );
        assert_eq!(adjust_sentence(Dial::Attack, 150), "Attaquer 150 %");
    }
}
