#version 300 es
precision highp float;
precision highp sampler2D;
in vec3 p,n,tint,coat;
in vec3 rest;
in float glow;
// Where Gu Moran's lantern hangs now.
uniform vec3 lamp;
// The light of each champion's spell, and where it comes from.
uniform vec3 spellAt[6],spellGlow[6];
in vec2 uv;
uniform vec3 eye;
uniform mat4 light,movingLight[6];
uniform sampler2D paint,bumps,sunDepth,bounce,flux,face;
uniform highp sampler2DShadow movingDepth;
uniform highp int material;
uniform float gi,time;
out vec4 frag;
// Where each head was sculpted, and its scale. tools/ford_hair.blood has the same table.
const vec4 HEAD[10]=vec4[10](vec4(.024,1.772,0.,1.16),vec4(.018,1.768,0.,1.16),vec4(.085,1.822,0.,1.13),
    vec4(.026,1.818,0.,1.13),vec4(.018,1.772,0.,1.13),vec4(.018,1.79,0.,1.06),vec4(1.),vec4(1.),vec4(1.),vec4(1.));
// Lines of age, colour in the cheeks, how dry the skin is, and how strong the roots of the brows show.
const vec4 FLESH[6]=vec4[6](vec4(1.,.35,1.,.93),vec4(0.,.60,.55,.62),vec4(.8,.55,1.1,.9),
    vec4(1.15,.15,1.05,.25),vec4(0.,.45,.5,.6),vec4(.22,.05,.8,.8));
// The brows, as in tools/sculpt/visage.blood: inner height, arch, climb and half width.
const vec4 BROW[6]=vec4[6](vec4(.0092,.0006,.017,.0062),vec4(.0118,.0036,.0112,.0031),vec4(.0118,.001,.0165,.008),
    vec4(.0066,-.0004,.0195,.0042),vec4(.0128,.0034,.0112,.0031),vec4(.01,.003,.0125,.0036));
const float WATER=-.5;
const vec3 L=normalize(vec3(-.68,.62,.52));
// Trace the reflection through the sun-visible surfaces. Reject large depth
// discontinuities so a missed intersection falls back to sky irradiance.
vec3 reflection(vec3 R,vec3 sky){
    vec3 start=(light*vec4(p,1.)).xyz*.5+.5;
    vec3 stepRay=(light*vec4(R,0.)).xyz*.5;
    for(int i=1;i<=12;i++){
        float t=float(i);
        vec3 q=start+stepRay*(.055+.028*t*t);
        if(any(greaterThanEqual(abs(q.xy-.5),vec2(.499)))) break;
        ivec2 cell=ivec2(q.xy*vec2(textureSize(sunDepth,0)));
        float dz=(q.z-texelFetch(sunDepth,cell,0).r)*60.;
        if(abs(dz)<.04+.012*t){
            vec3 normal=texelFetch(face,cell,0).rgb*2.-1.;
            if(dot(normal,R)<-.2) return mix(sky,texelFetch(flux,cell,0).rgb,.68);
        }
    }
    return sky;
}
float speckle(vec3 v){
    v=fract(v*.1031);
    v+=dot(v,v.yzx+33.33);
    return fract((v.x+v.y)*v.z);
}

// Bind-space fields stay attached when the head turns. Values in this section
// are in metres in the sculpt, including the pore spacing and scratch widths.
float mottling(vec3 q){
    vec3 a=floor(q),b=fract(q);
    b=b*b*(3.-2.*b);
    vec3 x=vec3(1,0,0),y=x.zxy,z=x.yzx;
    return mix(mix(mix(speckle(a),speckle(a+x),b.x),mix(speckle(a+y),speckle(a+x+y),b.x),b.y),
               mix(mix(speckle(a+z),speckle(a+x+z),b.x),mix(speckle(a+y+z),speckle(a+1.),b.x),b.y),b.z);
}
// Recover the surface gradient in world space from a height in metres.
vec3 relief(vec3 N,float h){
    vec3 x=dFdx(p),y=dFdy(p);
    vec3 a=cross(y,N),b=cross(N,x);
    float det=dot(a,x);
    vec3 slope=(a*dFdx(h)+b*dFdy(h))*sign(det)/max(abs(det),1e-12);
    return normalize(N-slope/max(1.,length(slope)*3.));
}
float ridge(float x,float width){return exp(-x*x/(width*width));}

