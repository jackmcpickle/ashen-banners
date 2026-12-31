#version 300 es
layout(location=0) in vec3 position;
layout(location=1) in vec3 normal;
layout(location=2) in vec2 tex;
layout(location=3) in vec4 color;
layout(location=4) in vec2 sort;
uniform mat4 vp;
out vec3 p,n;
out vec2 uv;
out vec4 tint;
flat out vec2 kind;
void main(){
    p=position;
    n=normal;
    uv=tex;
    tint=color;
    kind=sort;
    gl_Position=vp*vec4(p,1.);
}
