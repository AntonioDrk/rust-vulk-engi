pub mod helper_structures {
    use bytemuck::{Pod, Zeroable};
    #[repr(C)]
    #[derive(Default, Copy, Clone, Zeroable, Pod)]
    pub struct Vertex {
        pub position: [f32; 3],
    }

    // Bind vertex definition
    vulkano::impl_vertex!(Vertex, position);
}
