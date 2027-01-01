#version 300 es
precision highp float;
precision highp sampler2D;
uniform sampler2D hdr,depth;
uniform float exposure;
in vec2 uv;
out vec4 frag;
void main(){
    vec2 pixel=1./vec2(textureSize(hdr,0));
    // The depth buffer is affine in inverse distance. Focus on the central
    // subject, averaging a small cross to soften changes across silhouettes.
    float focus=2.*texture(depth,vec2(.5)).r;
    for(int i=-2;i<=2;i++) {
        if(i==0) continue;
        vec2 offset=vec2(float(i)*.012,0.);
        focus+=texture(depth,vec2(.5)+offset).r+texture(depth,vec2(.5)+offset.yx).r;
    }
    focus=max(.958,focus*.1);
    float z=texture(depth,uv).r;
    float blur=min(5.,max(0.,abs(z-focus)-.004)*165.);
    vec3 c=texture(hdr,uv).rgb;
    vec3 glow=vec3(0.);
    float weight=1.;
    for(int i=0;i<10;i++){
        float a=float(i)*2.4;
        vec2 d=vec2(cos(a),sin(a))*pixel;
        if(blur>.01){
            vec2 st=uv+d*(.35+blur*sqrt(float(i)/10.));
            float w=smoothstep(-.005,0.,texture(depth,st).r-z);
            c+=texture(hdr,st).rgb*w;
            weight+=w;
        }
        glow+=clamp(texture(hdr,uv+d*(1.+float(i)*2.5)).rgb-1.,0.,5.);
    }
    vec2 r=uv-.5;
    c=(c/weight+glow*.0128)*exposure*(1.-.67*dot(r,r));
    c=c*(2.51*c+.03)/(c*(2.43*c+.59)+.14);
    float grain=fract(52.982*fract(dot(gl_FragCoord.xy,vec2(.06711,.00584))))-.5;
    frag=vec4(pow(clamp(c,0.,1.),vec3(1./2.2))+grain*.011,1.);
}
