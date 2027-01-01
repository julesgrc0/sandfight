use crate::bindings::{Action, Bindings};
use crate::chat_table::{QuickMessage, table};
use crate::hud::{HudLayout, weapon_card_top};
use crate::input::{FrameInput, Key};
use crate::layout::{PAD, ROW, Rect};
use crate::nav::Dir;
use crate::reactions_view::{BubbleSpec, FADE_SECONDS};
use crate::setup::Seat;
use sf_game::Unit;
use sf_lang::{fill, tr};
use sf_session::sanitize_chat;

pub const COOLDOWN_SECONDS: f32 = 2.0;
pub const BUBBLE_SECONDS: f32 = 3.0;
pub const FEED_SECONDS: f32 = 4.0;
pub const FEED_LINES: usize = 3;
const COARSE_ROW: i32 = 22;
const NUMBER_KEYS: [Key; 8] = [
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
    Key::Num7,
    Key::Num8,
];

impl QuickMessage {
    pub fn from_text(text: &str) -> Option<QuickMessage> {
        table().message_for_text(&sanitize_chat(text))
    }
}

pub fn message_count() -> usize {
    table().messages().len()
}

pub fn message_at(index: usize) -> Option<QuickMessage> {
    table().message(index)
}

pub fn row_text(index: usize) -> String {
    format!(
        "{} {}",
        index + 1,
        message_at(index).map_or("", |message| tr(message.text))
    )
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChatMenuLayout {
    pub panel: Rect,
    pub rows: Vec<Rect>,
}

impl ChatMenuLayout {
    pub fn shifted(self, dx: i32, dy: i32) -> ChatMenuLayout {
        ChatMenuLayout {
            panel: self.panel.shifted(dx, dy),
            rows: self
                .rows
                .into_iter()
                .map(|row| row.shifted(dx, dy))
                .collect(),
        }
    }
}

pub fn menu_layout(scale: i32, coarse: bool, hud: &HudLayout, label_width: i32) -> ChatMenuLayout {
    let pad = PAD * scale;
    let count = message_count().max(1) as i32;
    let wanted = if coarse {
        (ROW * scale).max(COARSE_ROW)
    } else {
        ROW * scale
    };
    let bottom = weapon_card_top(&hud.weapon_card, scale) - pad;
    let available = bottom - (hud.top_bar.h + pad) - (count + 1) * pad;
    let smallest = if coarse { COARSE_ROW } else { 1 };
    let row = wanted.min(available / count).max(smallest.min(wanted));
    let width = label_width + 4 * pad;
    let height = count * row + (count + 1) * pad;
    let panel = Rect {
        x: pad,
        y: (bottom - height).max(hud.top_bar.h + pad),
        w: width,
        h: height,
    };
    let rows = (0..count)
        .map(|index| Rect {
            x: panel.x + pad,
            y: panel.y + pad + index * (row + pad),
            w: panel.w - 2 * pad,
            h: row,
        })
        .collect();
    ChatMenuLayout { panel, rows }
}

pub struct MenuInput<'a> {
    pub frame: &'a FrameInput,
    pub bindings: &'a Bindings,
    pub step: Option<Dir>,
    pub escape: bool,
    pub rows: &'a [Rect],
}

