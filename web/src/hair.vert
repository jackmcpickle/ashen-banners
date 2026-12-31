#version 300 es
// Grows one hair per instance: a ribbon of two to five rows that faces the camera and
// narrows to its tip, curling away from the skin as it goes. A negative half width marks one length of a longer
// hair, which keeps its width and bows between its two ends.
layout(location=0) in vec3 root;
layout(location=1) in vec3 normal;
layout(location=3) in vec3 along;
layout(location=5) in vec4 indices;
layout(location=6) in vec4 weights;
layout(location=7) in vec4 shape;
layout(location=8) in vec4 ink;
uniform mat4 bones[60];
uniform mat4 vp;
uniform vec3 eye;
uniform vec2 pixel;
uniform float thick,segmentStep;
uniform int material;
out vec2 uv;
out vec3 p,n,tint,coat,rest;
out float glow;
FLUTTER
void main(){
    float f=float(gl_VertexID/2)*segmentStep;
    float side=float(gl_VertexID%2)*2.-1.;
    vec3 across=cross(normal,along);
    across/=max(length(across),1e-6);
    float s=shape.x*f;
    bool length_=shape.z<0.;
    vec3 first=root+along*s+across*(shape.y*s*f)+normal*(s*shape.w*(1.4-f)-.00009);
    vec3 way=along+across*(2.*shape.y*f)+normal*(shape.w*(1.4-2.*f));
    if(length_){
        vec3 bow=across*shape.y+normal*shape.w;
        first=root+along*s+bow*(4.*f*(1.-f));
        way=along*shape.x+bow*(4.-8.*f);
    }
    ivec4 b=ivec4(indices);
    mat4 skin=bones[b.x]*weights.x+bones[b.y]*weights.y+
              bones[b.z]*weights.z+bones[b.w]*weights.w;
    p=(skin*vec4(first+flutter(first),1.)).xyz;
    n=mat3(skin)*normal;
    float stand=float(material%10/2)*5.-5.;
    float arch=.51*(cos(p.x*3.141593/10.6)-cos(stand*3.141593/10.6));
    p.y+=arch*(1.-smoothstep(.12,.50,first.y));
    vec3 toEye=eye-p;
    // Hair is lit along its length, so its direction takes the place of a rest position.
    rest=mat3(skin)*way;
    vec3 flat_=cross(rest,toEye);
    flat_/=max(length(flat_),1e-9);
    // Never thinner than most of a pixel: fade it instead, so it can't crawl.
    float wide=abs(shape.z)*thick*(length_?1.:1.-f*.7);
    float least=.36*pixel.x*length(toEye);
    float shown=min(1.,wide/least);
    p+=flat_*side*max(wide,least);
    glow=0.;
    uv=vec2(side,length_?0.:f);
    tint=ink.rgb*ink.rgb;
    coat=vec3(ink.a+(length_?0.:(1.-ink.a)*.9*f),14.,shown);
    gl_Position=vp*vec4(p,1.);
}
