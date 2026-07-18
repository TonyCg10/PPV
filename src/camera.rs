use bevy::prelude::*;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::light::{CascadeShadowConfigBuilder, GlobalAmbientLight};
use bevy::post_process::dof::{DepthOfField, DepthOfFieldMode};
use bevy::window::PrimaryWindow;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(GlobalAmbientLight {
            color: Color::linear_rgb(0.8, 0.8, 1.0),
            brightness: 2000.0,
            ..default()
        });

        app.init_resource::<MouseCamState>();
        app.add_systems(Startup, inicializar_camara);
        app.add_systems(Update, mover_camara);
        app.add_systems(Update, zoom_camara);
        app.add_systems(Update, rotar_camara);
        app.add_systems(Update, pan_camara);
        app.add_systems(Update, update_dof);
    }
}

/// Shared mouse-camera state. `rmb_drag_px` accumulates cursor travel while the
/// right button is held: below a small threshold the release counts as a CLICK
/// (contextual erase in urbanism.rs); above it the drag rotated the camera.
#[derive(Resource, Default)]
pub struct MouseCamState {
    pub rmb_drag_px: f32,
}

// === STRATEGY CAMERA COMPONENT ===
#[derive(Component)]
pub struct StrategyCamera {
    pub move_speed: f32,
    pub zoom_speed: f32,
    pub min_height: f32,
    pub max_height: f32,
}

impl Default for StrategyCamera {
    fn default() -> Self {
        Self {
            move_speed: 300.0,
            zoom_speed: 50.0,
            // Deep zoom: at 0.25 km paint cells the player needs to get close
            // enough to draw a road along Varadero comfortably.
            min_height: 3.0,
            // World is 40000x20000 units; ~48000 altitude fits the whole map in
            // view, so allow zooming out far enough to see continents.
            max_height: 48000.0,
        }
    }
}

fn camera_from_env() -> (Vec3, Vec3) {
    if let Ok(s) = std::env::var("PPV_CAM") {
        let v: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if v.len() == 6 {
            return (Vec3::new(v[0], v[1], v[2]), Vec3::new(v[3], v[4], v[5]));
        }
    }
    // Cuba slice: drop into the Havana province at micro (textured) zoom — the
    // canvas for the first fun-loop iteration. (Scroll out to reach the world.)
    // Fairly steep (~60°) so painting reads well; RMB-drag re-angles freely.
    (Vec3::new(-9155.0, 150.0, -2470.0), Vec3::new(-9155.0, 0.0, -2556.0))
}

// === STARTUP: spawn camera + light ===
fn inicializar_camara(mut commands: Commands) {
    // Camera looking down at ~45° angle. Position/target overridable via the
    // PPV_CAM env var ("x,y,z,tx,ty,tz") for debugging without a recompile.
    let (pos, target) = camera_from_env();
    let mut cam = commands.spawn((
        Camera3d::default(),
        Msaa::Sample4,
        StrategyCamera::default(),
        Transform::from_translation(pos).looking_at(target, Vec3::Y),
    ));
    // The diorama lens (art direction: Tiny Glade × paper chart): tilt-shift
    // depth of field focused where the camera looks at the ground; update_dof
    // drives focal distance + aperture per frame. PPV_DOF=0 disables.
    if std::env::var("PPV_DOF").map(|v| v != "0").unwrap_or(true) {
        cam.insert(DepthOfField {
            mode: DepthOfFieldMode::Bokeh,
            focal_distance: pos.distance(target),
            aperture_f_stops: 2.5,
            max_circle_of_confusion_diameter: 48.0,
            max_depth: 20000.0,
            ..default()
        });
    }

    // Directional sunlight with shadows
    commands.spawn((
        DirectionalLight {
            illuminance: 5000.0,
            shadows_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            maximum_distance: 2000.0,
            ..default()
        }
        .build(),
        Transform::from_rotation(Quat::from_euler(
            EulerRot::XYZ,
            -std::f32::consts::FRAC_PI_4,
            std::f32::consts::FRAC_PI_4,
            0.0,
        )),
    ));
}

// === UPDATE: diorama lens ===
// Focus follows the ground where the camera looks; the aperture opens wider
// (stronger miniature blur) as altitude grows — the classic tilt-shift trick.
// Kept gentle at painting altitudes so the brush area stays crisp.
fn update_dof(mut query: Query<(&Transform, &mut DepthOfField), With<StrategyCamera>>) {
    for (tf, mut dof) in query.iter_mut() {
        let dir = tf.forward();
        if dir.y < -0.05 {
            // Distance along the view ray to (roughly) ground level.
            let t = (tf.translation.y - 0.3) / -dir.y;
            dof.focal_distance = t.clamp(1.0, 20000.0);
        }
        let alt = tf.translation.y;
        // < 60: near-crisp work lens; > 600: full miniature vibe.
        let miniature = ((alt - 60.0) / 540.0).clamp(0.0, 1.0);
        dof.aperture_f_stops = 4.0 - 2.8 * miniature;
    }
}

