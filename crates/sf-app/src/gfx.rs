use crate::camera::Camera;
use crate::layout::Rect as ViewRect;
use crate::upload::{Upload, plan_upload};
use raylib::prelude::*;
use sf_assets::Rgba;
use sf_core::IRect;
use sf_sim::World;

pub fn color(rgba: Rgba) -> Color {
    Color::new(rgba.r, rgba.g, rgba.b, rgba.a)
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

pub struct GridView {
    texture: Texture2D,
    target: RenderTexture2D,
    staging: Vec<u8>,
    grid_size: (i32, i32),
    target_size: (i32, i32),
    needs_whole_upload: bool,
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
        }
    }

    pub fn invalidate(&mut self) {
        self.needs_whole_upload = true;
    }

    pub fn sync(&mut self, rl: &mut RaylibHandle, thread: &RaylibThread, world: &mut World) {
        let dirty = world.take_render_dirty();
        self.sync_dirty(rl, thread, world, dirty);
    }

    pub fn sync_dirty(
        &mut self,
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        world: &World,
        dirty: Vec<IRect>,
    ) {
        let size = (world.width(), world.height());
        if size != self.grid_size {
            self.texture = point_filtered_texture(rl, thread, size);
            self.grid_size = size;
            self.needs_whole_upload = true;
        }
        let plan = if std::mem::take(&mut self.needs_whole_upload) {
            Upload::Whole
        } else {
            plan_upload(&dirty, size)
        };
        match plan {
            Upload::Nothing => {}
            Upload::Whole => {
                world.write_rgba(world.bounds(), &mut self.staging);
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
        world.write_rgba(rect, &mut self.staging);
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
        let wanted = camera.target_size(screen);
        if wanted != self.target_size {
            self.target = point_filtered_target(rl, thread, wanted);
            self.target_size = wanted;
        }
        let origin = camera.target_origin_cell(screen);
        let mut mode = rl.begin_texture_mode(thread, &mut self.target);
        mode.clear_background(color(background));
        mode.draw_texture(&self.texture, -origin.0, -origin.1, Color::WHITE);
    }

    pub fn draw(&self, d: &mut impl RaylibDraw, camera: &Camera, viewport: &ViewRect) {
        let offset = camera.target_offset_px((viewport.w, viewport.h));
        let (width, height) = (self.target_size.0 as f32, self.target_size.1 as f32);
        let zoom = camera.zoom as f32;
        d.draw_texture_pro(
            &self.target,
            Rectangle::new(0.0, 0.0, width, -height),
            Rectangle::new(
                (viewport.x + offset.0) as f32,
                (viewport.y + offset.1) as f32,
                width * zoom,
                height * zoom,
            ),
            Vector2::zero(),
            0.0,
            Color::WHITE,
        );
    }
}
