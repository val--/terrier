//! A badge of the level cut: a number and an arrow on a small plate that faces the camera.

use godot::classes::base_material_3d::BillboardMode;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::label_3d::DrawFlags;
use godot::classes::{Label3D, MeshInstance3D, Node3D, QuadMesh, Shader, ShaderMaterial};
use godot::prelude::*;

/// A badge's backing: a billboard quad with round corners and a thin edge in the label's colour, at the
/// node's scale.
pub(super) const BADGE_SHADER: &str = r#"
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, depth_test_disabled, shadows_disabled, fog_disabled;
uniform vec4 back : source_color;
uniform vec4 line : source_color;
uniform vec2 size = vec2(1.0);
const float ROUND = 0.13;
const float LINE = 0.035;
varying vec2 at;

void vertex() {
	at = VERTEX.xy;
	float s = length(MODEL_MATRIX[0].xyz);
	MODELVIEW_MATRIX = VIEW_MATRIX * mat4(INV_VIEW_MATRIX[0] * s, INV_VIEW_MATRIX[1] * s,
			INV_VIEW_MATRIX[2] * s, MODEL_MATRIX[3]);
}

void fragment() {
	vec2 q = abs(at) - size / 2.0 + ROUND;
	float out_by = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - ROUND;
	float px = fwidth(at.x);
	ALBEDO = mix(back.rgb, line.rgb, 0.6 * smoothstep(-LINE - px, -LINE, out_by));
	ALPHA = back.a * (1.0 - smoothstep(-px, 0.0, out_by));
}
"#;

/// A badge, a hollow's depth or a ladder's sign: a label over a backing, both billboards drawn over everything
/// (the label after the backing), casting no shadow.
pub(super) struct Badge {
    pub(super) node: Gd<Node3D>,
    pub(super) label: Gd<Label3D>,
    backing: Gd<QuadMesh>,
    material: Gd<ShaderMaterial>,
}

impl Badge {
    /// The view's height (blocks) from which a badge is its full size; nearer, it keeps its size on
    /// screen, down to `LEAST` of it (full size next to a dwarf, it hid him).
    pub(super) const FULL_FROM: f32 = 22.0;
    pub(super) const LEAST: f32 = 0.42;

    /// World units per pixel of the label's font; its size in pixels.
    const PIXEL: f32 = 0.01;
    const FONT_SIZE: i32 = 60;

    pub(super) fn new(shader: &Gd<Shader>, name: &str, back: Color, text: Color) -> Badge {
        let mut node = Node3D::new_alloc();
        node.set_name(name);
        let mut backing_material = ShaderMaterial::new_gd();
        backing_material.set_shader(shader);
        backing_material.set_shader_parameter("back", &back.to_variant());
        backing_material.set_shader_parameter("line", &text.to_variant());
        backing_material.set_render_priority(9);
        let mut backing = QuadMesh::new_gd();
        backing.set_material(&backing_material);
        let mut quad = MeshInstance3D::new_alloc();
        quad.set_mesh(&backing);
        quad.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        node.add_child(&quad);
        let mut label = Label3D::new_alloc();
        label.set_billboard_mode(BillboardMode::ENABLED);
        label.set_draw_flag(DrawFlags::DISABLE_DEPTH_TEST, true);
        label.set_draw_flag(DrawFlags::SHADED, false);
        label.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        label.set_render_priority(11);
        label.set_outline_render_priority(10);
        label.set_font_size(Self::FONT_SIZE);
        label.set_outline_size(0);
        label.set_pixel_size(Self::PIXEL);
        label.set_modulate(text);
        node.add_child(&label);
        Badge {
            node,
            label,
            backing,
            material: backing_material,
        }
    }

    pub(super) fn show(&mut self, at: Vector3, text: &str) {
        self.label.set_text(text);
        // About a digit's width per character, plus a margin.
        let em = Self::FONT_SIZE as f32 * Self::PIXEL;
        let chars = text.chars().count() as f32;
        let size = Vector2::new(em * (0.55 * chars + 0.5), em * 1.15);
        self.backing.set_size(size);
        self.material
            .set_shader_parameter("size", &size.to_variant());
        self.node.set_position(at);
        self.node.set_visible(true);
    }
}
