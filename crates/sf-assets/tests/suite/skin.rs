use sf_assets::look::{Look, head_top, styled};
use sf_assets::skin::{
    Canopy, HEAD_ROOM, Headgear, Outfit, Skin, Visor, compose, compose_falling, resolve_colors,
};
use sf_assets::{Catalog, RgbaImage, SpriteId, Team};

fn unit_ids() -> Vec<SpriteId> {
    SpriteId::ALL
        .into_iter()
        .filter(|id| id.name().starts_with("unit_") && *id != SpriteId::UnitGrave)
        .collect()
}

fn shifted(image: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(image.width, image.height + HEAD_ROOM);
    out.blit(image, 0, HEAD_ROOM as i32);
    out
}

fn skin(color: Team, headgear: Headgear, visor: Visor, outfit: Outfit) -> Skin {
    Skin {
        color,
        headgear,
        visor,
        outfit,
        canopy: Canopy::Classique,
    }
}

fn default_skin() -> Skin {
    skin(Team::Blue, Headgear::Casque, Visor::Fumee, Outfit::Sable)
}

#[test]
fn every_unit_frame_has_a_head_top() {
    let catalog = Catalog::load();
    for id in unit_ids() {
        let sprite = catalog.sprite(id);
        for frame in 0..sprite.frames.len() {
            assert!(head_top(sprite, frame).is_some(), "{} {frame}", id.name());
        }
    }
}

#[test]
fn default_skin_matches_the_team_render() {
    let catalog = Catalog::load();
    for id in unit_ids() {
        for frame in 0..catalog.sprite(id).frames.len() {
            let expected = shifted(&catalog.render(id, frame, Team::Blue));
            assert_eq!(
                compose(&catalog, id, frame, &default_skin(), None),
                expected
            );
        }
    }
}

#[test]
fn default_skin_matches_the_styled_render() {
    let catalog = Catalog::load();
    for id in unit_ids() {
        for frame in 0..catalog.sprite(id).frames.len() {
            let expected = shifted(&styled(&catalog, id, frame, Team::Blue, Look::Hiver));
            assert_eq!(
                compose(&catalog, id, frame, &default_skin(), Some(Look::Hiver)),
                expected
            );
        }
    }
}

#[test]
fn outfits_recolor_only_the_body() {
    let catalog = Catalog::load();
    let base = compose(&catalog, SpriteId::UnitIdle, 0, &default_skin(), None);
    for outfit in Outfit::ALL {
        let worn = compose(
            &catalog,
            SpriteId::UnitIdle,
            0,
            &skin(Team::Blue, Headgear::Casque, Visor::Fumee, outfit),
            None,
        );
        let mut changed = 0;
        for y in 0..base.height {
            for x in 0..base.width {
                let before = base.get(x, y);
                let after = worn.get(x, y);
                if before != after {
                    changed += 1;
                    assert_eq!(before.a, 255);
                    assert_eq!(after.a, 255);
                }
            }
        }
        assert_eq!(changed == 0, outfit == Outfit::Sable, "{outfit:?}");
    }
}

#[test]
fn hats_sit_on_the_helmet() {
    let catalog = Catalog::load();
    for id in unit_ids() {
        for frame in 0..catalog.sprite(id).frames.len() {
            let top = head_top(catalog.sprite(id), frame).unwrap();
            let limit = HEAD_ROOM + top + 1;
            let bare = compose(&catalog, id, frame, &default_skin(), None);
            for headgear in Headgear::ALL {
                let hatted = compose(
                    &catalog,
                    id,
                    frame,
                    &skin(Team::Blue, headgear, Visor::Fumee, Outfit::Sable),
                    None,
                );
                assert_eq!(hatted.height, bare.height);
                for y in (limit + 1)..bare.height {
                    for x in 0..bare.width {
                        assert_eq!(hatted.get(x, y), bare.get(x, y), "{headgear:?}");
                    }
                }
                if headgear != Headgear::Casque {
                    assert_ne!(hatted, bare, "{headgear:?}");
                }
            }
        }
    }
}

#[test]
fn visors_change_only_the_visor() {
    let catalog = Catalog::load();
    let top = head_top(catalog.sprite(SpriteId::UnitIdle), 0).unwrap();
    let base = compose(&catalog, SpriteId::UnitIdle, 0, &default_skin(), None);
    for visor in Visor::ALL {
        let worn = compose(
            &catalog,
            SpriteId::UnitIdle,
            0,
            &skin(Team::Blue, Headgear::Casque, visor, Outfit::Sable),
            None,
        );
        for y in 0..base.height {
            for x in 0..base.width {
                let in_zone = (4..=6).contains(&x)
                    && (HEAD_ROOM + top + 1..=HEAD_ROOM + top + 3).contains(&y);
                if !in_zone {
                    assert_eq!(worn.get(x, y), base.get(x, y), "{visor:?} {x} {y}");
                }
            }
        }
        assert_eq!(worn == base, visor == Visor::Fumee, "{visor:?}");
    }
}

