use crate::brush::{Brush, Tool};
use crate::sandbox::{Sandbox, SandboxSize, Scene};
use sf_sim::Material;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKind {
    Paint,
    Erase,
    Explode,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UiAction {
    SelectMaterial(Material),
    SelectTool(ToolKind),
    SetBrush(i32),
    SetExplosion(i32),
    LoadScene(Scene),
    SetSize(SandboxSize),
    TogglePause,
    Step,
    Clear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub material: Material,
    pub size: SandboxSize,
    pub scene: Scene,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    None,
    Reload(Scene, SandboxSize),
    Cleared,
}

pub fn apply_action(
    action: UiAction,
    selection: &mut Selection,
    brush: &mut Brush,
    sandbox: &mut Sandbox,
) -> Effect {
    match action {
        UiAction::SelectMaterial(material) => {
            selection.material = material;
            if matches!(brush.tool, Tool::Paint(_) | Tool::Erase) {
                brush.tool = Tool::Paint(material);
            }
            Effect::None
        }
        UiAction::SelectTool(kind) => {
            brush.tool = match kind {
                ToolKind::Paint => Tool::Paint(selection.material),
                ToolKind::Erase => Tool::Erase,
                ToolKind::Explode => Tool::Explode,
            };
            Effect::None
        }
        UiAction::SetBrush(radius) => {
            brush.set_radius(radius);
            Effect::None
        }
        UiAction::SetExplosion(radius) => {
            brush.set_explosion_radius(radius);
            Effect::None
        }
        UiAction::LoadScene(scene) => {
            selection.scene = scene;
            Effect::Reload(scene, selection.size)
        }
        UiAction::SetSize(size) => {
            selection.size = size;
            selection.scene = Scene::Vide;
            Effect::Reload(Scene::Vide, size)
        }
        UiAction::TogglePause => {
            sandbox.toggle_pause();
            Effect::None
        }
        UiAction::Step => {
            sandbox.request_step();
            Effect::None
        }
        UiAction::Clear => {
            sandbox.clear();
            Effect::Cleared
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Selection, Brush, Sandbox) {
        let selection = Selection {
            material: Material::Sand,
            size: SandboxSize::Moyenne,
            scene: Scene::Animee,
        };
        (
            selection,
            Brush::new(),
            Sandbox::new(SandboxSize::Moyenne, 1),
        )
    }

    #[test]
    fn select_material_switches_paint_tool() {
        let (mut selection, mut brush, mut sandbox) = fixture();
        brush.tool = Tool::Paint(Material::Sand);
        let effect = apply_action(
            UiAction::SelectMaterial(Material::Water),
            &mut selection,
            &mut brush,
            &mut sandbox,
        );
        assert_eq!(effect, Effect::None);
        assert_eq!(selection.material, Material::Water);
        assert_eq!(brush.tool, Tool::Paint(Material::Water));
    }

    #[test]
    fn erase_keeps_selected_material_for_later() {
        let (mut selection, mut brush, mut sandbox) = fixture();
        apply_action(
            UiAction::SelectMaterial(Material::Water),
            &mut selection,
            &mut brush,
            &mut sandbox,
        );
        apply_action(
            UiAction::SelectTool(ToolKind::Erase),
            &mut selection,
            &mut brush,
            &mut sandbox,
        );
        assert_eq!(brush.tool, Tool::Erase);
        apply_action(
            UiAction::SelectMaterial(Material::Oil),
            &mut selection,
            &mut brush,
            &mut sandbox,
        );
        assert_eq!(selection.material, Material::Oil);
        assert_eq!(brush.tool, Tool::Paint(Material::Oil));
    }

    #[test]
    fn explode_tool_ignores_material_choice() {
        let (mut selection, mut brush, mut sandbox) = fixture();
        brush.tool = Tool::Explode;
        apply_action(
            UiAction::SelectMaterial(Material::Water),
            &mut selection,
            &mut brush,
            &mut sandbox,
        );
        assert_eq!(brush.tool, Tool::Explode);
        assert_eq!(selection.material, Material::Water);
    }

    #[test]
    fn size_change_reloads_empty_scene() {
        let (mut selection, mut brush, mut sandbox) = fixture();
        let effect = apply_action(
            UiAction::SetSize(SandboxSize::Grande),
            &mut selection,
            &mut brush,
            &mut sandbox,
        );
        assert_eq!(effect, Effect::Reload(Scene::Vide, SandboxSize::Grande));
        assert_eq!(selection.size, SandboxSize::Grande);
        assert_eq!(selection.scene, Scene::Vide);
    }

    #[test]
    fn scene_change_reloads_with_current_size() {
        let (mut selection, mut brush, mut sandbox) = fixture();
        let effect = apply_action(
            UiAction::LoadScene(Scene::Calme),
            &mut selection,
            &mut brush,
            &mut sandbox,
        );
        assert_eq!(effect, Effect::Reload(Scene::Calme, SandboxSize::Moyenne));
        assert_eq!(selection.scene, Scene::Calme);
    }

    #[test]
    fn clear_reports_cleared() {
        let (mut selection, mut brush, mut sandbox) = fixture();
        let effect = apply_action(UiAction::Clear, &mut selection, &mut brush, &mut sandbox);
        assert_eq!(effect, Effect::Cleared);
    }
}
