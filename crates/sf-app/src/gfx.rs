use crate::anim::lerp;
use crate::camera::Camera;
use crate::layout::Rect as ViewRect;
use crate::upload::{DirtyBuffer, Upload, plan_upload};
use raylib::prelude::*;
use sf_assets::Rgba;
use sf_core::IRect;
use sf_sim::{RenderPalette, World};

pub fn color(rgba: Rgba) -> Color {
    Color::new(rgba.r, rgba.g, rgba.b, rgba.a)
}

pub fn faded(rgba: Rgba, alpha: f32) -> Rgba {
    Rgba {
        a: (f32::from(rgba.a) * alpha.clamp(0.0, 1.0)).round() as u8,
        ..rgba
    }
}

pub fn mixed(from: Rgba, to: Rgba, amount: f32) -> Rgba {
    let mix = |a: u8, b: u8| lerp(f32::from(a), f32::from(b), amount.clamp(0.0, 1.0)).round() as u8;
    Rgba {
        r: mix(from.r, to.r),
        g: mix(from.g, to.g),
        b: mix(from.b, to.b),
        a: mix(from.a, to.a),
    }
}

fn point_filtered_texture(
    rl: &mut RaylibHandle,
    thread: &RaylibThread,
    size: (i32, i32),
) -> Texture2D {
    let image = Image::gen_image_color(size.0, size.1, Color::BLANK);
    let texture = rl.load_texture_from_image(thread, &image).expect("texture");
    texture.set_texture_filter(thread, TextureFilter::TEXTURE_FILTER_POINT);
    texture
}

fn point_filtered_target(
    rl: &mut RaylibHandle,
    thread: &RaylibThread,
    size: (i32, i32),
) -> RenderTexture2D {
    let target = rl
        .load_render_texture(thread, size.0 as u32, size.1 as u32)
        .expect("render texture");
    target
        .texture()
        .set_texture_filter(thread, TextureFilter::TEXTURE_FILTER_POINT);
    target
}

fn target_needs_reallocation(allocated: (i32, i32), wanted: (i32, i32), zooming: bool) -> bool {
    if zooming {
        allocated.0 < wanted.0 || allocated.1 < wanted.1
    } else {
        allocated != wanted
    }
}

pub fn palette_changed(old: &RenderPalette, new: &RenderPalette) -> bool {
    old != new
}

pub struct GridView {
    texture: Texture2D,
    target: RenderTexture2D,
    staging: Vec<u8>,
    grid_size: (i32, i32),
    target_size: (i32, i32),
    needs_whole_upload: bool,
    pending: DirtyBuffer,
    upload_interval: Option<f32>,
    palette: RenderPalette,
}

impl GridView {
    pub fn new(
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        grid_size: (i32, i32),
        target_size: (i32, i32),
    ) -> Self {
        Self {
            texture: point_filtered_texture(rl, thread, grid_size),
            target: point_filtered_target(rl, thread, target_size),
            staging: Vec::new(),
            grid_size,
            target_size,
            needs_whole_upload: true,
            pending: DirtyBuffer::new(),
            upload_interval: None,
            palette: RenderPalette::standard(),
        }
    }

    pub fn set_palette(&mut self, palette: RenderPalette) {
        if palette_changed(&self.palette, &palette) {
            self.palette = palette;
            self.needs_whole_upload = true;
        }
    }

    pub fn set_upload_interval(&mut self, interval: Option<f32>) {
        self.upload_interval = interval;
    }

    pub fn invalidate(&mut self) {
        self.needs_whole_upload = true;
    }

    pub fn sync(
        &mut self,
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        world: &mut World,
        dt: f32,
    ) {
        let dirty = world.take_render_dirty();
        self.sync_dirty(rl, thread, world, dirty, dt);
    }

    pub fn sync_dirty(
        &mut self,
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        world: &World,
        dirty: Vec<IRect>,
        dt: f32,
    ) {
        let size = (world.width(), world.height());
        if size != self.grid_size {
            self.texture = point_filtered_texture(rl, thread, size);
            self.grid_size = size;
            self.needs_whole_upload = true;
        }
        let ready = self.pending.collect(dirty, dt, self.upload_interval);
        let plan = if std::mem::take(&mut self.needs_whole_upload) {
            self.pending.clear();
            Upload::Whole
        } else {
            plan_upload(&ready, size)
        };
        match plan {
            Upload::Nothing => {}
            Upload::Whole => {
                world.write_rgba_with(world.bounds(), &mut self.staging, &self.palette);
                self.texture
                    .update_texture(&self.staging)
                    .expect("update_texture");
            }
            Upload::Rects(rects) => {
                for rect in rects {
                    self.upload_rect(world, rect);
                }
            }
        }
    }