#[derive(Clone, Copy, Debug)]
struct Post {
    player: u8,
    message: QuickMessage,
    born: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FeedLine {
    pub player: u8,
    pub text: String,
    pub alpha: f32,
}

#[derive(Clone, Debug, Default)]
pub struct QuickChat {
    open: bool,
    cursor: usize,
    clock: f32,
    posts: Vec<Post>,
    last_posted: Vec<(u8, f32)>,
}

fn pressed(input: &MenuInput, action: Action) -> bool {
    input.bindings.is_down(action, &input.frame.pressed)
        || input.frame.actions_pressed.contains(&action)
}

fn fade(age: f32, lifetime: f32) -> f32 {
    ((lifetime - age) / FADE_SECONDS).clamp(0.0, 1.0)
}

impl QuickChat {
    pub fn new() -> QuickChat {
        QuickChat::default()
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn cursor(&self) -> Option<usize> {
        self.open.then_some(self.cursor)
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub fn reset(&mut self) {
        *self = QuickChat::default();
    }

    pub fn advance(&mut self, seconds: f32) {
        self.clock += seconds;
        let clock = self.clock;
        self.posts.retain(|post| clock - post.born < FEED_SECONDS);
    }

    pub fn can_post(&self, player: u8) -> bool {
        self.last_posted
            .iter()
            .find(|(poster, _)| *poster == player)
            .is_none_or(|(_, at)| self.clock - at >= COOLDOWN_SECONDS)
    }

    pub fn post(&mut self, player: u8, message: QuickMessage) -> bool {
        if !self.can_post(player) {
            return false;
        }
        self.last_posted.retain(|(poster, _)| *poster != player);
        self.last_posted.push((player, self.clock));
        self.posts.retain(|post| post.player != player);
        self.posts.push(Post {
            player,
            message,
            born: self.clock,
        });
        true
    }

    pub fn post_index(&mut self, player: u8, index: usize) -> bool {
        message_at(index).is_some_and(|message| self.post(player, message))
    }

    pub fn update(&mut self, input: &MenuInput, available: bool) -> Option<QuickMessage> {
        if !available {
            self.open = false;
            return None;
        }
        let toggle = pressed(input, Action::QuickChat);
        if !self.open {
            if toggle {
                self.open = true;
                self.cursor = 0;
            }
            return None;
        }
        if toggle || input.escape || pressed(input, Action::WeaponMenu) {
            self.open = false;
            return None;
        }
        let picked = self.pick(input);
        if picked.is_some() {
            self.open = false;
        }
        picked
    }

    fn pick(&mut self, input: &MenuInput) -> Option<QuickMessage> {
        let frame = input.frame;
        if let Some(message) = NUMBER_KEYS
            .iter()
            .position(|key| frame.pressed.contains(key))
            .and_then(message_at)
        {
            return Some(message);
        }
        if frame.left_pressed {
            if let Some(index) = input.rows.iter().position(|row| row.contains(frame.mouse)) {
                return message_at(index);
            }
            self.open = false;
            return None;
        }
        let up = input.step == Some(Dir::Up) || pressed(input, Action::AimUp);
        let down = input.step == Some(Dir::Down) || pressed(input, Action::AimDown);
        let count = message_count().max(1);
        if up {
            self.cursor = (self.cursor + count - 1) % count;
        }
        if down {
            self.cursor = (self.cursor + 1) % count;
        }
        if pressed(input, Action::Fire) || pressed(input, Action::Jump) {
            return message_at(self.cursor);
        }
        None
    }

    pub fn bubbles(&self, units: &[Unit], active: Option<(u8, u8)>) -> Vec<BubbleSpec> {
        self.posts
            .iter()
            .filter_map(|post| {
                let age = self.clock - post.born;
                if age >= BUBBLE_SECONDS {
                    return None;
                }
                let living = |unit: &&Unit| unit.alive && unit.player == post.player;
                let current = active
                    .filter(|(player, _)| *player == post.player)
                    .and_then(|(_, id)| units.iter().find(|unit| unit.id == id))
                    .filter(|unit| unit.alive);
                let unit = current.or_else(|| units.iter().find(living))?;
                Some(BubbleSpec {
                    unit: unit.id,
                    emote: post.message.emote,
                    line: Some(post.message.text),
                    alpha: fade(age, BUBBLE_SECONDS),
                })
            })
            .collect()
    }

    pub fn feed(&self, units: &[Unit], name: impl Fn(u8) -> String) -> Vec<FeedLine> {
        let lines: Vec<FeedLine> = self
            .posts
            .iter()
            .filter(|post| {
                !units
                    .iter()
                    .any(|unit| unit.alive && unit.player == post.player)
            })
            .map(|post| FeedLine {
                player: post.player,
                text: fill(
                    tr("{0} : {1}"),
                    &[&name(post.player), &tr(post.message.text)],
                ),
                alpha: fade(self.clock - post.born, FEED_SECONDS),
            })
            .collect();
        let skipped = lines.len().saturating_sub(FEED_LINES);
        lines.into_iter().skip(skipped).collect()
    }
}

pub fn hotseat_sender(seats: &[Seat], active: Option<u8>, units: &[Unit]) -> Option<u8> {
    let human = |player: u8| seats.get(usize::from(player)) == Some(&Seat::Human);
    active.filter(|player| human(*player)).or_else(|| {
        (0..seats.len() as u8).find(|player| {
            human(*player)
                && units
                    .iter()
                    .any(|unit| unit.alive && unit.player == *player)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::hud_layout;
    use crate::layout::ui_scale;
    use crate::reactions::Emote;
    use crate::setup_layout::TEST_SCREENS;
    use sf_core::IVec2;
    use sf_game::Motion;

    fn squad() -> Vec<Unit> {
        [(0, 0), (1, 0), (2, 1), (3, 1), (4, 2)]
            .into_iter()
            .map(|(id, player)| {
                let mut unit = Unit::new(
                    id,
                    player,
                    IVec2 {
                        x: 20 * i32::from(id),
                        y: 60,
                    },
                    100,
                );
                unit.motion = Motion::Grounded;
                unit
            })
            .collect()
    }

    fn msg(id: &str) -> QuickMessage {
        table()
            .messages()
            .iter()
            .copied()
            .find(|message| message.id == id)
            .unwrap()
    }

    fn pressed_keys(keys: &[Key]) -> FrameInput {
        FrameInput {
            pressed: keys.to_vec(),
            down: keys.to_vec(),
            ..FrameInput::default()
        }
    }

    fn pressed_actions(actions: &[Action]) -> FrameInput {
        FrameInput {
            actions_pressed: actions.to_vec(),
            actions_down: actions.to_vec(),
            ..FrameInput::default()
        }
    }

    fn rows() -> Vec<Rect> {
        let hud = hud_layout((640, 360), 1);
        let label_width = 100;
        menu_layout(1, false, &hud, label_width).rows
    }

    fn feed(
        chat: &mut QuickChat,
        frame: &FrameInput,
        step: Option<Dir>,
        escape: bool,
    ) -> Option<QuickMessage> {
        let bindings = Bindings::default();
        let rows = rows();
        chat.update(
            &MenuInput {
                frame,
                bindings: &bindings,
                step,
                escape,
                rows: &rows,
            },
            true,
        )
    }

    fn opened() -> QuickChat {
        let mut chat = QuickChat::new();
        feed(&mut chat, &pressed_keys(&[Key::T]), None, false);
        assert!(chat.is_open());
        chat
    }

    #[test]
    fn the_message_menu_keeps_clear_of_the_weapon_card() {
        for (screen, coarse) in TEST_SCREENS {
            let scale = ui_scale(screen, coarse);
            let hud = hud_layout(screen, scale);
            let panel = menu_layout(scale, coarse, &hud, 100 * scale).panel;
            let card = weapon_card_top(&hud.weapon_card, scale);
            let room = card - 3 * scale - (hud.top_bar.y + hud.top_bar.h);
            if panel.h <= room {
                assert!(
                    panel.y + panel.h <= card - 3 * scale,
                    "{screen:?} {panel:?}"
                );
            }
        }
    }

    #[test]
    fn quick_message_texts_survive_sanitize_chat() {
        for message in table().messages().iter().copied() {
            assert_eq!(sanitize_chat(message.text), message.text);
            assert_eq!(QuickMessage::from_text(message.text), Some(message));
            assert!(
                message
                    .text
                    .chars()
                    .all(|ch| sf_assets::FONT_CHARS.contains(ch))
            );
        }
        assert_eq!(QuickMessage::from_text("  Bravo !\t"), Some(msg("bravo")));
        assert_eq!(message_count(), 8);
    }

    #[test]
    fn quick_chat_uses_the_compiled_table() {
        let compiled = sf_assets::chat_data();
        let messages = table().messages();
        assert_eq!(messages.len(), compiled.quick.len());
        for (message, entry) in messages.iter().zip(&compiled.quick) {
            assert_eq!(message.id, entry.id);
            assert_eq!(message.text, entry.text);
            assert_eq!(message.emote, Emote::from_name(&entry.emote).unwrap());
        }
        assert!(message_count() <= sf_assets::MAX_QUICK_MESSAGES);
        assert_eq!(row_text(0), format!("1 {}", messages[0].text));
    }

    #[test]
    fn remote_out_of_range_message_index_is_ignored() {
        let mut chat = QuickChat::new();
        assert!(!chat.post_index(0, message_count()));
        assert!(!chat.post_index(0, usize::MAX));
        assert!(!chat.post_index(0, 255));
        assert!(chat.bubbles(&squad(), None).is_empty());
        assert!(chat.post_index(0, message_count() - 1));
        assert_eq!(chat.bubbles(&squad(), None).len(), 1);
    }

    #[test]
    fn unknown_chat_text_is_ignored() {
        assert_eq!(QuickMessage::from_text("Salut"), None);
        assert_eq!(QuickMessage::from_text(""), None);
        assert_eq!(QuickMessage::from_text("bravo !"), None);
    }

    #[test]
    fn the_quick_chat_menu_opens_and_closes() {
        let mut chat = QuickChat::new();
        assert!(!chat.is_open());
        feed(&mut chat, &FrameInput::default(), None, false);
        assert!(!chat.is_open());
        feed(&mut chat, &pressed_keys(&[Key::T]), None, false);
        assert!(chat.is_open());
        assert_eq!(chat.cursor(), Some(0));
        feed(&mut chat, &pressed_keys(&[Key::T]), None, false);
        assert!(!chat.is_open());
        let mut chat = opened();
        feed(&mut chat, &FrameInput::default(), None, true);
        assert!(!chat.is_open());
        let mut chat = QuickChat::new();
        feed(
            &mut chat,
            &pressed_actions(&[Action::QuickChat]),
            None,
            false,
        );
        assert!(chat.is_open());
        feed(
            &mut chat,
            &pressed_actions(&[Action::WeaponMenu]),
            None,
            false,
        );
        assert!(!chat.is_open());
        let mut chat = opened();
        let outside = FrameInput {
            mouse: (900.0, 5.0),
            left_pressed: true,
            left_down: true,
            ..FrameInput::default()
        };
        assert_eq!(feed(&mut chat, &outside, None, false), None);
        assert!(!chat.is_open());
    }

    #[test]
    fn the_menu_stays_closed_without_a_sender() {
        let mut chat = opened();
        let bindings = Bindings::default();
        let frame = pressed_keys(&[Key::T]);
        let rows = rows();
        let input = MenuInput {
            frame: &frame,
            bindings: &bindings,
            step: None,
            escape: false,
            rows: &rows,
        };
        assert_eq!(chat.update(&input, false), None);
        assert!(!chat.is_open());
        assert_eq!(chat.update(&input, false), None);
        assert!(!chat.is_open());
    }

    #[test]
    fn number_keys_pick_a_message() {
        for (index, key) in NUMBER_KEYS.into_iter().enumerate() {
            let mut chat = opened();
            assert_eq!(
                feed(&mut chat, &pressed_keys(&[key]), None, false),
                message_at(index)
            );
            assert!(!chat.is_open());
        }
        let mut chat = opened();
        assert_eq!(
            feed(&mut chat, &pressed_keys(&[Key::Num9]), None, false),
            None
        );
        assert!(chat.is_open());
    }

    #[test]
    fn arrows_and_fire_pick_the_highlighted_message() {
        let mut chat = opened();
        feed(&mut chat, &pressed_keys(&[Key::Down]), None, false);
        feed(&mut chat, &pressed_keys(&[Key::S]), None, false);
        assert_eq!(chat.cursor(), Some(2));
        feed(&mut chat, &FrameInput::default(), Some(Dir::Up), false);
        assert_eq!(chat.cursor(), Some(1));
        feed(&mut chat, &FrameInput::default(), Some(Dir::Up), false);
        feed(&mut chat, &FrameInput::default(), Some(Dir::Up), false);
        assert_eq!(chat.cursor(), Some(message_count() - 1));
        assert_eq!(
            feed(&mut chat, &pressed_actions(&[Action::Fire]), None, false),
            Some(msg("bonne_chance"))
        );
        let mut chat = opened();
        feed(&mut chat, &FrameInput::default(), Some(Dir::Down), false);
        assert_eq!(
            feed(&mut chat, &pressed_keys(&[Key::Enter]), None, false),
            Some(msg("bien_joue"))
        );
    }

    #[test]
    fn a_click_on_a_row_picks_it() {
        let mut chat = opened();
        let rows = rows();
        let target = &rows[3];
        let click = FrameInput {
            mouse: ((target.x + 2) as f32, (target.y + 2) as f32),
            left_pressed: true,
            left_down: true,
            ..FrameInput::default()
        };
        assert_eq!(feed(&mut chat, &click, None, false), Some(msg("a_cote")));
        assert!(!chat.is_open());
    }

    #[test]
    fn menu_rows_are_large_and_stay_on_screen() {
        for (screen, coarse) in [
            ((844, 390), true),
            ((740, 360), true),
            ((667, 375), true),
            ((640, 360), false),
            ((568, 320), true),
            ((1280, 720), false),
        ] {
            let scale = ui_scale(screen, coarse);
            let hud = hud_layout(screen, scale);
            let layout = menu_layout(scale, coarse, &hud, 110 * scale);
            assert_eq!(layout.rows.len(), message_count());
            assert!(layout.panel.y >= hud.top_bar.h, "{screen:?}");
            assert!(
                coarse || !layout.panel.intersects(&hud.weapon_card),
                "{screen:?}"
            );
            assert!(layout.panel.x + layout.panel.w <= screen.0, "{screen:?}");
            for row in &layout.rows {
                assert!(row.h >= 22 || scale == 1 && !coarse, "{screen:?} {row:?}");
                assert!(row.y >= layout.panel.y);
                assert!(row.y + row.h <= layout.panel.y + layout.panel.h);
            }
            for pair in layout.rows.windows(2) {
                assert!(!pair[0].intersects(&pair[1]));
            }
        }
    }

    #[test]
    fn a_player_waits_two_seconds_between_messages() {
        let mut chat = QuickChat::new();
        assert!(chat.post(0, msg("bravo")));
        assert!(!chat.post(0, msg("oups")));
        assert!(chat.post(1, msg("oups")));
        chat.advance(1.9);
        assert!(!chat.can_post(0));
        chat.advance(0.2);
        assert!(chat.can_post(0));
        assert!(chat.post(0, msg("merci")));
    }

    #[test]
    fn a_quick_message_shows_over_the_active_unit() {
        let units = squad();
        let mut chat = QuickChat::new();
        chat.post(1, msg("bravo"));
        let specs = chat.bubbles(&units, Some((1, 3)));
        assert_eq!(specs.len(), 1);
        assert_eq!(specs[0].unit, 3);
        assert_eq!(specs[0].emote, Emote::Heart);
        assert_eq!(specs[0].line, Some("Bravo !"));
        assert_eq!(specs[0].alpha, 1.0);
        assert_eq!(chat.bubbles(&units, Some((0, 1)))[0].unit, 2);
        assert_eq!(chat.bubbles(&units, None)[0].unit, 2);
        let mut hurt = units.clone();
        hurt[2].alive = false;
        assert_eq!(chat.bubbles(&hurt, None)[0].unit, 3);
        assert_eq!(chat.bubbles(&hurt, Some((1, 2)))[0].unit, 3);
        chat.advance(2.85);
        assert!((chat.bubbles(&units, None)[0].alpha - 0.5).abs() < 1e-4);
        chat.advance(0.2);
        assert!(chat.bubbles(&units, None).is_empty());
    }

    #[test]
    fn a_sender_without_units_appears_in_the_feed() {
        let mut units = squad();
        units[4].alive = false;
        let mut chat = QuickChat::new();
        chat.post(2, msg("prochaine_fois"));
        assert!(chat.bubbles(&units, None).is_empty());
        let lines = chat.feed(&units, |player| format!("Joueur {}", player + 1));
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].player, 2);
        assert_eq!(lines[0].text, "Joueur 3 : La prochaine fois !");
        assert_eq!(lines[0].alpha, 1.0);
        assert!(chat.feed(&squad(), |_| String::new()).is_empty());
        chat.advance(4.1);
        assert!(chat.feed(&units, |_| String::new()).is_empty());
    }

    #[test]
    fn the_feed_keeps_the_three_latest_lines() {
        let mut units = squad();
        units.iter_mut().for_each(|unit| unit.alive = false);
        let mut chat = QuickChat::new();
        for player in 0..4 {
            chat.post(player, msg("merci"));
            chat.advance(0.1);
        }
        let lines = chat.feed(&units, |player| player.to_string());
        let players: Vec<u8> = lines.iter().map(|line| line.player).collect();
        assert_eq!(players, [1, 2, 3]);
    }

    #[test]
    fn the_local_sender_is_the_active_human_or_the_first_human_seat() {
        let units = squad();
        let seats = [
            Seat::Bot(sf_game::BotLevel::Moyen),
            Seat::Human,
            Seat::Human,
        ];
        assert_eq!(hotseat_sender(&seats, Some(2), &units), Some(2));
        assert_eq!(hotseat_sender(&seats, Some(0), &units), Some(1));
        assert_eq!(hotseat_sender(&seats, None, &units), Some(1));
        let mut fallen = units.clone();
        fallen[2].alive = false;
        fallen[3].alive = false;
        assert_eq!(hotseat_sender(&seats, Some(0), &fallen), Some(2));
        fallen[4].alive = false;
        assert_eq!(hotseat_sender(&seats, Some(0), &fallen), None);
        let bots = [Seat::Bot(sf_game::BotLevel::Moyen); 3];
        assert_eq!(hotseat_sender(&bots, Some(1), &units), None);
    }
}