#[test]
fn grave_only_takes_color_and_look() {
    let catalog = Catalog::load();
    let wild = skin(Team::Blue, Headgear::Couronne, Visor::Or, Outfit::Acier);
    assert_eq!(
        compose(&catalog, SpriteId::UnitGrave, 0, &wild, None),
        shifted(&catalog.render(SpriteId::UnitGrave, 0, Team::Blue))
    );
}

#[test]
fn codes_round_trip() {
    for color in Team::ALL {
        for headgear in Headgear::ALL {
            for visor in Visor::ALL {
                for outfit in Outfit::ALL {
                    for canopy in Canopy::ALL {
                        let original = Skin {
                            canopy,
                            ..skin(color, headgear, visor, outfit)
                        };
                        assert_eq!(original.to_code().len(), 5);
                        assert_eq!(Skin::from_code(original.to_code()), original);
                    }
                }
            }
        }
    }
}

#[test]
fn unknown_codes_fall_back_to_defaults() {
    let fallback = Skin::default_for(0);
    assert_eq!(Skin::from_code([200; 5]), fallback);
    let partial = Skin::from_code([3, 200, 2, 200, 200]);
    assert_eq!(partial.color, Team::Yellow);
    assert_eq!(partial.headgear, fallback.headgear);
    assert_eq!(partial.visor, Visor::Or);
    assert_eq!(partial.outfit, fallback.outfit);
    assert_eq!(partial.canopy, Canopy::Classique);
}

#[test]
fn an_old_four_byte_code_keeps_its_choices() {
    let old = Skin::upgraded_code(&[3, 1, 2, 4]).unwrap();
    assert_eq!(old, [3, 1, 2, 4, 0]);
    let loaded = Skin::from_code(old);
    assert_eq!(loaded.color, Team::Yellow);
    assert_eq!(loaded.headgear, Headgear::Casquette);
    assert_eq!(loaded.visor, Visor::Or);
    assert_eq!(loaded.outfit, Outfit::Brique);
    assert_eq!(loaded.canopy, Canopy::Classique);
    assert_eq!(Skin::upgraded_code(&[3, 1, 2, 4, 5]), Some([3, 1, 2, 4, 5]));
    assert_eq!(Skin::upgraded_code(&[1, 2, 3]), None);
    assert_eq!(Skin::upgraded_code(&[1, 2, 3, 4, 5, 6]), None);
}

#[test]
fn a_falling_preview_hangs_under_its_canopy() {
    let catalog = Catalog::load();
    let worn = Skin {
        canopy: Canopy::Requin,
        ..default_skin()
    };
    let image = compose_falling(&catalog, 0, &worn, None);
    assert_eq!((image.width, image.height), (14, 18));
    let canopy = catalog.render(SpriteId::CanopyRequin, 0, Team::Blue);
    for y in 0..HEAD_ROOM {
        for x in 0..canopy.width {
            assert_eq!(image.get(x, y), canopy.get(x, y), "{x} {y}");
        }
    }
    let unit = compose(&catalog, SpriteId::UnitFall, 0, &worn, None);
    for x in 0..unit.width {
        assert_eq!(image.get(x + 3, 17), unit.get(x, unit.height - 1), "{x}");
    }
}

#[test]
fn default_skin_follows_the_seat() {
    for seat in 0..4 {
        let default = Skin::default_for(seat);
        assert_eq!(default.color, Team::ALL[seat]);
        assert_eq!(default.headgear, Headgear::Casque);
        assert_eq!(default.visor, Visor::Fumee);
        assert_eq!(default.outfit, Outfit::Sable);
        assert_eq!(default.canopy, Canopy::Classique);
    }
}

#[test]
fn labels_are_in_french() {
    assert_eq!(Headgear::HautDeForme.name_fr(), "Haut-de-forme");
    assert_eq!(Headgear::Beret.name_fr(), "Béret");
    assert_eq!(Headgear::Chantier.name_fr(), "Casque de chantier");
    assert_eq!(Visor::Fumee.name_fr(), "Fumée");
    assert_eq!(Outfit::Foret.name_fr(), "Forêt");
    let canopies: Vec<&str> = Canopy::ALL.into_iter().map(Canopy::name_fr).collect();
    assert_eq!(
        canopies,
        [
            "Classique",
            "Équipe",
            "Rayures",
            "Damier",
            "Étoile",
            "Requin",
            "Arc-en-ciel",
            "Fantôme"
        ]
    );
}

#[test]
fn duplicate_colors_get_the_first_free_one() {
    let resolved = resolve_colors(&[Team::Red, Team::Red, Team::Blue, Team::Red]);
    assert_eq!(resolved, [Team::Red, Team::Blue, Team::Green, Team::Yellow]);
}

#[test]
fn distinct_colors_are_kept() {
    let wanted = [Team::Pink, Team::Cyan, Team::Red];
    assert_eq!(resolve_colors(&wanted), wanted);
}
