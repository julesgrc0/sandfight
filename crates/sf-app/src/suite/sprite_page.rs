use crate::backdrop::HomeSprites;
use crate::battle_view::BattleView;
use crate::look::Look;
use crate::scenery_view::SceneryView;
use crate::skin_preview::SkinPreviews;
use crate::sprite_atlas::SpriteAtlas;
use crate::ui::{load_icons, load_samples};
use sf_assets::Catalog;
use sf_assets::look::Look as SpriteLook;
use sf_assets::skin::{Canopy, Headgear, Outfit, Skin, Visor};
use sf_game::Season;

const SPARE_ROWS: i32 = 128;
const PLAYERS: usize = 4;

const SPRING: Look = Look {
    season: Season::Printemps,
    holiday: None,
};

struct Page {
    atlas: SpriteAtlas,
    catalog: Catalog,
    battle: BattleView,
    scenery: [SceneryView; 2],
    home: HomeSprites,
    previews: SkinPreviews,
}

fn skins() -> Vec<Skin> {
    let mut skins = Vec::new();
    for headgear in Headgear::ALL {
        for visor in Visor::ALL {
            for outfit in Outfit::ALL {
                let color = Skin::default_for(skins.len() % PLAYERS).color;
                skins.push(Skin {
                    color,
                    headgear,
                    visor,
                    outfit,
                    canopy: Canopy::ALL[skins.len() % Canopy::ALL.len()],
                });
            }
        }
    }
    skins
}

impl Page {
    fn load() -> Page {
        let catalog = Catalog::load();
        let mut atlas = SpriteAtlas::without_window();
        load_icons(&mut atlas);
        load_samples(&mut atlas);
        let battle = BattleView::load(&mut atlas, catalog.clone());
        let scenery = [(); 2].map(|()| SceneryView::load(&mut atlas, catalog.clone()));
        let home = HomeSprites::default().load(&mut atlas, SPRING, &catalog);
        Page {
            atlas,
            catalog,
            battle,
            scenery,
            home,
            previews: SkinPreviews::new(),
        }
    }

    fn wear_everything(&mut self, seed: u64) {
        let skins = skins();
        for (index, look) in SpriteLook::ALL.into_iter().enumerate() {
            let first = index * PLAYERS + seed as usize;
            self.battle
                .set_skins(&mut self.atlas, &skins[first..first + PLAYERS]);
            self.battle.set_look(&mut self.atlas, look);
            for view in &mut self.scenery {
                view.set_seed(&mut self.atlas, seed + index as u64);
                view.set_look(&mut self.atlas, look, SPRING.water());
            }
            for skin in &skins {
                self.previews
                    .prepare(&mut self.atlas, Some(look), std::slice::from_ref(skin));
            }
        }
        self.battle.reload(&mut self.atlas, self.catalog.clone());
        for view in &mut self.scenery {
            view.reload(&mut self.atlas, self.catalog.clone());
        }
        self.home = self.home.load(&mut self.atlas, SPRING, &self.catalog);
    }
}

#[test]
fn every_look_and_skin_fits_and_reuses_its_room() {
    let mut page = Page::load();
    page.wear_everything(1);
    assert!(page.atlas.shelves().free_rows() >= SPARE_ROWS);
    let full = page.atlas.shelves().clone();
    for seed in 2..4 {
        page.wear_everything(seed);
        assert_eq!(page.atlas.shelves(), &full);
    }
}
