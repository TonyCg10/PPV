#import bevy_pbr::mesh_functions as mesh_fns
#import bevy_pbr::pbr_vertex_output::VertexOutput

// Shifted to start at binding 13 to fit perfectly after StandardMaterial
@group(2) @binding(13) var mapa_alturas: texture_2d<f32>;
@group(2) @binding(14) var selector_alturas: sampler;
@group(2) @binding(15) var<uniform> escala_relieve: f32;

#define_import_path plus_ultra::vertex_displacement

fn specialize_vertex(vertex: VertexOutput, vertex_position: vec3<f32>) -> VertexOutput {
    var out = vertex;
    
    // Sampling using the updated binding indices
    let info_altura = textureSampleLevel(mapa_alturas, selector_alturas, out.uv, 0.0);
    let desplazamiento = info_altura.r * escala_relieve;
    
    var posicion_modificada = vertex_position;
    posicion_modificada.y += desplazamiento;
    
    out.world_position = mesh_fns::mesh_position_local_to_world(
        mesh_fns::get_world_from_local(out.instance_index),
        vec4<f32>(posicion_modificada, 1.0)
    );
    
    return out;
}