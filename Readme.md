## Dependencies
### vulkano-shaders
    - choco install llvm ninja
    - Vulkan SDK (otherwise build won't run I believe)
### vulkano
    - MS Build Tools

### GLSL
    - If you have trouble with shaders and need to learn more
    use `glslc -help` to compile your shaders locally
    - File extension notations
        - vertex                 |`.vert` |`vertex`
        - fragment               |`.frag` |`fragment`
        - tesselation control    |`.tesc` |`tesscontrol`
        - tesselation evaluation |`.tese` |`tesseval`
        - geometry               |`.geom` |`geometry`
        - compute                |`.comp` |`compute`