[![wakatime](https://wakatime.com/badge/user/c2a355fd-fb42-47a5-83a0-f94528057570/project/d6c24670-177b-4a9c-be56-bfb4245627fe.svg)](https://wakatime.com/badge/user/c2a355fd-fb42-47a5-83a0-f94528057570/project/d6c24670-177b-4a9c-be56-bfb4245627fe)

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