    fn upload_rect(&mut self, world: &World, rect: IRect) {
        world.write_rgba_with(rect, &mut self.staging, &self.palette);
        let area = Rectangle::new(
            rect.min_x as f32,
            rect.min_y as f32,
            (rect.max_x - rect.min_x + 1) as f32,
            (rect.max_y - rect.min_y + 1) as f32,
        );
        self.texture
            .update_texture_rec(area, &self.staging)
            .expect("update_texture_rec");
    }

    pub fn render(
        &mut self,
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        camera: &Camera,
        viewport: &ViewRect,
        background: Rgba,
    ) {
        let screen = (viewport.w, viewport.h);
        let wanted = camera.covering_size(screen);
        if target_needs_reallocation(self.target_size, wanted, camera.is_zooming()) {
            self.target = point_filtered_target(rl, thread, wanted);
            self.target_size = wanted;
        }
        let origin = camera.target_origin_cell(screen);
        let mut mode = rl.begin_texture_mode(thread, &mut self.target);
        mode.clear_background(color(background));
        mode.draw_texture(&self.texture, -origin.0, -origin.1, Color::WHITE);
    }

    pub fn draw_cover(&self, d: &mut impl RaylibDraw, screen: (i32, i32)) {
        let cover = crate::backdrop::Cover::new(self.grid_size, screen);
        d.draw_texture_pro(
            &self.texture,
            Rectangle::new(0.0, 0.0, self.grid_size.0 as f32, self.grid_size.1 as f32),
            cover.world_rect(),
            Vector2::zero(),
            0.0,
            Color::WHITE,
        );
    }

    pub fn draw(&self, d: &mut impl RaylibDraw, camera: &Camera, viewport: &ViewRect) {
        let offset = camera.target_offset_px((viewport.w, viewport.h));
        let (width, height) = (self.target_size.0 as f32, self.target_size.1 as f32);
        let zoom = camera.zoom;
        d.draw_texture_pro(
            &self.target,
            Rectangle::new(0.0, 0.0, width, -height),
            Rectangle::new(
                viewport.x as f32 + offset.0,
                viewport.y as f32 + offset.1,
                width * zoom,
                height * zoom,
            ),
            Vector2::zero(),
            0.0,
            Color::WHITE,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_sim::{Accent, Material};

    #[test]
    fn palette_change_forces_a_full_upload() {
        let standard = RenderPalette::standard();
        assert!(!palette_changed(&standard, &RenderPalette::standard()));
        let mut accented = RenderPalette::standard();
        accented.set_accent(
            Material::Grass,
            Some(Accent {
                colors: [[255, 255, 255, 255]; 2],
                chance: 10,
            }),
        );
        assert!(palette_changed(&standard, &accented));
        let mut recolored = RenderPalette::standard();
        recolored.set_colors(Material::Sand, [[1, 2, 3, 255]; 4]);
        assert!(palette_changed(&standard, &recolored));
    }

    #[test]
    fn faded_scales_only_the_alpha() {
        let rgba = Rgba {
            r: 10,
            g: 20,
            b: 30,
            a: 200,
        };
        assert_eq!(
            faded(rgba, 0.5),
            Rgba {
                r: 10,
                g: 20,
                b: 30,
                a: 100
            }
        );
        assert_eq!(faded(rgba, 2.0).a, 200);
        assert_eq!(faded(rgba, -1.0).a, 0);
    }

    #[test]
    fn mixed_blends_every_channel() {
        let black = Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        };
        let white = Rgba {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        };
        assert_eq!(mixed(black, white, 0.0), black);
        assert_eq!(mixed(black, white, 1.0), white);
        assert_eq!(mixed(black, white, 0.5).r, 128);
    }

    #[test]
    fn target_is_kept_while_zooming_unless_too_small() {
        assert!(!target_needs_reallocation((300, 200), (250, 150), true));
        assert!(!target_needs_reallocation((300, 200), (300, 200), true));
        assert!(target_needs_reallocation((300, 200), (301, 200), true));
        assert!(target_needs_reallocation((300, 200), (300, 201), true));
    }

    #[test]
    fn target_is_resized_exactly_once_at_rest() {
        assert!(!target_needs_reallocation((300, 200), (300, 200), false));
        assert!(target_needs_reallocation((300, 200), (250, 150), false));
        assert!(target_needs_reallocation((300, 200), (350, 200), false));
    }
}
