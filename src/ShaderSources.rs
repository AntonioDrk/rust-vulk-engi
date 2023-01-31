use std::{fs::File, io::Read};

use crate::Loggers;
//pub fn ListOfCompiledShaders() {}

pub fn compile_to_spirv(src: &str, kind: shaderc::ShaderKind, entry_point_name: &str) -> Vec<u32> {
    let mut f = File::open(src)
        .unwrap_or_else(|_| Loggers::log_n_exit(format!("Could not open file {}", src)));
    let mut glsl = String::new();

    f.read_to_string(&mut glsl)
        .unwrap_or_else(|_| Loggers::log_n_exit(format!("Could not open file {}", src)));

    let compiler = shaderc::Compiler::new().unwrap();
    let mut options = shaderc::CompileOptions::new().unwrap();
    // Sets the entrypoint of the macro in the compiler
    options.add_macro_definition("EP", Some(entry_point_name));

    compiler
        .compile_into_spirv(&glsl, kind, src, entry_point_name, Some(&options))
        .unwrap_or_else(|_| {
            Loggers::log_n_exit("Could not compile glsl shader to spriv".to_owned())
        })
        .as_binary()
        .to_vec()
}
