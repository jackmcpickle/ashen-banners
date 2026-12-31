#version 300 es
precision highp float;
in vec3 p,n,tint,coat;
in vec2 uv;
uniform highp int material;
uniform sampler2D paint;
out vec4 frag;
// Only the shore above the waterline appears in the reflection. The
// ripples blur the image enough to omit normal maps and small shadows.
void main(){
    if(p.y<-.5) discard;
    vec3 base=tint;
    if(material==7){
        vec4 leaf=texture(paint,uv);
        if(leaf.a<.43) discard;
        base*=leaf.rgb/leaf.a;
    }
    float sun=max(0.,dot(normalize(n),normalize(vec3(-.68,.62,.52))));
    vec3 c=base*coat.x*(vec3(.32,.41,.54)+vec3(1.8,1.4,.92)*sun);
    float haze=1.-exp(-.009*length(p.xz));
    frag=vec4(mix(c,vec3(.38,.58,.78),haze),1.);
}
