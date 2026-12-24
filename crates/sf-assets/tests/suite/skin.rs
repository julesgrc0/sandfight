use sf_assets::look::{Look, head_top, styled};
use sf_assets::skin::{HEAD_ROOM, Headgear, Outfit, Skin, Visor, compose, resolve_colors};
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
                    let original = skin(color, headgear, visor, outfit);
                    assert_eq!(Skin::from_code(original.to_code()), original);
                }
            }
        }
    }
}

#[test]
fn unknown_codes_fall_back_to_defaults() {
    let fallback = Skin::default_for(0);
    assert_eq!(Skin::from_code([200, 200, 200, 200]), fallback);
    let partial = Skin::from_code([3, 200, 2, 200]);
    assert_eq!(partial.color, Team::Yellow);
    assert_eq!(partial.headgear, fallback.headgear);
    assert_eq!(partial.visor, Visor::Or);
    assert_eq!(partial.outfit, fallback.outfit);
}

#[test]
fn default_skin_follows_the_seat() {
    for seat in 0..4 {
        let default = Skin::default_for(seat);
        assert_eq!(default.color, Team::ALL[seat]);
        assert_eq!(default.headgear, Headgear::Casque);
        assert_eq!(default.visor, Visor::Fumee);
        assert_eq!(default.outfit, Outfit::Sable);
    }
}

#[test]
fn labels_are_in_french() {
    assert_eq!(Headgear::HautDeForme.name_fr(), "Haut-de-forme");
    assert_eq!(Headgear::Beret.name_fr(), "Béret");
    assert_eq!(Headgear::Chantier.name_fr(), "Casque de chantier");
    assert_eq!(Visor::Fumee.name_fr(), "Fumée");
    assert_eq!(Outfit::Foret.name_fr(), "Forêt");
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
