use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::AsBindGroup; 
use bevy::shader::ShaderRef; 
use bevy::pbr::{ExtendedMaterial, MaterialExtension};

// Define the custom GPU bindings for our extension
#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct ExtensionTerreno {
    #[texture(13)]
    #[sampler(14, sampler_type = "filtering")]
    pub mapa_alturas: Handle<Image>,
    
    #[uniform(15)]
    pub escala_relieve: f32,
}

// Implement MaterialExtension to inject our WGSL code into the standard PBR pipeline
impl MaterialExtension for ExtensionTerreno {
    fn vertex_shader() -> ShaderRef {
        "shaders/terrain.wgsl".into()
    }
}

pub fn spawn_terrain_pbr(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ExtendedMaterial<StandardMaterial, ExtensionTerreno>>>,
) {
    let albedo_handle = asset_server.load("textures/Terrain002_2K_Color.png");
    let heightmap_handle = asset_server.load("maps/gebco_08_rev_elev_5400x2700.png");

    let malla_plano = Plane3d::default()
        .mesh()
        .size(1000.0, 1000.0)
        .subdivisions(500); // 250,000 vertices total
        
    let mesh_handle = meshes.add(malla_plano);

    let material_extendido = ExtendedMaterial {
        base: StandardMaterial {
            base_color_texture: Some(albedo_handle),
            perceptual_roughness: 0.5,
            metallic: 0.0,
            ..default()
        },
        extension: ExtensionTerreno {
            mapa_alturas: heightmap_handle,
            escala_relieve: 150.0,
        },
    };

    commands.spawn((
        Mesh3d(mesh_handle),
        MeshMaterial3d(materials.add(material_extendido)),
        Transform::from_xyz(0.0, 0.0, 0.0),
    ));
}