void complexion(int hero,vec3 q,float footprint,inout vec3 base,inout vec3 N,inout float rough){
    vec4 flesh=FLESH[hero];
    float age=flesh.x;
    float cheek=abs(q.z);
    float faceMask=smoothstep(.02,.07,q.x)*smoothstep(-.14,-.05,q.y);
    float oil=ridge(q.z,.019)*faceMask;
    float flushNoise=mottling(rest*93.)-.5;
    float fleck=mottling(rest*334.)-.5;
    float fine=1.-smoothstep(.00037,.00145,footprint);
    float pores=mottling(rest*1080.+flushNoise*.8);
    float pits=smoothstep(.58,.91,pores)*fine*mix(.45,1.,min(1.,age+.2));
    // The small wrinkles fan out from the outer eye. Interrupt them with
    // skin grain and ease the ends into the forehead and temples.
    float line=0.;
    float atEye=cheek-.047;
    float y=q.y+.00095*fleck+.00145*flushNoise;
    for(int j=-1;j<=1;j++){
        float s=float(j);
        line+=ridge(y-.004+s*.0025+atEye*(.17+.35*s),.00068)
              *ridge(atEye-.009,.01)*smoothstep(0.,.005,atEye);
        line+=ridge(y-.038-s*.006+4.4*q.z*q.z,.00073)*ridge(cheek,.037);
    }
    line+=.72*ridge(y+.009-8.*(cheek-.032)*(cheek-.032),.0011)*ridge(cheek-.032,.016);
    line+=.76*ridge(cheek-.0045-.14*(y-.01)+.00065*flushNoise,.0011)*ridge(y-.019,.009);
    line*=faceMask*(.76+.5*flushNoise)*age;
    float sunspot=smoothstep(.76,.9,mottling(rest*211.))*faceMask*age;
    float uneven=mix(.42,1.,min(1.,age));
    base*=mix(vec3(1.),vec3(.88,.95,1.03),min(1.,age))*(1.+uneven*(flushNoise*vec3(.14,.23,.26)+fleck*.13));
    base*=1.-.23*line-.14*pits-.15*sunspot;
    // Blood near the surface: the apples of the cheeks and the end of the nose.
    float warm=ridge(length(vec2(q.y+.024,cheek-.045)),.022)+.7*ridge(length(vec2(q.y+.027,q.z)),.013);
    base*=mix(vec3(1.),vec3(1.05,.80,.80),flesh.y*warm*faceMask*(.8+.6*flushNoise));
    // Tint the skin under the roots with the same arch as brow_density.
    vec4 brow=BROW[hero];
    float t=clamp((cheek-.009)/.05,0.,1.);
    float arch=brow.x+brow.y*sin(t*2.65)+brow.z*t;
    float roots=ridge(q.y-arch+fleck*.0015,brow.w*(1.-.6*t*t));
    roots*=smoothstep(.007,.014,cheek)*(1.-smoothstep(.049,.060,cheek))*faceMask;
    base=mix(base,hero==3?vec3(.24,.23,.27):vec3(.014,.011,.01),flesh.w*roots);
    rough=clamp(.60*mix(.88,1.,min(1.,flesh.z))+.03-.13*oil+.15*uneven*flushNoise+.1*uneven*fleck+.12*pits,.40,.81);
    N=relief(N,.000068*uneven*fleck-.000061*pits-.00015*line);
}
void forged(float footprint,inout vec3 base,inout vec3 N,inout float rough){
    // Marks smaller than a pixel would sparkle. Level them out before that.
    float pits=mix(mottling(rest*490.),.5,smoothstep(.0005,.0018,footprint));
    float hammer=mix(mottling(rest*97.),.5,smoothstep(.0028,.0095,footprint));
    float stain=mottling(rest*26.+hammer*.24);
    vec3 grain=rest*vec3(52.,960.,73.);
    float scratch=smoothstep(.76,.92,mottling(grain+rest.x*140.))
                 *(1.-smoothstep(.0006,.0019,footprint));
    float brass=smoothstep(.025,.115,base.r-base.b);
    float oxide=brass*smoothstep(.53,.86,stain+.18*(hammer-.5))*(1.-.6*coat.x);
    base=mix(base*mix(vec3(.87,.92,1.),vec3(.92,1.,1.18),brass),vec3(.029,.064,.059),oxide);
    // A kept blade: ground smooth, neutral, and marked only along its length.
    float steel=(1.-brass)*smoothstep(.06,.15,min(base.r,min(base.g,base.b)));
    base*=mix(.66+.43*hammer+.22*pits+.44*scratch,.94+.10*stain+.14*scratch,steel);
    rough=clamp(rough+.23*(hammer-.5)+.18*(pits-.5)+.23*oxide-.18*scratch,.25,.8);
    base=mix(base,vec3(dot(base,vec3(.3,.5,.2)))*vec3(1.12,1.16,1.22),.7*steel);
    rough=mix(rough,.27+.12*pits,steel);
    N=relief(N,(.00025*hammer+.00014*pits)*(1.-.88*steel)-.00009*scratch);
}
// The dense layer follows the same growth pattern as the geometric fibres.
// Work in head space to avoid texture seams across the scalp and beard.
float locks(vec3 q,float footprint){
    float sweep=atan(q.z,q.x+.05);
    float side=abs(q.z);
    float lip=smoothstep(.066,.092,q.x)*smoothstep(-.079,-.055,q.y);
    float lengthwise=mix(q.y,side,lip);
    float across=mix(side+.36*q.x+.09*q.y,q.y+.43*side,lip);
    if(q.y>.04){
        across=sweep*.064+.18*q.y;
        lengthwise=q.y;
    }else if(q.y>-.042){
        across=q.x+.28*side+.15*q.y;
    }
    float wave=mottling(vec3(across*170.,lengthwise*26.,1.));
    float hair=mottling(vec3(across*1100.+wave*1.7,lengthwise*38.,2.));
    return .58*(wave-.5)+1.42*(hair-.5)*(1.-smoothstep(.0003,.0019,footprint));
}
// Each champion has a tile of the moving map. Look in every tile whose box
// holds this point, so that one can stand in another's shadow.
float movingShadow(vec3 N){
    vec2 texel=1./vec2(textureSize(movingDepth,0));
    float lit=1.;
    for(int id=0;id<6;id++){
        vec3 q=(movingLight[id]*vec4(p+N*.004,1.)).xyz*.5+.5;
        if(any(greaterThan(abs(q-.5),vec3(.496)))) continue;
        vec2 st=(q.xy+vec2(id%3,id/3))/vec2(3.,2.);
        // The corners settle most places. Only an edge needs the rest.
        float sum=0.;
        for(int y=-1;y<=1;y+=2)for(int x=-1;x<=1;x+=2)
            sum+=texture(movingDepth,vec3(st+1.2*vec2(x,y)*texel,q.z-.00026));
        if(sum<.001){return 0.;}
        if(sum<3.999){
            for(int i=-1;i<=1;i+=2) sum+=texture(movingDepth,vec3(st+vec2(1.2*float(i),0.)*texel,q.z-.00026))
                                        +texture(movingDepth,vec3(st+vec2(0.,1.2*float(i))*texel,q.z-.00026));
            sum=(sum+texture(movingDepth,vec3(st,q.z-.00026)))*4./9.;
        }
        lit=min(lit,sum*.25);
    }
    return lit;
}
float visibility(vec3 N){
    vec3 q=(light*vec4(p+N*.013,1.)).xyz*.5+.5;
    if(any(greaterThan(abs(q.xy-.5),vec2(.498)))) return 1.;
    float visibility=0.;
    for(int j=-2;j<=2;j+=4)for(int i=-2;i<=2;i+=4)
        visibility+=step(q.z-.00023,texture(sunDepth,q.xy+vec2(i,j)/3072.).r);
    if(visibility<.5 || visibility>3.5) return visibility*.25;
    visibility=0.;
    for(int j=-2;j<=2;j++)for(int i=-2;i<=2;i++){
        vec2 o=vec2(i,j);
        visibility+=step(q.z-.00023,texture(sunDepth,q.xy+o/3072.).r);
    }
    return visibility/25.;
}
vec3 indirect(vec3 N){
    vec3 grid=(p+N*.11+vec3(12.,.5,4.5))/vec3(24.,5.,9.);
    if(any(greaterThan(abs(grid-.5),vec3(.5)))) return vec3(0.);
    float slice=clamp(grid.y*32.-.5,0.,30.999);
    vec2 st=vec2(grid.x,(clamp(grid.z,.011,.989)+floor(slice))/32.);
    vec4 b=mix(texture(bounce,st),texture(bounce,st+vec2(0.,1./32.)),fract(slice));
    return gi*b.rgb*clamp(.34-.59*N.y*b.a,0.,1.);
}
vec3 mapped(vec3 N){
    vec2 a=dFdx(uv),b=dFdy(uv);
    vec3 x=cross(dFdy(p),N),y=cross(N,dFdx(p));
    vec3 T=x*a.x+y*b.x,B=x*a.y+y*b.y;
    vec2 slope=(texture(bumps,uv).rg*2.-1.)*sign(dot(cross(dFdx(p),dFdy(p)),N));
    float strength=inversesqrt(max(1e-16,max(dot(T,T),dot(B,B))));
    return normalize(N*sqrt(max(.08,1.-dot(slope,slope)))+(T*slope.x+B*slope.y)*strength);
}
void main(){
    vec3 N=normalize(n),V=normalize(eye-p);
    bool woven=material<6 && abs(coat.y-14.)<.4;
    vec3 base=woven?vec3(1.):max(tint,0.);
    if(material==7){
        vec4 leaf=texture(paint,uv);
        if(leaf.a<.43) discard;
        base*=leaf.rgb/leaf.a;
    }
    float stoneRough=0.;
    bool carved=material==8 && abs(coat.y-6.)<.4;
    if(material==9 || carved){
        vec3 w=pow(abs(N),vec3(4.));
        w/=dot(w,vec3(1.));
        vec3 q=p*(carved?.62:.25);
        vec3 stone=w.x*texture(paint,q.yz).rgb+w.y*texture(paint,q.xz).rgb+w.z*texture(paint,q.xy).rgb;
        if(carved){
            // Dressed stone keeps its own colour and takes the grain. Damp runs down it and moss
            // settles on ledges and in what the weather can't reach.
            float grain=dot(stone,vec3(1.1));
            float near=1.-smoothstep(3.,14.,length(p-eye));
            float pit=mottling(p*46.),blot=mottling(p*vec3(3.1,1.2,3.1));
            base*=mix(1.,.45+.62*grain,.8)*(.86+.24*blot)*(1.-.16*near*smoothstep(.62,.9,pit));
            float moss=smoothstep(.50,.78,mottling(p*2.3)+.30*mottling(p*17.)-.15)
                      *(.25+.75*smoothstep(.35,.9,N.y))*smoothstep(1.,.45,coat.x);
            base=mix(base,vec3(.062,.082,.022)*(.7+.7*pit),.72*moss);
            N=relief(N,near*(.0035*grain+.0011*(1.-pit)+.004*moss));
            stoneRough=.10;
        } else base*=stone*3.3;
    }
    if(material<7){
        base*=texture(paint,uv).rgb;
        N=mapped(N);
    }
    float metal=float(abs(coat.y-5.)<.4);
    float skin=float(abs(coat.y-4.)<.4);
    float rough=clamp(.94-coat.z*.74+stoneRough,.22,.94);
    // Keep fine patina attached to the sculpt and fade it before it aliases.
    if(material<6){
        vec2 mm=uv*2400.;
        float visible=1.-smoothstep(.45,1.2,length(fwidth(mm)));
        float grain=speckle(vec3(floor(mm),coat.y))-.5;
        rough+=visible*grain*(.09+metal*.10);
        base*=1.+visible*grain*(.08+.08*metal);
    }
    vec3 H=normalize(V+L);
    int hero=material%10;
    vec3 q=(rest-HEAD[hero].xyz)/HEAD[hero].w;
    float footprint=max(length(dFdx(rest)),length(dFdy(rest)));
    bool iris=material<6 && skin>.5 && coat.z>.88;
    bool hair=material>=10 || (material<6 && abs(coat.y-14.)<.4);
    if(material<6){
        if(skin>.5 && !iris) complexion(hero,q,footprint,base,N,rough);
        if(metal>.5) forged(footprint,base,N,rough);
        if(abs(coat.y-11.)<.4 && coat.z<.1){
            float warp=sin(3050.*(rest.x+rest.z))*sin(3500.*rest.y);
            base*=1.+.17*warp*(1.-smoothstep(.0005,.0018,footprint))+.2*(mottling(rest*151.)-.5);
            rough=.83;
        }
    }
    if(iris && q.y>(hero==1?.0112:hero==4?.0102:.0095)){
        // Above the eye opening the upper lid shades the sclera.
        base=vec3(.071,.023,.015);
        iris=false;
        rough=.72;
    }
    if(iris) rough=.20;
    if(hair) rough=.79;
    float nv=max(dot(N,V),.001),nl=max(dot(N,L),0.);
    float nh=max(dot(N,H),0.);
    float a2=pow(rough,4.);
    float d=nh*nh*(a2-1.)+1.;
    float D=a2/(3.14159*d*d);
    float k=(rough+1.)*(rough+1.)*.125;
    vec3 f0=mix(vec3(material<6 && skin>.5 ? .023 : .037),base,metal*.87);
    vec3 F=f0+(1.-f0)*pow(1.-max(dot(H,V),0.),5.);
    vec3 spec=D*F/(4.*mix(nv,1.,k)*mix(nl,1.,k));
    // Skin that starts under a cuff is baked black there. It must not smear down the wrist.
    float ao=clamp(coat.x,skin>.5 && !iris && material<6 ? .40 : .04,1.);
    vec3 diffuse=base*(1.-.84*metal);
    float sun=min(visibility(normalize(n)),movingShadow(normalize(n)));
    vec3 direct=vec3(5.8,4.34,2.88)*sun;
    vec3 wrap=mix(vec3(nl),max(vec3(0.),(dot(N,L)+vec3(.35,.17,.11))/vec3(1.35,1.17,1.11)),skin);
    vec3 color=direct*(diffuse*wrap/3.14159+spec*nl)*mix(.45,1.,ao);
    vec3 ambient=vec3(.29,.40,.56)*(.64+.36*N.y)+skin*vec3(.105,.075,.058);
    color+=diffuse*(ambient+indirect(N))*ao;
    vec3 R=reflect(-V,N);
    vec3 env=mix(vec3(.14,.108,.08),vec3(.6,.83,1.18),smoothstep(-.22,.38,R.y));
    if(metal>.5) env=mix(env,reflection(R,env),material<6?.4:1.);
        // An eye under a brow sees little of the sky.
    if(iris) env*=.30;
    float cloth=float(abs(coat.y-3.)<.4);
    color+=cloth*smoothstep(-.02,.10,dot(N,V))*pow(1.-nv,4.)*sqrt(base)*(.10+.26*sun)*ao;
    // At a tight lid fold the perturbed normal can turn away from the
    // camera. Limit the grazing sky contribution to exposed skin.
    float skyWeight=material<6 && skin>.5 && !iris ? smoothstep(.025,.36,nv)*ao : 1.;
    // A rough surface spreads its grazing reflection, and a face turned from the
    // viewer at the rim of a mesh has none.
    vec3 graze=max(vec3(1.-rough),f0)-f0;
    float seen=smoothstep(-.02,.10,dot(N,V));
    color+=env*skyWeight*(f0+graze*seen*pow(1.-nv,5.))*(1.-rough*.55)*ao;
    if(hair){
        // A strand reflects in a cone around its axis: a clear sheen off its surface, shifted toward the root, and
        // a broader one that has been through it and taken its colour.
        vec3 T=material>=10?rest:tint-N*dot(tint,N);
        T/=max(length(T),1e-6);
        float jitter=material>=10?.09*(fract(base.r*3571.+base.g*911.)-.5):.10*locks(q,footprint);
        vec3 deep=sqrt(max(base,0.))*.55+base;
        float far=1.-ao;
        vec3 sheen=vec3(0.);
        for(int i=0;i<2;i++){
            // The sun, then the sky from over the shoulder.
            vec3 from=i==0?L:normalize(vec3(.10,1.,.0)+.55*V);
            vec3 light=i==0?direct:vec3(.52,.66,.98)*(.35+.65*ao);
            vec3 h=normalize(V+from);
            float th=dot(T,h)+jitter;
            float tl=dot(T,from);
            float facing=i==0?smoothstep(-.25,.55,dot(N,from)):1.;
            float first=ridge(th+.055,.105);
            float second=ridge(th-.10,.24);
            sheen+=light*facing*sqrt(max(0.,1.-tl*tl*.8))*(first*.034+second*deep*.115);
        }
        float rim=pow(1.-nv,3.);
        float variation=material<6 ? locks(q,footprint) : 0.;
        color=base*(ambient+direct*(.10+.20*nl)+indirect(N))*ao;
        color*=max(.2,1.+variation*1.2);
        // Where the solid shows between the long hairs it shines less than they do, or it would look like bark.
        color+=sheen*(1.-.85*far)*(material>=10?1.:.62*max(.25,.62+variation*.7));
        color+=vec3(.030,.034,.052)*rim*ao*(material>=10?1.:.5);
    }
    if(iris){
        // Small corneal reflections of sky and sun above the shaded iris.
        color+=vec3(.07,.085,.11)*smoothstep(.3,.67,R.y)*ao;
        color+=vec3(.56,.55,.52)*pow(max(0.,dot(R,normalize(vec3(-.51,.42,.73)))),260.);
    }
    // The lantern burns, and lights whatever is near it.
    float flame=.90+.07*sin(time*11.3)+.05*sin(time*17.9+1.);
    vec3 toLamp=lamp-p;
    float away=dot(toLamp,toLamp);
    if(glow<=0.) color+=diffuse*vec3(1.,.36,.075)*flame*ao*.55*(.25+.75*max(0.,dot(N,toLamp)/sqrt(away+1e-4)))/(away+.05)*smoothstep(9.,2.,away);
    for(int i=0;i<6;i++){
        if(spellGlow[i].r+spellGlow[i].g+spellGlow[i].b<=0.) continue;
        vec3 to=spellAt[i]-p;
        float d2=dot(to,to);
        if(d2>12.) continue;
        color+=diffuse*spellGlow[i]*ao*1.7*(.22+.78*max(0.,dot(N,to)/sqrt(d2+1e-4)))/(d2+.16)*smoothstep(12.,4.,d2);
    }
    if(material==5) color+=glow*base*vec3(9.,5.2,2.6)*flame;
    if(material==8 && abs(coat.y-13.)<.4){
        // Falling water: threads that slide down and break into spray.
        float threads=mottling(vec3(p.x*1.7+p.z*1.7,p.y*.23+time*1.9,4.));
        float spray=mottling(vec3(p.x*6.+p.z*6.,p.y*.9+time*4.6,9.));
        color=vec3(.62,.80,.86)*(.75+.7*threads+.5*spray*spray);
    }
    if(material>=6 && material<10 && p.y<WATER+.03){
        // Below the surface the river takes the red out first. Lace the edge with foam.
        float edge=p.y-WATER-.02*sin(p.x*3.1+time*1.1)*sin(p.z*2.7-time*.8);
        vec3 ray=(p-eye)/max(length(p-eye),1e-4);
        float under=max(0.,-edge)/max(.12,-ray.y);
        vec3 seen=color*exp(-under*vec3(3.4,1.7,1.7))+vec3(.055,.265,.250)*(1.-exp(-under*2.6));
        color=mix(color,seen,step(edge,0.));
        float lace=smoothstep(.45,.75,mottling(vec3(p.xz*9.,time*.6)));
        color+=vec3(.75,.82,.84)*ridge(edge,.022+.018*lace)*(.35+.65*lace);
    }
    float distanceToEye=length(p-eye);
    float mist=1.-exp(-max(0.,distanceToEye-5.)*.014);
    vec3 air=mix(vec3(.43,.59,.77),vec3(1.44,1.16,.85),pow(max(0.,dot(-V,L)),4.));
    float coverage=material>=10?.9*coat.z*(1.-uv.x*uv.x)*(1.-.75*uv.y*uv.y):1.;
    color=mix(color,air,mist);
    // A pixel at a mesh's rim can fall outside its triangle. The lens would spread a bad one.
    if(any(isnan(color))||any(isinf(color))) color=air*.3;
    frag=vec4(clamp(color,0.,60.),clamp(coverage,0.,1.));
}