// === UPDATE: WASD/Arrow key panning ===
fn mover_camara(
    time: Res<Time>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mut query: Query<(&StrategyCamera, &mut Transform)>,
) {
    for (cam, mut transform) in query.iter_mut() {
        let mut direction = Vec3::ZERO;

        // Forward direction projected onto XZ plane
        let forward = transform.forward();
        let forward_xz = Vec3::new(forward.x, 0.0, forward.z).normalize_or_zero();
        // Right direction on XZ plane
        let right = transform.right();
        let right_xz = Vec3::new(right.x, 0.0, right.z).normalize_or_zero();

        if keyboard.pressed(KeyCode::KeyW) || keyboard.pressed(KeyCode::ArrowUp) {
            direction += forward_xz;
        }
        if keyboard.pressed(KeyCode::KeyS) || keyboard.pressed(KeyCode::ArrowDown) {
            direction -= forward_xz;
        }
        if keyboard.pressed(KeyCode::KeyD) || keyboard.pressed(KeyCode::ArrowRight) {
            direction += right_xz;
        }
        if keyboard.pressed(KeyCode::KeyA) || keyboard.pressed(KeyCode::ArrowLeft) {
            direction -= right_xz;
        }

        if direction.length_squared() > 0.0 {
            direction = direction.normalize();
            // Scale speed by current height — faster when zoomed out, so panning
            // across the whole world at high altitude stays usable.
            let height_factor = (transform.translation.y / 400.0).clamp(0.5, 200.0);
            transform.translation += direction * cam.move_speed * height_factor * time.delta_secs();
        }
    }
}

// === UPDATE: Exponential zoom-to-cursor ===
// Each scroll notch scales the distance to a pivot on the ground (the point
// under the cursor), so the world point under the cursor stays put and zooming
// spans the huge 25..48000 altitude range in a handful of notches.
fn zoom_camara(
    scroll: Res<AccumulatedMouseScroll>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut query: Query<(&StrategyCamera, &Camera, &GlobalTransform, &mut Transform)>,
) {
    let scroll_y = scroll.delta.y;
    if scroll_y.abs() < 0.001 {
        return;
    }

    for (cam, camera, gtf, mut transform) in query.iter_mut() {
        let pos = transform.translation;
        // Pivot: ground (y=0) point under the cursor, else straight below camera.
        let pivot = cursor_ground_point(&windows, camera, gtf)
            .unwrap_or_else(|| Vec3::new(pos.x, 0.0, pos.z));

        // Exponential scale of distance-to-pivot; positive scroll zooms in.
        let factor = (1.0 - scroll_y * 0.12).clamp(0.4, 1.8);
        // Clamp by resulting height but keep the camera on the pos->pivot line so
        // the cursor point stays fixed.
        let target_h = (pos.y * factor).clamp(cam.min_height, cam.max_height);
        let eff = if pos.y.abs() > 1e-3 { target_h / pos.y } else { 1.0 };
        transform.translation = pivot + (pos - pivot) * eff;
    }
}

// Ray from the cursor through the camera, intersected with the y=0 plane.
// Shared with urbanism.rs for zone painting.
pub(crate) fn cursor_ground_point(
    windows: &Query<&Window, With<PrimaryWindow>>,
    camera: &Camera,
    gtf: &GlobalTransform,
) -> Option<Vec3> {
    let window = windows.iter().next()?;
    let cursor = window.cursor_position()?;
    let ray = camera.viewport_to_world(gtf, cursor).ok()?;
    let dir_y = ray.direction.y;
    if dir_y.abs() < 1e-6 {
        return None;
    }
    let t = -ray.origin.y / dir_y;
    if t < 0.0 {
        return None;
    }
    Some(ray.origin + *ray.direction * t)
}
// === UPDATE: RMB-drag orbits around the ground point the camera looks at ===
fn rotar_camara(
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mut state: ResMut<MouseCamState>,
    mut query: Query<&mut Transform, With<StrategyCamera>>,
) {
    if buttons.just_pressed(MouseButton::Right) {
        state.rmb_drag_px = 0.0;
    }
    if !buttons.pressed(MouseButton::Right) {
        return;
    }
    let delta = motion.delta;
    if delta == Vec2::ZERO {
        return;
    }
    state.rmb_drag_px += delta.length();
    // Dead zone: a plain right-CLICK (no drag) is the contextual erase.
    if state.rmb_drag_px < 4.0 {
        return;
    }

    for mut tf in query.iter_mut() {
        // Pivot = where the camera currently looks on the ground plane.
        let fwd = tf.forward();
        let t = if fwd.y < -0.05 {
            (-tf.translation.y / fwd.y).clamp(1.0, 8000.0)
        } else {
            100.0
        };
        let pivot = tf.translation + *fwd * t;
        let mut offset = tf.translation - pivot;

        // Yaw around the world Y axis.
        offset = Quat::from_rotation_y(-delta.x * 0.004) * offset;

        // Pitch: clamp between ~15° (near-horizon) and ~85° (near top-down).
        let horiz = Vec2::new(offset.x, offset.z);
        let hlen = horiz.length().max(1e-3);
        let dist = offset.length().max(1e-3);
        let pitch = offset.y.atan2(hlen);
        let new_pitch = (pitch + delta.y * 0.004).clamp(0.26, 1.48);
        let dir_h = horiz / hlen;
        let nh = dist * new_pitch.cos();
        offset = Vec3::new(dir_h.x * nh, dist * new_pitch.sin(), dir_h.y * nh);

        tf.translation = pivot + offset;
        tf.look_at(pivot, Vec3::Y);
    }
}

// === UPDATE: MMB-drag grab-pans the map (speed scales with altitude) ===
fn pan_camara(
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mut query: Query<&mut Transform, With<StrategyCamera>>,
) {
    if !buttons.pressed(MouseButton::Middle) {
        return;
    }
    let delta = motion.delta;
    if delta == Vec2::ZERO {
        return;
    }
    for mut tf in query.iter_mut() {
        let s = (tf.translation.y * 0.0016).max(0.02);
        let fwd = tf.forward();
        let right = tf.right();
        let f = Vec3::new(fwd.x, 0.0, fwd.z).normalize_or_zero();
        let r = Vec3::new(right.x, 0.0, right.z).normalize_or_zero();
        // Grab feel: the map follows the cursor.
        tf.translation += r * (-delta.x * s) + f * (delta.y * s);
    }
}
