#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Track(pub u8);

const FIRST_PEER_TRACK: u8 = 8;
const LAST_PEER: u8 = 23;
const LAST_TRACK: u8 = 31;

impl Track {
    pub const IMAGE: Track = Track(0);
    pub const SIMULATION: Track = Track(1);
    pub const RENDER: Track = Track(2);
    pub const NETWORK: Track = Track(3);
    pub const ALL: u32 = u32::MAX;
    pub const PEERS: u32 = 0xFFFF_FF00;

    pub const fn peer(peer: u8) -> Track {
        let peer = if peer > LAST_PEER { LAST_PEER } else { peer };
        Track(FIRST_PEER_TRACK + peer)
    }

    pub const fn bit(self) -> u32 {
        let number = if self.0 > LAST_TRACK {
            LAST_TRACK
        } else {
            self.0
        };
        1 << number
    }

    pub fn label(self) -> String {
        match self.0 {
            0 => "Image".to_string(),
            1 => "Simulation".to_string(),
            2 => "Rendu".to_string(),
            3 => "Réseau".to_string(),
            FIRST_PEER_TRACK => "Hôte".to_string(),
            number @ FIRST_PEER_TRACK..=LAST_TRACK => format!("Pair {}", number - FIRST_PEER_TRACK),
            number => format!("Piste {number}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Span,
    Interval,
    Counter,
    Mark,
}

#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub name: Name,
    pub key: &'static str,
    pub track: Track,
    pub shape: Shape,
    pub unit: &'static str,
}

macro_rules! catalogue {
    ($($variant:ident, $key:literal, $track:ident, $shape:ident, $unit:literal;)*) => {
        #[repr(u16)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Name {
            $($variant,)*
        }

        pub const CATALOGUE: &[Entry] = &[$(Entry {
            name: Name::$variant,
            key: $key,
            track: Track::$track,
            shape: Shape::$shape,
            unit: $unit,
        },)*];
    };
}

catalogue! {
    Frame, "image", IMAGE, Span, "";
    Inputs, "image.entrees", IMAGE, Span, "";
    Sounds, "image.sons", IMAGE, Span, "";
    Ticks, "image.ticks", IMAGE, Span, "";
    Effects, "image.effets", IMAGE, Span, "";
    Camera, "image.camera", IMAGE, Span, "";
    Backdrop, "image.fond", IMAGE, Span, "";
    Present, "image.presentation", IMAGE, Span, "";
    ScreenWait, "image.attente", IMAGE, Span, "";
    TicksPerFrame, "image.ticks_joues", IMAGE, Counter, "ticks";
    Reaction, "image.reaction", IMAGE, Interval, "";
    Lag, "image.recul", IMAGE, Counter, "us";
    Tick, "simulation.tick", SIMULATION, Span, "";
    Bots, "simulation.bots", SIMULATION, Span, "";
    Forecast, "simulation.previsions", SIMULATION, Span, "";
    GameCopy, "simulation.copie", SIMULATION, Span, "";
    Units, "simulation.unites", SIMULATION, Span, "";
    Projectiles, "simulation.projectiles", SIMULATION, Span, "";
    World, "simulation.monde", SIMULATION, Span, "";
    Explosions, "simulation.explosions", SIMULATION, Span, "";
    Quadtree, "simulation.quadtree", SIMULATION, Span, "";
    Placement, "simulation.placement", SIMULATION, Span, "";
    Checksum, "simulation.controle", SIMULATION, Span, "";
    Save, "simulation.sauvegarde", SIMULATION, Span, "";
    Load, "simulation.chargement", SIMULATION, Span, "";
    Map, "simulation.carte", SIMULATION, Span, "";
    TickNumber, "simulation.numero", SIMULATION, Mark, "";
    ActiveChunks, "simulation.chunks", SIMULATION, Counter, "chunks";
    VisitedCells, "simulation.visitees", SIMULATION, Counter, "cellules";
    MovedCells, "simulation.deplacees", SIMULATION, Counter, "cellules";
    ReliefColumns, "simulation.colonnes", SIMULATION, Counter, "colonnes";
    ForecastTicks, "simulation.ticks_prevus", SIMULATION, Counter, "ticks";
    HashedCells, "simulation.lues", SIMULATION, Counter, "cellules";
    SavedBytes, "simulation.octets", SIMULATION, Counter, "octets";
    Terrain, "rendu.terrain", RENDER, Span, "";
    Skyline, "rendu.horizon", RENDER, Span, "";
    Colors, "rendu.couleurs", RENDER, Span, "";
    Texture, "rendu.texture", RENDER, Span, "";
    Scenery, "rendu.decor", RENDER, Span, "";
    WorldDraw, "rendu.monde", RENDER, Span, "";
    UnitsDraw, "rendu.unites", RENDER, Span, "";
    Hud, "rendu.interface", RENDER, Span, "";
    Text, "rendu.texte", RENDER, Span, "";
    Batches, "rendu.lots", RENDER, Span, "";
    DrawCommands, "rendu.appels", RENDER, Counter, "appels";
    DrawBatches, "rendu.draw_calls", RENDER, Counter, "draw calls";
    UploadedBytes, "rendu.octets", RENDER, Counter, "octets";
    SkylineColumns, "rendu.colonnes", RENDER, Counter, "colonnes";
    DirtyCells, "rendu.cellules", RENDER, Counter, "cellules";
    NetTurn, "reseau.tour", NETWORK, Span, "";
    Receive, "reseau.reception", NETWORK, Span, "";
    Decode, "reseau.decodage", NETWORK, Span, "";
    CatchUp, "reseau.rattrapage", NETWORK, Span, "";
    Send, "reseau.envoi", NETWORK, Span, "";
    SimulatedPeers, "reseau.simules", NETWORK, Span, "";
    Packets, "reseau.paquets", NETWORK, Counter, "paquets";
    Bytes, "reseau.octets", NETWORK, Counter, "octets";
    RoundTrip, "reseau.aller_retour", NETWORK, Counter, "ms";
    Behind, "reseau.retard", NETWORK, Counter, "ticks";
    Buffered, "reseau.tampon", NETWORK, Counter, "ticks";
    Stall, "reseau.blocage", NETWORK, Interval, "";
    Order, "reseau.commande", NETWORK, Interval, "";
    Trip, "reseau.trajet", NETWORK, Interval, "";
}

impl Name {
    pub fn index(self) -> u16 {
        self as u16
    }

