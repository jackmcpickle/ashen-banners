#version 300 es
precision highp float;
in vec2 uv;
uniform mat4 inverseVP,light;
uniform highp sampler2D sunDepth,riverMirror,bankDistance;
uniform float bankView;
uniform vec3 eye;
uniform float time;
out vec4 frag;
float hash(vec2 p){vec3 v=fract(p.xyx*.1031);v+=dot(v,v.yzx+33.33);return fract((v.x+v.y)*v.z);}
float noise(vec2 p){
    vec2 i=floor(p),f=fract(p);
    f=f*f*(3.-2.*f);
    return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+1.),f.x),f.y);
}
float field(vec2 p){
    float a=.52,s=0.;
    for(int i=0;i<6;i++){s+=a*noise(p);a*=.51;p=mat2(1.6,-1.3,1.3,1.6)*p;}
    return s;
}
// Rounded pebbles: the distance to the nearest gap, and each stone's own shade.
vec2 stones(vec2 p){
    vec2 at=floor(p),f=fract(p);
    float near=9.,next=9.,shade=0.;
    for(int y=-1;y<=1;y++)for(int x=-1;x<=1;x++){
        vec2 o=vec2(x,y);
        float h=hash(at+o);
        vec2 d=o+vec2(h,hash(at+o+37.))-f;
        float r=dot(d,d);
        if(r<near){next=near;near=r;shade=h;}
        else if(r<next) next=r;
    }
    return vec2(sqrt(next)-sqrt(near),shade);
}
vec3 sky(vec3 ray){
    float sun=max(dot(ray,normalize(vec3(-.68,.62,.52))),0.);
    vec3 c=mix(vec3(.73,.89,1.13),vec3(.086,.255,.61),smoothstep(0.,.63,ray.y));
    float cloud=field(ray.xz*2.3/(.16+abs(ray.y))+time*.002);
    c=mix(c,vec3(1.58,1.35,1.19),smoothstep(.48,.81,cloud)*smoothstep(.0,.25,ray.y));
    return c+vec3(1.,.72,.42)*(.8*pow(sun,9.)+5.*pow(sun,300.)+150.*smoothstep(.99994,.99998,sun));
}
void main(){
    vec4 q=inverseVP*vec4(uv*2.-1.,1.,1.);
    vec3 ray=normalize(q.xyz/q.w-eye);
    vec3 c;
    if(ray.y<0.){
        float dist=(-.5-eye.y)/ray.y;
        vec2 p=(eye+dist*ray).xz;
        float calm=exp(-dist*.02);
        float ripple=field(p*vec2(1.3,3.8)+vec2(time*.10,time*.42))-.5;
        float chop=field(p*vec2(5.,9.)-vec2(time*.2,time*.7))-.5;
        vec3 N=normalize(vec3((.10*ripple+.07*chop)*calm,1.,(.20*ripple+.09*chop)*calm));
        // Look through the surface to the pebbles. The bed falls away from both banks.
        vec3 bent=refract(ray,N,.75);
        float deep=mix(.43,2.15,1.-smoothstep(3.5,10.,abs(p.x)+1.8*(noise(p*.45)-.5)));
        float margin=max(abs(p.x),abs(p.y));
        float coast=1.;
        if(margin<16.) coast=mix(texture(bankDistance,p/32.+.5).r,1.,smoothstep(15.,16.,margin));
        deep=mix(.16,deep,smoothstep(0.,1.,coast));
        float under=deep/max(.25,-bent.y);
        vec2 bed=p+bent.xz*under;
        // Cobbles with gravel between them, softened where the water is deep or far off.
        float fade=exp(-dist*.07)*(1.-smoothstep(15.,26.,dist));
        vec2 cobble=vec2(.15,.5),gravel=vec2(.15,.5);
        if(fade>0.){
            cobble=stones(bed*4.2+.35*noise(bed*3.));
            gravel=stones(bed*13.);
        }
        float gap=smoothstep(.0,.30,cobble.x);
        vec3 bank=mix(vec3(.17,.165,.13),vec3(.36,.33,.26),mix(.5,cobble.y,fade));
        bank=mix(bank,vec3(.13,.17,.075),.55*smoothstep(.45,.75,noise(bed*.9)));
        vec3 grit=mix(vec3(.15,.14,.11),vec3(.30,.28,.21),mix(.5,gravel.y,fade));
        vec3 pebble=mix(grit*.75,bank,mix(.75,gap,fade))*(.82+.36*noise(bed*21.)*fade);
        float caustic=pow(1.-abs(2.*noise(bed*2.1+time*.35)-1.),5.)+pow(1.-abs(2.*noise(bed*3.3-time*.28)-1.),6.);
        pebble*=1.15+.9*caustic*fade;
        c=pebble*exp(-under*vec3(1.8,.66,.68))+vec3(.002,.108,.118)*(1.-exp(-under*.85));
        // Reuse the static sunlight map. Nearby objects both shade the
        // river bed and scatter highlights along their waterline.
        vec3 q=(light*vec4(p.x,-.5,p.y,1.)).xyz*.5+.5;
        float shoal=0.;
        if(all(lessThan(abs(q-.5),vec3(.495)))){
            vec2 drift=vec2(chop,ripple)*.005;
            float h=(q.z-texelFetch(sunDepth,ivec2((q.xy+drift)*vec2(textureSize(sunDepth,0))),0).r)*60.;
            shoal=1.-smoothstep(.04,.55,abs(h));
            c*=1.-.46*smoothstep(.0,.18,h);
        }
        // White lines where the current breaks.
        float run=field(p*vec2(.9,.42)+vec2(0.,time*.16));
        float foam=pow(1.-abs(2.*run-1.),18.)*smoothstep(.42,.62,noise(p*1.7+time*.2));
        c+=vec3(.62,.72,.74)*(foam*(.35+shoal)+shoal*smoothstep(.46,.69,chop+.5))*calm;
        float fresnel=.02+.98*pow(1.-clamp(-dot(ray,N),0.,1.),5.);
        vec3 up=reflect(ray,N);
        up.y=abs(up.y);
        vec3 reflected=sky(up);
        if(bankView>0.){
            vec2 offset=vec2(ripple*.036,chop*.065+ripple*.032)*calm;
            vec4 shore=texture(riverMirror,uv+offset);
            reflected=mix(reflected,shore.rgb,shore.a*bankView);
            fresnel+=.15*bankView*shore.a*(1.-fresnel);
        }
        float glitter=pow(max(0.,dot(up,normalize(vec3(-.68,.62,.52)))),220.);
        c=mix(c,reflected,fresnel*.64)+glitter*vec3(2.6,2.,1.3);
        if(coast<1.){
            // Ripples split around each outcrop and dissolve downstream.
            float curl=coast+.34*chop+.24*ripple+.10*(run-.5);
            float lace=abs(fract(curl*2.8-time*.28)-.5);
            float froth=1.-smoothstep(.01,.09+.24*run,curl);
            froth+=.48*(1.-smoothstep(.01,.115,lace))*(1.-smoothstep(.12,.88,coast));
            c+=vec3(.84,.98,1.)*froth*smoothstep(.37,.71,run+.81*chop+.36*ripple)*calm;
        }
        c=mix(c,vec3(.54,.72,.85),1.-exp(-dist*(.004+.012*smoothstep(27.,65.,dist))));
    }else c=sky(ray);
    frag=vec4(c,1.);
}
