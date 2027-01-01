#version 300 es
layout(location=0) in vec3 position;
layout(location=1) in vec4 normal;
layout(location=2) in vec2 tex;
layout(location=3) in vec4 color;
layout(location=4) in vec3 finish;
layout(location=5) in vec4 indices;
layout(location=6) in vec4 weights;
uniform mat4 bones[60];
out vec3 rest;
uniform mat4 vp;
uniform int material;
out vec2 uv;
out vec3 p,n,tint,coat;
out float glow;
FLUTTER
void main(){
    p=position;
    rest=position;
    n=normal.xyz;
    mat3 way=mat3(1.);
    if(material<6 || material>=10){
        ivec4 b=ivec4(indices);
        mat4 skin=bones[b.x]*weights.x+bones[b.y]*weights.y+
                  bones[b.z]*weights.z+bones[b.w]*weights.w;
        bool hair=material<6 && abs(finish.y-14.)<.4;
        p=(skin*vec4(hair?position+flutter(position):position,1.)).xyz;
        way=mat3(skin);
        n=way*normal.xyz;
        // Conform the soles to the bridge without bending equipment.
        float stand=material>=16?0.:float(material%10/2)*5.-5.;
        float arch=.51*(cos(p.x*3.141593/10.6)-cos(stand*3.141593/10.6));
        float clearance=material>=16?p.y-1.065:position.y;
        p.y+=arch*(1.-smoothstep(.12,.50,clearance));
    }
    uv=tex;
    tint=color.xyz;
    // A champion's hair carries the way it runs in place of a colour.
    if(material<6 && abs(finish.y-14.)<.4) tint=way*color.xyz;
    glow=material<6?max(0.,finish.z-1.):0.;
    coat=vec3(finish.xy,min(finish.z,1.));
    if(material>=16){
        vec3 dye=material==18?vec3(1.,.36,.07):material==19?vec3(.22,.62,1.):vec3(.56,.42,.27);
        tint=mix(vec3(1.),dye,color.y/255.);
        coat=vec3(normal.w,color.x,color.z/255.);
        glow=color.w>5. && color.x!=4.?color.w/255.:0.;
    }
    gl_Position=vp*vec4(p,1.);
}
