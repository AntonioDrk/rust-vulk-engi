use std::sync::Arc;
use vulkano::device::physical::PhysicalDevice;
use vulkano::instance::{Instance, InstanceCreateInfo};
use vulkano::VulkanLibrary;
use vulkano_win::VkSurfaceBuild;
use winit::event::{ElementState, Event, VirtualKeyCode, WindowEvent};
use winit::event_loop::{ControlFlow, EventLoop};
use winit::window::WindowBuilder;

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

    // Rust Tip: We use the consumers of "instance" here so that the "surface" variable can borrow it afterwards and no one else does anything with it afterwards
    let mut physical = instance.enumerate_physical_devices();
    for physical_device in instance.enumerate_physical_devices().unwrap() {
        let casted_device = physical_device as Arc<PhysicalDevice>;
        println!(
            "Found the attached device {:?} with {:?}Gbs memory",
            casted_device.properties().device_name,
            casted_device.memory_properties().memory_heaps[0].size / 1_000_000_000u64
        );
    }

    let event_loop = EventLoop::new();
    let surface = WindowBuilder::new()
        .build_vk_surface(&event_loop, instance)
        .expect("Could not create application window");
    surface.window().fullscreen();

    let physical_devices = physical
        .as_mut()
        .expect("could not enumerate devices")
        .next()
        .expect("no devices available");

    for family in physical_devices.queue_family_properties() {
        println!(
            "Found a queue family with {:?} queue(s)",
            family.queue_count
        );
    }

    handle_event_loop(event_loop);
}

/**
 * Handles all the input events of the main window!
 */
fn handle_event_loop(event_loop: EventLoop<()>) {
    event_loop.run(|event, _, control_flow| match event {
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
        _ => (),
    });
}

// Handle the keyboard inputs from the window
fn process_key_press(key: VirtualKeyCode, state: ElementState) {
    println!("{:?} - {:?}", key, state);
}
