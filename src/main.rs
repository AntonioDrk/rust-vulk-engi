use std::sync::Arc;
use std::time::Instant;

use image::{ImageBuffer, Rgba};
use shaderc;
use vulkano::buffer::TypedBufferAccess;
use vulkano::command_buffer::{CopyImageToBufferInfo, PrimaryAutoCommandBuffer}; // Dynamic shader compilation
use vulkano::device::Queue;
use vulkano::image::SwapchainImage;
use vulkano::pipeline::graphics::input_assembly::InputAssemblyState;
use vulkano::pipeline::graphics::vertex_input::BuffersDefinition;
use vulkano::pipeline::graphics::viewport::{Viewport, ViewportState};
use vulkano::pipeline::GraphicsPipeline;
use vulkano::render_pass::{RenderPass, Subpass};
use vulkano::swapchain::{
    acquire_next_image, AcquireError, PresentInfo, Surface, SwapchainCreationError,
};
use vulkano::{
    buffer::{BufferUsage, CpuAccessibleBuffer},
    command_buffer::{
        AutoCommandBufferBuilder, CommandBufferUsage, RenderPassBeginInfo, SubpassContents,
    },
    descriptor_set::{PersistentDescriptorSet, WriteDescriptorSet},
    device::{
        physical::{PhysicalDevice, PhysicalDeviceType},
        Device, DeviceCreateInfo, DeviceExtensions, QueueCreateInfo,
    },
    format::Format,
    image::{view::ImageView, ImageDimensions, ImageUsage, StorageImage},
    instance::{Instance, InstanceCreateInfo},
    pipeline::{ComputePipeline, Pipeline, PipelineBindPoint},
    render_pass::{Framebuffer, FramebufferCreateInfo},
    shader::ShaderModule,
    swapchain::{SurfaceCapabilities, SurfaceInfo, Swapchain, SwapchainCreateInfo},
    sync::{self, FlushError, GpuFuture},
    VulkanLibrary,
};
use vulkano_win::VkSurfaceBuild;
use winit::window::Window;
use winit::{
    event::{ElementState, Event, VirtualKeyCode, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::WindowBuilder,
};
pub mod loggers;
use loggers::log_n_exit;
pub mod helper;
pub mod shader_sources;
use helper::helper_structures;

use crate::shader_sources::get_shadermodule_from_path;

fn main() {
    loggers::initialize();
    log::info!("Initializing engine");

    // Following tutorial code from here
    let library = VulkanLibrary::new()
        .unwrap_or_else(|_| log_n_exit("No local Vulkan library/DLL found".to_owned()));
    let required_extensions = vulkano_win::required_extensions(&library);
    let instance = Instance::new(
        library,
        InstanceCreateInfo {
            enabled_extensions: required_extensions,
            ..Default::default()
        },
    )
    .unwrap_or_else(|_| log_n_exit("failed to create instance".to_owned()));

    let device_extensions = DeviceExtensions {
        khr_swapchain: true,
        ..DeviceExtensions::empty()
    };

    let chosen_device: Arc<PhysicalDevice> = instance
        .enumerate_physical_devices()
        .unwrap()
        .filter(|p| p.supported_extensions().contains(&device_extensions))
        // Ranks all the types of devices, the bigger the number the less we want to use it
        .min_by_key(|p| match p.properties().device_type {
            PhysicalDeviceType::DiscreteGpu => 0,
            PhysicalDeviceType::IntegratedGpu => 1,
            PhysicalDeviceType::VirtualGpu => 2,
            PhysicalDeviceType::Cpu => 3,
            PhysicalDeviceType::Other => 4,
            _ => 5,
        })
        .unwrap_or_else(|| log_n_exit("No physical device has been found".to_owned()));

    log::info!(
        "Running on attached device {:?} type {:?} with {:?}Gbs memory",
        chosen_device.properties().device_name,
        chosen_device.properties().device_type,
        chosen_device.memory_properties().memory_heaps[0].size / 1_000_000_000u64,
    );

    let event_loop = EventLoop::new();
    let surface = WindowBuilder::new()
        .build_vk_surface(&event_loop, instance)
        .unwrap_or_else(|_| log_n_exit("Could not create application window".to_owned()));
    surface.window().set_maximized(true);

    let queue_families = chosen_device.queue_family_properties();
    // We gloss over all queue families
    for family in queue_families {
        log::debug!(
            "Found a queue family with {:?} queue(s)",
            family.queue_count
        );
    }

    let queue_fam_index = queue_families
        .iter()
        .enumerate()
        .position(|(_, q)| q.queue_flags.graphics)
        .unwrap_or_else(|| log_n_exit("No graphics compatible queue family".to_owned()))
        as u32;

    let (device, mut queues) = Device::new(
        // The device we shall connect to
        chosen_device.clone(), // Give them a copy because we're gonna need chosen_device along the way
        DeviceCreateInfo {
            enabled_extensions: device_extensions,

            queue_create_infos: vec![QueueCreateInfo {
                queue_family_index: queue_fam_index,
                ..QueueCreateInfo::default()
            }],
            ..DeviceCreateInfo::default()
        },
    )
    .unwrap_or_else(|_| log_n_exit("failed to create device".to_owned()));

    // We're gonna play with only one of the queues for the moment
    // In the future we'll need to use them all
    let queue = queues.next().unwrap();

    // <--------- Swapchain creation ------------>
    // The surface capabilities (window capabilities)
    let caps = chosen_device
        .surface_capabilities(&surface, SurfaceInfo::default())
        .unwrap_or_else(|_| log_n_exit("failed to get surface capabilities".to_owned()))
        as SurfaceCapabilities;
    // The dimensions we're going to draw in
    let dimensions = surface.window().inner_size();
    let composite_alpha = caps.supported_composite_alpha.iter().next().unwrap();
    let image_format = Some(
        chosen_device
            .surface_formats(&surface, SurfaceInfo::default())
            .unwrap()[0]
            .0, // Accesses tuple's first element
    );

    let (swapchain, swapchain_images) = Swapchain::new(
        device.clone(),
        surface.clone(),
        SwapchainCreateInfo {
            min_image_count: caps.min_image_count + 1,
            image_format,
            image_extent: dimensions.into(),
            image_usage: ImageUsage {
                color_attachment: true, // What the images are going to be used for
                ..ImageUsage::default()
            },
            composite_alpha,
            ..SwapchainCreateInfo::default()
        },
    )
    .unwrap();

    //let mut compiler = shaderc::Compiler::new().unwrap_or_else(||"Could not create the ShaderCompiler!");

    // ---------> Swapchain creation <------------

    /* <--------- Buffer tests ------------>
    let data: i32 = 12;
    let buffer = CpuAccessibleBuffer::from_data(
        device.clone(),
        BufferUsage {
            uniform_buffer: true,
            ..BufferUsage::default()
        },
        false,
        data,
    )
    .unwrap_or_else(||"failed to create buffer");
    #[repr(C)]
    #[derive(Default, Copy, Clone, Zeroable, Pod)]
    struct MyStruct {
        a: u32,
        b: u32,
    }
    let data = MyStruct { a: 5, b: 69 };

    let data_buffer = CpuAccessibleBuffer::from_data(
        device.clone(),
        BufferUsage {
            uniform_buffer: true,
            ..BufferUsage::default()
        },
        false,
        data,
    )
    .unwrap_or_else(||"failed to create buffer");

    let mut content = data_buffer.write().unwrap();
    content.a = 69;
    content.b *= 101;

    let iter = (0..128).map(|_| 5u8);
    let iter_buffer = CpuAccessibleBuffer::from_iter(
        device.clone(),
        BufferUsage {
            uniform_buffer: true,
            ..BufferUsage::default()
        },
        false,
        iter,
    )
    .unwrap_or_else(||"failed to create buffer");
    let mut content_iter = iter_buffer.write().unwrap();
    for value in content_iter.iter_mut() {
        *value += 10u8;
    }

    println!("{:?}", content_iter.iter().next().unwrap());

    Command buffer introduction, copying a buffer to another buffer
    let source_content: Vec<i32> = (0..64).collect();
    let source = CpuAccessibleBuffer::from_iter(
        device.clone(),
        BufferUsage {
            transfer_src: true,
            ..BufferUsage::default()
        },
        false,
        source_content,
    )
    .unwrap_or_else(||"failed to create buffer");

    let destination_content: Vec<i32> = (0..64).map(|_| 0).collect();
    let destination = CpuAccessibleBuffer::from_iter(
        device.clone(),
        BufferUsage {
            transfer_dst: true,
            ..BufferUsage::default()
        },
        false,
        destination_content,
    )
    .unwrap_or_else(||"failed to create buffer");

    // Create the command buffer so we can execute stuff on GPU
    let mut builder = AutoCommandBufferBuilder::primary(
        device.clone(),
        queue_fam_index,
        CommandBufferUsage::MultipleSubmit,
    )
    .unwrap();

    // This builder has lots of commands! Need to check them out
    builder
        .copy_buffer(CopyBufferInfo::buffers(source.clone(), destination.clone()))
        .unwrap();

    let command_buffer = builder.build().unwrap();

    let future = sync::now(device.clone())
        .then_execute(queue.clone(), command_buffer)
        .unwrap()
        .then_signal_fence_and_flush() // same as signal fence, and then flush ->
        .unwrap();
    //a fence is a way of telling the GPU to signal us back after the execution finishes
    // it has a special method called "wait"
    future.wait(None).unwrap();
    // Afterwards, the destination is now safe to read from
    let src_content = source.read().unwrap();
    let destination_content = destination.read().unwrap();

    assert_eq!(&*src_content, &*destination_content);

    // ---------> Buffer tests <------------*/

    // <--------- Compute pipeline ----------->
    /*
    let data_iter = 0..65536;
    let data_buffer = CpuAccessibleBuffer::from_iter(
        device.clone(),
        BufferUsage {
            storage_buffer: true,
            ..BufferUsage::default()
        },
        false,
        data_iter,
    )
    .unwrap_or_else(|_| log_n_exit("failed to create data buffer".to_owned()));
    // let shader = ShaderSources::TESTComputeShader::load(device.clone())
    //     .unwrap_or_else(||"failed to create the shader module");

    let cs = {
        unsafe {
            ShaderModule::from_words(
                device.clone(),
                &ShaderSources::compile_to_spirv(
                    "src/shaders/compute_shader.glsl",
                    shaderc::ShaderKind::Compute,
                    "main",
                ),
            )
            .unwrap_or_else(|_| log_n_exit("Could not read the compiled shader".to_owned()))
        }
    };

    let compute_pipeline = ComputePipeline::new(
        device.clone(),
        cs.entry_point("main").unwrap(),
        &(),
        None,
        |_| {},
    )
    .unwrap_or_else(|_| log_n_exit("failed to create compute pipeline".to_owned()));
    */
    // -- Set binding layouts
    // A descriptor or array of descriptors is assigned to a binding, and bindings are grouped into descriptor sets.
    // The layout(set = 0, binding = 0) attribute in the GLSL code indicates that this descriptor is assigned to
    // binding 0 in the set 0. Binding indices and set indices are 0-based.
    /*
    let layout = compute_pipeline.layout().set_layouts().get(0).unwrap();
    let set = PersistentDescriptorSet::new(
        layout.clone(),
        [WriteDescriptorSet::buffer(0, data_buffer.clone())], // 0 is the binding
    )
    .unwrap();

    let mut builder = AutoCommandBufferBuilder::primary(
        device.clone(),
        queue_fam_index,
        CommandBufferUsage::OneTimeSubmit,
    )
    .unwrap_or_else(|_| log_n_exit("Could not create command buffer builder".to_owned()));

    builder
        .bind_pipeline_compute(compute_pipeline.clone())
        .bind_descriptor_sets(
            PipelineBindPoint::Compute,
            compute_pipeline.layout().clone(),
            0, // Index of our set
            set,
        )
        .dispatch([1024, 1, 1])
        .unwrap();

    let command_buffer = builder.build().unwrap();
    let now = Instant::now();
    let future = sync::now(device.clone())
        .then_execute(queue.clone(), command_buffer)
        .unwrap()
        .then_signal_fence_and_flush()
        .unwrap();
    future.wait(None).unwrap();
    let content = data_buffer.read().unwrap();
    log::debug!("Compute took: {}ms", now.elapsed().as_nanos() as f32 / 1e+6);
    for (n, val) in content.iter().enumerate() {
        if n > 50 {
            break;
        }
        println!("{}", *val);
    }*/
    // ---------> Compute pipeline <------------

    // <--------- Using Images -------------->
    compute_mandlebrot_image(device.clone(), queue.clone());
    // ---------> Using Images <--------------

    // <--------- Graphics Pipeline -------------->
    // graphics_pipeline_triangle(
    //     device.clone(),
    //     surface.clone(),
    //     swapchain.clone(),
    //     &swapchain_images,
    //     queue.clone(),
    // );
    // ---------> Graphics Pipeline <--------------

    handle_event_loop(
        event_loop,
        device.clone(),
        queue.clone(),
        swapchain,
        swapchain_images.clone(),
        surface.clone(),
    );
}

fn graphics_pipeline_triangle(
    device: Arc<Device>,
    surface: Arc<Surface<Window>>,
    swapchain: Arc<Swapchain<Window>>,
    images: &Vec<Arc<SwapchainImage<Window>>>,
    queue: Arc<Queue>,
) {
    log::info!("Creating rendering pipeline for triangle example");

    let vertex_buffer = get_triangle_vertex_buffer(device.clone());

    // Get the vertex shader and the fragment shader
    let vs = get_shadermodule_from_path(
        device.clone(),
        "src/shaders/TriangleExample/triangle.vert",
        shaderc::ShaderKind::Vertex,
        "main",
    );

    let fs = get_shadermodule_from_path(
        device.clone(),
        "src/shaders/TriangleExample/triangle.frag",
        shaderc::ShaderKind::Fragment,
        "main",
    );

    // Create a render pass object
    // It designates the "rendering mode" we have to enter before we can add drawing commands to a command buffer.
    // It also designates a kind of object that describes this rendering mode.
    let render_pass = get_render_pass(device.clone(), &swapchain);

    // Creating the buffer for the image
    // let image = StorageImage::new(
    //     device.clone(),
    //     ImageDimensions::Dim2d {
    //         width: 1024,
    //         height: 1024,
    //         array_layers: 1,
    //     },
    //     Format::R8G8B8A8_UNORM, // unsigned normalized, value in memory is stored as a float!
    //     Some(queue_index),
    // )
    // .unwrap_or_else(|_| log_n_exit("Could not create image".to_owned()));
    // // Creating the FrameBuffer
    // let view = ImageView::new_default(image.clone()).unwrap();
    let framebuffers = get_framebuffers(&images, render_pass.clone());
    //Framebuffer::new(
    //     render_pass.clone(),
    //     FramebufferCreateInfo {
    //         attachments: vec![view],
    //         ..FramebufferCreateInfo::default()
    //     },
    // )
    // .unwrap_or_else(|_| log_n_exit("Can't create the framebuffer for triangle example".to_owned()));

    /* <--------------- Entering the drawing mode --------------->*/

    // Creating the graphics pipeline
    // We need a viewport for the pipeline
    let viewport = Viewport {
        origin: [0.0, 0.0],
        dimensions: surface.window().inner_size().into(),
        depth_range: 0.0..1.0,
    };
    let pipeline = get_pipeline(device.clone(), vs, fs, render_pass.clone(), viewport);

    let command_buffers = get_command_buffers(
        &device.clone(),
        &queue.clone(),
        &pipeline,
        &framebuffers,
        &vertex_buffer,
    );

    // Creating the command to send to GPU
    /*let mut builder = AutoCommandBufferBuilder::primary(
        device.clone(),
        queue_index,
        CommandBufferUsage::OneTimeSubmit,
    )
    .unwrap_or_else(|_| log_n_exit("Could not create command buffer builder".to_owned()));

    // The image buffer to save on the disk
    let image_buf = CpuAccessibleBuffer::from_iter(
        device.clone(),
        BufferUsage {
            transfer_dst: true,
            ..BufferUsage::default()
        },
        false,
        (0..1024 * 1024 * 4).map(|_| 0u8),
    )
    .unwrap_or_else(|_| log_n_exit("Could not create buffer".to_owned()));

    builder
        .begin_render_pass(
            RenderPassBeginInfo {
                clear_values: vec![Some([0.0, 0.0, 1.0, 1.0].into())],
                ..RenderPassBeginInfo::framebuffer(framebuffer.clone())
            },
            SubpassContents::Inline,
        )
        .unwrap()
        .bind_pipeline_graphics(pipeline.clone())
        .bind_vertex_buffers(0, vertex_buffer)
        .draw(3, 1, 0, 0) // 3 is the number of vertices, 1 is the number of instances
        .unwrap()
        .draw(3, 1, 3, 0)
        .unwrap()
        .end_render_pass()
        .unwrap()
        .copy_image_to_buffer(CopyImageToBufferInfo::image_buffer(
            image,
            image_buf.clone(),
        ))
        .unwrap();
    // If you wanted to draw multiple objects,
    // the most straight-forward method is to call draw() multiple time in a row.

    let command_buffer = builder.build().unwrap(); */

    let future = sync::now(device.clone())
        .then_execute(queue.clone(), command_buffers[0].clone())
        .unwrap()
        .then_swapchain_present(
            queue.clone(),
            PresentInfo {
                index: 0,
                ..PresentInfo::swapchain(swapchain.clone())
            },
        )
        .then_signal_fence_and_flush()
        .unwrap();

    // let future = sync::now(device.clone())
    //     .then_execute(queue.clone(), command_buffer)
    //     .unwrap()
    //     .then_signal_fence_and_flush()
    //     .unwrap();
    future.wait(None).unwrap();

    // let buffer_content = image_buf.read().unwrap();
    // let img = ImageBuffer::<Rgba<u8>, _>::from_raw(1024, 1024, &buffer_content[..]).unwrap();
    // img.save("triangle.png")
    //     .unwrap_or_else(|_| log_n_exit("Could not save triangle image".to_owned()));

    log::info!("Finished the render passes for triangle");
}

fn get_triangle_vertex_buffer(
    device: Arc<Device>,
) -> Arc<CpuAccessibleBuffer<[helper_structures::Vertex]>> {
    let vert1 = helper_structures::Vertex {
        position: [-0.5, -0.5, 0.0],
    };
    let vert2 = helper_structures::Vertex {
        position: [0.0, 0.5, 0.0],
    };
    let vert3 = helper_structures::Vertex {
        position: [0.5, -0.25, 0.0],
    };

    let vert11 = helper_structures::Vertex {
        position: [-0.5, -0.75, 0.0],
    };

    let vert12 = helper_structures::Vertex {
        position: [0.5, -0.4, 0.0],
    };
    let vert13 = helper_structures::Vertex {
        position: [1.0, -1.0, 0.0],
    };

    CpuAccessibleBuffer::from_iter(
        device.clone(),
        BufferUsage {
            vertex_buffer: true,
            ..BufferUsage::default()
        },
        false,
        vec![vert1, vert2, vert3, vert11, vert12, vert13].into_iter(),
    )
    .unwrap_or_else(|_| log_n_exit("Cannot create vertex buffer".to_owned()))
}

/**
Uses a compute shader on the GPU to
create a mandlebrot set that it saves to an image called "image.png" in the root folder
 */
fn compute_mandlebrot_image(device: Arc<Device>, queue: Arc<Queue>) {
    // Images are like buffers, but not quite, they don't have readable/writable memory from the CPU, only the GPU can write and read from them
    let image = StorageImage::new(
        device.clone(),
        ImageDimensions::Dim2d {
            width: 1024,
            height: 1024,
            array_layers: 1,
        },
        Format::R8G8B8A8_UNORM, // unsigned normalized, value in memory is stored as a float!
        Some(queue.queue_family_index()),
    )
    .unwrap_or_else(|_| log_n_exit("Could not create image".to_owned()));

    let view = ImageView::new_default(image.clone()).unwrap();

    let cs_mandlebrot = {
        unsafe {
            ShaderModule::from_words(
                device.clone(),
                &shader_sources::compile_to_spirv(
                    "src/shaders/mandlebrot_compute.comp",
                    shaderc::ShaderKind::Compute,
                    "main",
                ),
            )
            .unwrap_or_else(|_| log_n_exit("Could not read the compiled shader".to_owned()))
        }
    };

    let compute_pipeline = ComputePipeline::new(
        device.clone(),
        cs_mandlebrot.entry_point("main").unwrap(),
        &(),
        None,
        |_| {},
    )
    .unwrap();

    let layout = compute_pipeline.layout().set_layouts().get(0).unwrap();
    let set = PersistentDescriptorSet::new(
        layout.clone(),
        [WriteDescriptorSet::image_view(0, view.clone())],
    )
    .unwrap_or_else(|_| log_n_exit("Could not create descriptor set".to_owned()));

    // Create the command to tell the GPU to draw on our image
    let mut builder = AutoCommandBufferBuilder::primary(
        device.clone(),
        queue.queue_family_index(),
        CommandBufferUsage::OneTimeSubmit,
    )
    .unwrap_or_else(|_| log_n_exit("Could not create command buffer builder".to_owned()));

    let image_buf = CpuAccessibleBuffer::from_iter(
        device.clone(),
        BufferUsage {
            transfer_dst: true,
            ..BufferUsage::default()
        },
        false,
        (0..1024 * 1024 * 4).map(|_| 0u8),
    )
    .unwrap_or_else(|_| log_n_exit("Could not create buffer".to_owned()));

    log::info!("Declaring the pipeline...");

    // This tells the GPU to "clear the image" and fill it with a solid color
    builder
        .bind_pipeline_compute(compute_pipeline.clone())
        .bind_descriptor_sets(
            PipelineBindPoint::Compute,
            compute_pipeline.layout().clone(),
            0,
            set,
        )
        .dispatch([1024 / 8, 1024 / 8, 1])
        .unwrap()
        .copy_image_to_buffer(CopyImageToBufferInfo::image_buffer(
            image.clone(),
            image_buf.clone(),
        ))
        .unwrap();

    log::info!("Building the pipeline...");

    let command_buffer = builder
        .build()
        .unwrap_or_else(|_| log_n_exit("Could not execute command for image".to_owned()));

    let future = sync::now(device.clone())
        .then_execute(queue.clone(), command_buffer)
        .unwrap()
        .then_signal_fence_and_flush()
        .unwrap();

    log::info!("Waiting for the result...");
    future.wait(None).unwrap();

    let buf_content = image_buf.read().unwrap();
    let image = ImageBuffer::<Rgba<u8>, _>::from_raw(1024, 1024, buf_content).unwrap();
    log::info!("Saving the result...");
    image
        .save("image.png")
        .unwrap_or_else(|_| log_n_exit("Could not save image!".to_owned()));

    log::info!("Mandlebrot image created with success");
}

fn get_render_pass(device: Arc<Device>, swapchain: &Arc<Swapchain<Window>>) -> Arc<RenderPass> {
    vulkano::single_pass_renderpass!(
        device.clone(),
        attachments: {
            color: {
                load: Clear,  // Clears the image (fills it with a solid color) when entering the draw pass
                store: Store, // Tell GPU to store output of draw command (we might have cases where we use "DontCare")
                format: swapchain.image_format(),
                samples: 1,
            }
        },
        pass: {
            color: [color],
            depth_stencil: {}
        }
    )
    .unwrap_or_else(|_| log_n_exit("Could not create single pass renderpass".to_owned()))
}

fn get_pipeline(
    device: Arc<Device>,
    vs: Arc<ShaderModule>,
    fs: Arc<ShaderModule>,
    render_pass: Arc<RenderPass>,
    viewport: Viewport,
) -> Arc<GraphicsPipeline> {
    GraphicsPipeline::start()
        .vertex_input_state(BuffersDefinition::new().vertex::<helper_structures::Vertex>())
        .vertex_shader(vs.entry_point("main").unwrap(), ())
        .input_assembly_state(InputAssemblyState::new())
        .viewport_state(ViewportState::viewport_fixed_scissor_irrelevant([viewport]))
        .fragment_shader(fs.entry_point("main").unwrap(), ())
        .render_pass(Subpass::from(render_pass, 0).unwrap())
        .build(device)
        .unwrap()
}
/** Creates the framebuffers out of a swapchain
 */
fn get_framebuffers(
    images: &[Arc<SwapchainImage<Window>>],
    render_pass: Arc<RenderPass>,
) -> Vec<Arc<Framebuffer>> {
    images
        .iter()
        .map(|image| {
            let view = ImageView::new_default(image.clone()).unwrap();
            Framebuffer::new(
                render_pass.clone(),
                FramebufferCreateInfo {
                    attachments: vec![view],
                    ..FramebufferCreateInfo::default()
                },
            )
            .unwrap()
        })
        .collect::<Vec<_>>()
}

fn get_command_buffers(
    device: &Arc<Device>,
    queue: &Arc<Queue>,
    pipeline: &Arc<GraphicsPipeline>,
    framebuffers: &Vec<Arc<Framebuffer>>,
    vertex_buffer: &Arc<CpuAccessibleBuffer<[helper_structures::Vertex]>>,
) -> Vec<Arc<PrimaryAutoCommandBuffer>> {
    framebuffers
        .iter()
        .map(|framebuffer| {
            let mut builder = AutoCommandBufferBuilder::primary(
                device.clone(),
                queue.queue_family_index(),
                CommandBufferUsage::MultipleSubmit, // don't forget to write the correct buffer usage
            )
            .unwrap();

            builder
                .begin_render_pass(
                    RenderPassBeginInfo {
                        clear_values: vec![Some([0.1, 0.1, 0.1, 1.0].into())],
                        ..RenderPassBeginInfo::framebuffer(framebuffer.clone())
                    },
                    SubpassContents::Inline,
                )
                .unwrap()
                .bind_pipeline_graphics(pipeline.clone())
                .bind_vertex_buffers(0, vertex_buffer.clone())
                .draw(vertex_buffer.len() as u32, 1, 0, 0)
                .unwrap()
                .end_render_pass()
                .unwrap();

            Arc::new(builder.build().unwrap())
        })
        .collect()
}

/**
 * Handles all the engine main window event loop, this includes redrawings, keyboard inputs, resizing of windows...
 */
fn handle_event_loop(
    event_loop: EventLoop<()>,
    device: Arc<Device>,
    queue: Arc<Queue>,
    mut swapchain: Arc<Swapchain<Window>>,
    images: Vec<Arc<SwapchainImage<Window>>>,
    surface: Arc<Surface<Window>>,
) {
    let mut recreate_swapchain = false; // Tells us if we need to recreate the swapchain, helpful for resizing of the window

    let render_pass = get_render_pass(device.clone(), &swapchain.clone());
    let mut framebuffers = get_framebuffers(&images, render_pass.clone());

    let mut vert1 = helper_structures::Vertex {
        position: [-0.5, -0.5, 0.0],
    };
    let mut vert2 = helper_structures::Vertex {
        position: [0.0, 0.5, 0.0],
    };
    let mut vert3 = helper_structures::Vertex {
        position: [0.5, -0.25, 0.0],
    };

    let vert11 = helper_structures::Vertex {
        position: [-0.5, -0.75, 0.0],
    };

    let vert12 = helper_structures::Vertex {
        position: [0.5, -0.4, 0.0],
    };
    let vert13 = helper_structures::Vertex {
        position: [1.0, -1.0, 0.0],
    };

    let mut vertex_buffer = CpuAccessibleBuffer::from_iter(
        device.clone(),
        BufferUsage {
            vertex_buffer: true,
            ..BufferUsage::default()
        },
        false,
        vec![vert1, vert2, vert3, vert11, vert12, vert13].into_iter(),
    )
    .unwrap_or_else(|_| log_n_exit("Cannot create vertex buffer".to_owned()));

    //let vertex_buffer = get_triangle_vertex_buffer(device.clone());

    let vs = get_shadermodule_from_path(
        device.clone(),
        "src/shaders/TriangleExample/triangle.vert",
        shaderc::ShaderKind::Vertex,
        "main",
    );

    let fs = get_shadermodule_from_path(
        device.clone(),
        "src/shaders/TriangleExample/triangle.frag",
        shaderc::ShaderKind::Fragment,
        "main",
    );

    let mut viewport = Viewport {
        origin: [0.0, 0.0],
        dimensions: surface.window().inner_size().into(),
        depth_range: 0.0..1.0,
    };

    let mut pipeline = get_pipeline(
        device.clone(),
        vs.clone(),
        fs.clone(),
        render_pass.clone(),
        viewport.clone(),
    );

    let mut command_buffers =
        get_command_buffers(&device, &queue, &pipeline, &framebuffers, &vertex_buffer);

    let mut previous_frame_end = Some(sync::now(device.clone()).boxed());

    let mut now = Instant::now();
    let mut deltaTime = 0.0;
    event_loop.run(move |event, _, control_flow| match event {
        Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } => {
            *control_flow = ControlFlow::ExitWithCode(0); // Window exits with success
        }
        Event::WindowEvent {
            event: WindowEvent::KeyboardInput { input, .. },
            ..
        } => match input.virtual_keycode {
            Some(key_value) => {
                if key_value == VirtualKeyCode::A && input.state == ElementState::Pressed {
                    vert1.position[0] -= 0.01 * deltaTime;
                    vert2.position[0] -= 0.01 * deltaTime;
                    vert3.position[0] -= 0.01 * deltaTime;
                }
                vertex_buffer = CpuAccessibleBuffer::from_iter(
                    device.clone(),
                    BufferUsage {
                        vertex_buffer: true,
                        ..BufferUsage::default()
                    },
                    false,
                    vec![vert1, vert2, vert3, vert11, vert12, vert13].into_iter(),
                )
                .unwrap_or_else(|_| log_n_exit("Cannot create vertex buffer".to_owned()));
                process_key_press(key_value, input.state);
            }
            None => (),
        },
        Event::WindowEvent {
            event: WindowEvent::Resized(_),
            ..
        } => {
            recreate_swapchain = true;
        }
        Event::RedrawEventsCleared => {
            // Cleanup, this is executed after MainEventsCleared
        }
        Event::MainEventsCleared => {
            // Delta time calculation (time between frames)
            deltaTime = now.elapsed().as_nanos() as f32 / 1e+6;
            now = Instant::now();

            let dimensions = surface.window().inner_size();
            if dimensions.width == 0 || dimensions.height == 0 {
                return;
            }

            previous_frame_end.as_mut().unwrap().cleanup_finished();

            if recreate_swapchain {
                // Use new dimensions of the window
                let (new_swapchain, new_images) = match swapchain.recreate(SwapchainCreateInfo {
                    image_extent: dimensions.into(),
                    ..swapchain.create_info()
                }) {
                    Ok(r) => r,
                    Err(SwapchainCreationError::ImageExtentNotSupported { .. }) => return,
                    Err(e) => log_n_exit(format!("Failed to recreate swapchain {:?}", e)),
                };

                swapchain = new_swapchain;
                framebuffers = get_framebuffers(&new_images.clone(), render_pass.clone());

                // <----------- This scales the image to the application size always! ----------->
                //                      Check if this is desired behaviour!
                viewport = Viewport {
                    origin: [0.0, 0.0],
                    dimensions: surface.window().inner_size().into(),
                    depth_range: 0.0..1.0,
                };

                pipeline = get_pipeline(
                    device.clone(),
                    vs.clone(),
                    fs.clone(),
                    render_pass.clone(),
                    viewport.clone(),
                );
                // -----------> This scales the image to the application size always! <-----------

                recreate_swapchain = false;
            }

            let (image_num, suboptimal, acquire_future) =
                match acquire_next_image(swapchain.clone(), None) {
                    Ok(r) => r,
                    Err(AcquireError::OutOfDate) => {
                        recreate_swapchain = true;
                        return;
                    }
                    Err(e) => log_n_exit(format!("Failed to acquire next image: {:?}", e)),
                };

            if suboptimal {
                recreate_swapchain = true;
            }

            let command_buffer =
                get_command_buffers(&device, &queue, &pipeline, &framebuffers, &vertex_buffer)
                    [image_num]
                    .clone();

            let future = previous_frame_end
                .take()
                .unwrap()
                .join(acquire_future)
                .then_execute(queue.clone(), command_buffer)
                .unwrap()
                .then_swapchain_present(
                    queue.clone(),
                    PresentInfo {
                        index: image_num,
                        ..PresentInfo::swapchain(swapchain.clone())
                    },
                )
                .then_signal_fence_and_flush();

            match future {
                Ok(future) => {
                    previous_frame_end = Some(future.boxed());
                }
                Err(FlushError::OutOfDate) => {
                    recreate_swapchain = true;
                    previous_frame_end = Some(sync::now(device.clone()).boxed());
                }
                Err(e) => {
                    log::error!("Failed to flush future: {:?}", e);
                    previous_frame_end = Some(sync::now(device.clone()).boxed());
                }
            }
        }
        _ => (),
    });
}

// Handle the keyboard inputs from the window
fn process_key_press(key: VirtualKeyCode, state: ElementState) {
    println!("{:?} - {:?}", key, state);
}
