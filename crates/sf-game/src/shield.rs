use crate::event::GameEvent;
use crate::game::Game;

impl Game {
    pub(crate) fn raise_bubble(&mut self, index: usize) {
        let unit = &mut self.units[index];
        unit.shielded = true;
        unit.burning_ticks = 0;
        let unit = unit.id;
        self.events.push(GameEvent::ShieldRaised { unit });
        self.finish_shot(index, self.selected_weapon);
    }

    pub(crate) fn fade_bubbles(&mut self, player: u8) {
        for unit in self
            .units
            .iter_mut()
            .filter(|unit| unit.shielded && unit.player == player)
        {
            unit.shielded = false;
            self.events.push(GameEvent::ShieldFaded { unit: unit.id });
        }
    }
}
