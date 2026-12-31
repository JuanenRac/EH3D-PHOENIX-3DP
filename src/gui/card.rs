// =============================================================================
// EH3D-PHOENIX-3DP - src/gui/card.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The lines of the layers drawn by the graphics card (`canvas = wgpu`), inside the frame of egui. The drawing itself is `p3dp_viewer::gpu`; this file hands it the lines and
//! the camera of each frame.

use eframe::egui::{self, Color32, Rect};
use eframe::{egui_wgpu, wgpu};
use p3dp_viewer::gpu::LineRenderer;
use p3dp_viewer::layers::FLOATS_PER_VERTEX;
use p3dp_viewer::LineBatch;

/// Makes the pipeline once, when the window starts.
pub(super) fn install(state: &egui_wgpu::RenderState) {
    let renderer = LineRenderer::new(&state.device, state.target_format);
    state.renderer.write().callback_resources.insert(renderer);
}

/// Every batch in one. A batch that is meant to be faint takes its colour that much toward the ground it is drawn on.
pub(super) fn joined(batches: &[(LineBatch, f32)], ground: Color32) -> LineBatch {
    let ground = [ground.r(), ground.g(), ground.b()].map(|c| f32::from(c) / 255.0);
    let mut vertices = Vec::new();
    for (batch, alpha) in batches {
        let a = alpha.clamp(0.0, 1.0);
        for v in batch.vertices.as_chunks::<{ FLOATS_PER_VERTEX }>().0 {
            vertices.extend_from_slice(&v[..3]);
            vertices.extend((0..3).map(|i| v[3 + i] * a + ground[i] * (1.0 - a)));
        }
    }
    LineBatch { vertices }
}

struct Lines {
    batch: LineBatch,
    matrix: [f32; 16],
}

impl egui_wgpu::CallbackTrait for Lines {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &egui_wgpu::ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(renderer) = resources.get_mut::<LineRenderer>() {
            renderer.update(device, queue, &self.batch, &self.matrix);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &egui_wgpu::CallbackResources,
    ) {
        if let Some(renderer) = resources.get::<LineRenderer>() {
            renderer.draw(pass);
        }
    }
}

/// The shape that draws the lines over `rect`.
pub(super) fn shape(rect: Rect, batch: LineBatch, matrix: [f32; 16]) -> egui::Shape {
    egui_wgpu::Callback::new_paint_callback(rect, Lines { batch, matrix }).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_faint_batch_goes_toward_the_ground_and_the_places_stay() {
        let line = LineBatch {
            vertices: vec![1.0, 2.0, 3.0, 1.0, 1.0, 1.0, 4.0, 5.0, 6.0, 1.0, 1.0, 1.0],
        };
        let all = joined(&[(line.clone(), 1.0), (line, 0.5)], Color32::BLACK);
        assert_eq!(all.vertex_count(), 4);
        assert_eq!(&all.vertices[..6], &[1.0, 2.0, 3.0, 1.0, 1.0, 1.0]);
        assert_eq!(&all.vertices[12..18], &[1.0, 2.0, 3.0, 0.5, 0.5, 0.5]);
    }
}
