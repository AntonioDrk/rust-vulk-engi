pub mod TESTComputeShader {
    vulkano_shaders::shader! {
        ty: "compute",
        path: "src/shaders/compute_shader.glsl"
    }
}
