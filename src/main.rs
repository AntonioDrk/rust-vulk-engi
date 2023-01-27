use bytemuck::{Pod, Zeroable};
use std::sync::Arc;
use vulkano::{
    buffer::{BufferUsage, CpuAccessibleBuffer},
    device::{
        physical::{PhysicalDevice, PhysicalDeviceType},
        Device, DeviceCreateInfo, DeviceExtensions, QueueCreateInfo,
    },
    image::{swapchain, ImageUsage},
    instance::{Instance, InstanceCreateInfo},
    swapchain::{
        acquire_next_image, FullScreenExclusive, PresentInfo, Surface, SurfaceCapabilities,
        SurfaceInfo, Swapchain, SwapchainCreateInfo, SwapchainCreationError,
    },
    VulkanLibrary,
};
use vulkano_win::VkSurfaceBuild;
use winit::{
    event::{ElementState, Event, VirtualKeyCode, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::{Fullscreen, WindowBuilder},
};

fn main() {
    println!("Initializing engine");

    // Following tutorial code from here
    let library = VulkanLibrary::new().expect("No local Vulkan library/DLL");
    let required_extensions = vulkano_win::required_extensions(&library);
    let instance = Instance::new(
        library,
        InstanceCreateInfo {
            enabled_extensions: required_extensions,
            ..Default::default()
        },
    )
    .expect("failed to create instance");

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
        .expect("No physical device found for rendering");

    println!(
        "Running on attached device {:?} type {:?} with {:?}Gbs memory",
        chosen_device.properties().device_name,
        chosen_device.properties().device_type,
        chosen_device.memory_properties().memory_heaps[0].size / 1_000_000_000u64,
    );

    let event_loop = EventLoop::new();
    let surface = WindowBuilder::new()
        .build_vk_surface(&event_loop, instance)
        .expect("Could not create application window");
    surface.window().set_maximized(true);

    let queue_families = chosen_device.queue_family_properties();
    // We gloss over all queue families
    for family in queue_families {
        println!(
            "Found a queue family with {:?} queue(s)",
            family.queue_count
        );
    }

    let queue_fam_index = queue_families
        .iter()
        .enumerate()
        .position(|(_, q)| q.queue_flags.graphics)
        .expect("No graphics compatible queue family") as u32;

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
    .expect("failed to create device");

    // We're gonna play with only one of the queues for the moment
    // In the future we'll need to use them all
    let queue = queues.next().unwrap();

    // <--------- Swapchain creation ------------>
    // The surface capabilities (window capabilities)
    let caps = chosen_device
        .surface_capabilities(&surface, SurfaceInfo::default())
        .expect("failed to get surface capabilities") as SurfaceCapabilities;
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

    // ---------> Swapchain creation <------------

    // <--------- Buffer creation ------------>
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
    // .expect("failed to create buffer");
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
    .unwrap();

    let mut content = data_buffer.write().unwrap();

    // ---------> Buffer creation <------------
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

fn draw_frame(recreate_swapchain: bool) {}

// Handle the keyboard inputs from the window
fn process_key_press(key: VirtualKeyCode, state: ElementState) {
    println!("{:?} - {:?}", key, state);
}