    pub fn entry(self) -> &'static Entry {
        &CATALOGUE[usize::from(self.index())]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_sits_at_its_own_index_with_a_unique_ascii_key() {
        let mut keys = std::collections::HashSet::new();
        for (index, entry) in CATALOGUE.iter().enumerate() {
            assert_eq!(entry.name as usize, index);
            assert_eq!(usize::from(entry.name.index()), index);
            assert_eq!(entry.name.entry().key, entry.key);
            assert!(keys.insert(entry.key), "duplicate key {}", entry.key);
            assert!(
                entry
                    .key
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.'),
                "bad key {}",
                entry.key
            );
        }
    }

    #[test]
    fn peer_tracks_have_readable_labels() {
        assert_eq!(Track::peer(0).label(), "Hôte");
        assert_eq!(Track::peer(2).label(), "Pair 2");
        assert_eq!(Track::RENDER.label(), "Rendu");
        assert_eq!(Track(5).label(), "Piste 5");
    }

    #[test]
    fn the_peer_mask_covers_peer_tracks_only() {
        for peer in 0..=23 {
            assert_ne!(Track::PEERS & Track::peer(peer).bit(), 0);
        }
        for number in 0..8 {
            assert_eq!(Track::PEERS & Track(number).bit(), 0);
        }
    }
}
