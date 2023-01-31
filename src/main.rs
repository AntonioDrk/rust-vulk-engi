use bytemuck::{Pod, Zeroable};
use shaderc; // Dynamic shader compilation
use std::sync::Arc;
use std::time::{Duration, Instant};
use vulkano::{
    buffer::{BufferUsage, CpuAccessibleBuffer},
    command_buffer::{AutoCommandBufferBuilder, CommandBufferUsage, CopyBufferInfo},
    descriptor_set::{PersistentDescriptorSet, WriteDescriptorSet},
    device::{
        physical::{PhysicalDevice, PhysicalDeviceType},
        Device, DeviceCreateInfo, DeviceExtensions, QueueCreateInfo,
    },
    image::{swapchain, ImageUsage},
    instance::{Instance, InstanceCreateInfo},
    pipeline::{compute, ComputePipeline, Pipeline, PipelineBindPoint},
    shader::{self, ShaderModule},
    swapchain::{
        acquire_next_image, FullScreenExclusive, PresentInfo, Surface, SurfaceCapabilities,
        SurfaceInfo, Swapchain, SwapchainCreateInfo, SwapchainCreationError,
    },
    sync::{self, GpuFuture},
    VulkanLibrary,
};
use vulkano_win::VkSurfaceBuild;
use winit::{
    event::{ElementState, Event, VirtualKeyCode, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::{Fullscreen, WindowBuilder},
};
pub mod Loggers;
mod loggers;
use Loggers::log_n_exit;
pub mod ShaderSources;

fn main() {
    Loggers::initialize();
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

    let (swapchain, images) = Swapchain::new(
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

    // <--------- Buffer tests ------------>
    // let data: i32 = 12;
    // let buffer = CpuAccessibleBuffer::from_data(
    //     device.clone(),
    //     BufferUsage {
    //         uniform_buffer: true,
    //         ..BufferUsage::default()
    //     },
    //     false,
    //     data,
    // )
    // .unwrap_or_else(||"failed to create buffer");
    // #[repr(C)]
    // #[derive(Default, Copy, Clone, Zeroable, Pod)]
    // struct MyStruct {
    //     a: u32,
    //     b: u32,
    // }
    // let data = MyStruct { a: 5, b: 69 };

    // let data_buffer = CpuAccessibleBuffer::from_data(
    //     device.clone(),
    //     BufferUsage {
    //         uniform_buffer: true,
    //         ..BufferUsage::default()
    //     },
    //     false,
    //     data,
    // )
    // .unwrap_or_else(||"failed to create buffer");

    // let mut content = data_buffer.write().unwrap();
    // content.a = 69;
    // content.b *= 101;

    // let iter = (0..128).map(|_| 5u8);
    // let iter_buffer = CpuAccessibleBuffer::from_iter(
    //     device.clone(),
    //     BufferUsage {
    //         uniform_buffer: true,
    //         ..BufferUsage::default()
    //     },
    //     false,
    //     iter,
    // )
    // .unwrap_or_else(||"failed to create buffer");
    // let mut content_iter = iter_buffer.write().unwrap();
    // for value in content_iter.iter_mut() {
    //     *value += 10u8;
    // }

    // println!("{:?}", content_iter.iter().next().unwrap());

    // Command buffer introduction, copying a buffer to another buffer
    // let source_content: Vec<i32> = (0..64).collect();
    // let source = CpuAccessibleBuffer::from_iter(
    //     device.clone(),
    //     BufferUsage {
    //         transfer_src: true,
    //         ..BufferUsage::default()
    //     },
    //     false,
    //     source_content,
    // )
    // .unwrap_or_else(||"failed to create buffer");

    // let destination_content: Vec<i32> = (0..64).map(|_| 0).collect();
    // let destination = CpuAccessibleBuffer::from_iter(
    //     device.clone(),
    //     BufferUsage {
    //         transfer_dst: true,
    //         ..BufferUsage::default()
    //     },
    //     false,
    //     destination_content,
    // )
    // .unwrap_or_else(||"failed to create buffer");

    // // Create the command buffer so we can execute stuff on GPU
    // let mut builder = AutoCommandBufferBuilder::primary(
    //     device.clone(),
    //     queue_fam_index,
    //     CommandBufferUsage::MultipleSubmit,
    // )
    // .unwrap();

    // // This builder has lots of commands! Need to check them out
    // builder
    //     .copy_buffer(CopyBufferInfo::buffers(source.clone(), destination.clone()))
    //     .unwrap();

    // let command_buffer = builder.build().unwrap();

    // let future = sync::now(device.clone())
    //     .then_execute(queue.clone(), command_buffer)
    //     .unwrap()
    //     .then_signal_fence_and_flush() // same as signal fence, and then flush ->
    //     .unwrap();
    // //a fence is a way of telling the GPU to signal us back after the execution finishes
    // // it has a special method called "wait"
    // future.wait(None).unwrap();
    // // Afterwards, the destination is now safe to read from
    // let src_content = source.read().unwrap();
    // let destination_content = destination.read().unwrap();

    // assert_eq!(&*src_content, &*destination_content);
    // ---------> Buffer tests <------------

    // <--------- Compute pipeline ----------->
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

    // -- Set binding layouts
    // A descriptor or array of descriptors is assigned to a binding, and bindings are grouped into descriptor sets.
    // The layout(set = 0, binding = 0) attribute in the GLSL code indicates that this descriptor is assigned to
    // binding 0 in the set 0. Binding indices and set indices are 0-based.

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
    }

    // ---------> Compute pipeline <------------
    handle_event_loop(event_loop);
}

/**
 * Handles all the engine main window event loop, this includes redrawings, keyboard inputs, resizing of windows...
 */
fn handle_event_loop(event_loop: EventLoop<()>) {
    let mut recreate_swapchain = false; // Tells us if we need to recreate the swapchain, helpful for resizing of the window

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
            Some(key_value) => process_key_press(key_value, input.state),
            None => (),
        },
        Event::WindowEvent {
            event: WindowEvent::Resized(_),
            ..
        } => {
            recreate_swapchain = true;
        }
        Event::RedrawEventsCleared => {
            draw_frame(recreate_swapchain);
        }
        _ => (),
    });
}

fn draw_frame(recreate_swapchain: bool) {
    if recreate_swapchain {
        //
    }
}

// Handle the keyboard inputs from the window
fn process_key_press(key: VirtualKeyCode, state: ElementState) {
    println!("{:?} - {:?}", key, state);
}
