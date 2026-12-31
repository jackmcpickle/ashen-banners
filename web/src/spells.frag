#version 300 es
precision highp float;
// Magic, lit for daylight: each kind has some body of its own as well as its glow. The colour that goes out has
// been multiplied by its cover, and what glows covers less than it lights.
in vec3 p,n;
in vec2 uv;
in vec4 tint;
flat in vec2 kind;
uniform vec3 eye;
uniform float beat;
out vec4 frag;
const vec3 L=normalize(vec3(-.68,.62,.52));
float hash(vec2 q){vec3 v=fract(q.xyx*.1031);v+=dot(v,v.yzx+33.33);return fract((v.x+v.y)*v.z);}
float noise(vec2 q){
    vec2 i=floor(q),f=fract(q);
    f=f*f*(3.-2.*f);
    return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+1.),f.x),f.y);
}
float field(vec2 q){return .5*noise(q)+.3*noise(q*2.1+7.)+.2*noise(q*4.3+3.);}
float line(float x,float w){return exp(-x*x/(w*w));}
void main(){
    int k=int(kind.x+.5);
    float show=tint.a,seed=kind.y,cover=0.;
    vec3 c=vec3(0.);
    vec3 V=normalize(eye-p);
    if(k==0){
        float r=dot(uv,uv);
        float glow=exp(-r*4.5)-.011;
        if(glow<0.) discard;
        float core=exp(-r*22.);
        c=tint.rgb*glow*3.2+core*vec3(1.6);
        // Drops of water are bodies, embers are not.
        cover=seed>.5?.6*core:.0;
    }else if(k==1){
        // Fire along a ribbon: hot at the leading edge, torn at the trailing one.
        float a=abs(uv.y);
        float tear=field(vec2(uv.x*5.-beat*5.,uv.y*2.2+seed*9.));
        float body=smoothstep(1.,.15,a+.75*(tear-.35));
        c=mix(tint.rgb*1.5,vec3(3.2,1.5,.45),body*body*smoothstep(.45,0.,a))*body;
        cover=.40*body;
    }else if(k==2){
        // Water: clear and blue in the middle, with white threads and foam at its edges.
        float a=abs(uv.y);
        float run=field(vec2(uv.x*1.6-beat*3.2,uv.y*1.7+seed*5.));
        float edge=smoothstep(1.,.80,a+.35*(run-.4));
        float threads=pow(1.-abs(2.*noise(vec2(uv.x*1.3-beat*2.6,uv.y*3.+run*2.+seed))-1.),7.);
        float foam=smoothstep(.45,.95,a+.55*(noise(vec2(uv.x*9.-beat*7.,uv.y*6.))-.35))*edge;
        vec3 N=normalize(V+.7*uv.y*cross(n,V)+.5*(run-.5));
        float glint=pow(max(0.,dot(N,normalize(V+L))),60.);
        c=mix(vec3(.02,.20,.30),tint.rgb*.95,.35+.65*run)+threads*vec3(.55,.80,.90)+foam*vec3(.85,.98,1.02)+glint*vec3(3.);
        cover=edge*clamp(.40+.55*foam+.4*threads,0.,1.);
        c*=cover;
        c+=edge*tint.rgb*.22;
    }else if(k==3){
        float a=abs(uv.y);
        c=line(a,.10)*vec3(5.,4.6,7.)+line(a,.40)*tint.rgb*3.2*(1.-a);
        cover=.55*line(a,.5)*(1.-a);
    }else if(k==4){
        // A quill, and barbs that slant off it and part here and there.
        float u=uv.x,a=abs(uv.y);
        float wide=pow(max(0.,4.*u*(1.-u)),.55)*mix(.55,1.,smoothstep(.0,.45,u))*(1.-.35*smoothstep(.75,1.,u));
        float slant=u*26.-a*7.+seed;
        float gap=smoothstep(.80,.98,noise(vec2(slant*.55,seed)))*smoothstep(.25,.8,a);
        float vane=smoothstep(wide,wide-.10,a+gap*.5)*smoothstep(.10,.16,u);
        float quill=smoothstep(.055,.025,a)*smoothstep(.0,.02,u);
        cover=max(vane,quill)*show;
        if(cover<.02) discard;
        float barbs=.86+.14*sin(slant*6.3);
        vec3 N=normalize(n+cross(n,vec3(0,1,0))*uv.y*.35);
        float day=.5+.5*abs(dot(N,L));
        bool lit=tint.r>1.2;
        vec3 body=min(tint.rgb,vec3(1.))*barbs*mix(1.,.82,quill);
        c=body*(vec3(1.35,1.18,.98)*day+vec3(.18,.22,.28));
        if(lit) c=vec3(1.15,.035,.03)*barbs+vec3(1.5,.32,.12)*line(a,.12);
        frag=vec4(c*cover,cover);
        return;
    }else if(k==5){
        // Amber: light gathers at its edges and in the flaws within.
        vec3 N=normalize(n);
        float nv=abs(dot(N,V));
        float fresnel=pow(1.-nv,3.);
        vec3 bar=vec3(uv,1.-uv.x-uv.y);
        float rim=min(tint.r>.5?bar.x:1.,min(bar.y,bar.z));
        vec3 q=p*7.+refract(-V,N,.65)*1.6;
        float flaw=field(q.xy+seed*3.+q.z);
        float vein=pow(1.-abs(2.*noise(q.yz*1.7+seed)-1.),9.);
        float through=pow(max(0.,dot(-V,L)*.5+.5),2.);
        // Each facet takes the light its own way.
        float facet=.55+.75*max(0.,dot(N,L))+.25*N.y;
        c=mix(vec3(.26,.070,.004),vec3(1.05,.38,.030),.15+.85*flaw)*(.55+.65*through)*facet;
        c+=vein*vec3(.75,.33,.05)+smoothstep(.030,.004,rim)*vec3(1.15,.62,.16);
        c+=pow(max(0.,dot(reflect(-V,N),L)),70.)*vec3(6.,5.,3.4)+fresnel*vec3(.75,.78,.80);
        cover=clamp(.52+.30*fresnel+.25*flaw,0.,.92)*show;
        frag=vec4(c*cover,cover);
        return;
    }else if(k==6){
        // The static field: rings, and marks that turn between them.
        float r=length(uv),a=atan(uv.y,uv.x);
        float rings=line(r-.97,.012)+line(r-.90,.006)+line(r-.62,.010)+line(r-.36,.008);
        float turn=a+beat*.5,back=a-beat*.7;
        float cell=fract(turn*12./6.28318),mark=hash(vec2(floor(turn*12./6.28318),3.));
        float runes=smoothstep(.72,.75,r)*smoothstep(.87,.84,r)*step(.18,cell)*step(cell,.82)
                   *step(.45,noise(vec2(cell*6.+mark*40.,r*46.)));
        float spokes=line(sin(back*4.),.05)*smoothstep(.36,.38,r)*smoothstep(.62,.60,r);
        float web=pow(1.-abs(2.*noise(uv*6.+vec2(beat*1.7,-beat))-1.),14.)*smoothstep(1.,.5,r);
        float glow=rings+.8*runes+.6*spokes+1.1*web;
        c=vec3(.62,.30,2.0)*min(glow,1.3)*1.25+vec3(.035,.012,.12)*smoothstep(1.,.2,r);
        cover=smoothstep(1.,.9,r)*(.42+.3*min(1.,glow));
    }else if(k==7){
        // The pyre: cracks in crusted ash, and rings of fire that crawl round.
        float r=length(uv),a=atan(uv.y,uv.x);
        float warp=field(uv*4.+beat*.3)-.5;
        float crack=pow(1.-abs(2.*noise(uv*5.5+warp*2.)-1.),7.)+.7*pow(1.-abs(2.*noise(uv*11.+warp*3.+4.)-1.),9.);
        float tongues=field(vec2(a*3.2+beat*.9,r*7.-beat*1.6));
        float rings=line(r-.93-.05*(tongues-.5),.035)+line(r-.70-.06*(tongues-.5),.022)+.7*line(r-.44,.02+.03*tongues);
        float heat=crack*smoothstep(1.,.55,r)+rings*(.5+tongues);
        c=mix(vec3(1.5,.20,.010),vec3(2.9,.95,.13),smoothstep(.55,1.3,heat))*min(heat,1.4);
        cover=smoothstep(1.,.88,r)*.86;
        c+=vec3(.010,.007,.006)*cover;
    }else if(k==8){
        // One of the dead: a hood with a hollow face in it, arms that reach out of the sleeves, and a robe of
        // smoke in threads that streams away behind.
        vec2 q=uv;
        float low=smoothstep(.45,-1.,q.y);
        float drift=field(q*vec2(2.2,1.5)+vec2(seed*3.,-beat*1.9));
        q.x+=low*(.20*sin(q.y*2.6+beat*3.1+seed*2.)+.28*(drift-.5));
        // The hood comes to a soft peak and leans the way it flies.
        vec2 h=q-vec2(.03+.10*max(0.,q.y-.62),.60);
        float hood=length(h*vec2(1.22,mix(.86,1.05,step(h.y,0.))))-.190;
        float slope=mix(.06,.30,smoothstep(.50,.12,q.y))*mix(.34,1.,smoothstep(-1.05,.05,q.y));
        float body=max(abs(q.x)-slope,q.y-.50);
        float d=-.05*log(exp(-hood/.05)+exp(-body/.05));
        for(int i=0;i<2;i++){
            float side=i==0?1.:-1.;
            float reach=.5+.5*sin(beat*2.3+seed*4.+side);
            vec2 a=vec2(side*.22,.24),e=vec2(side*(.36+.05*reach),-.04+.10*reach),w=vec2(side*(.33-.13*reach),.20+.18*reach);
            vec2 u=q-a,m=e-a;
            float arm=length(u-m*clamp(dot(u,m)/dot(m,m),0.,1.))-.048;
            u=q-e;m=w-e;
            float along=clamp(dot(u,m)/dot(m,m),0.,1.);
            // Long fingers, as nicks in the end of the arm.
            float fore=length(u-m*along)-mix(.042,.022,along)+.014*smoothstep(.72,1.,along)*sin(dot(u,vec2(m.y,-m.x))*560.);
            d=min(d,min(arm,fore));
        }
        float threads=field(vec2(q.x*13.+seed*5.+drift*2.,q.y*1.1-beat*1.4));
        float wisp=field(q*vec2(5.,2.4)+vec2(seed,-beat*2.6));
        float torn=d+.20*(mix(wisp,threads,.5)-.42)*(.25+1.1*low);
        float inside=smoothstep(.07,-.10,torn);
        float rim=line(torn,.034)*(.45+.75*wisp);
        // The face: a skull's sockets and an open mouth, dark in the glow under the hood.
        vec2 f=h+vec2(.005,.030);
        float face=smoothstep(.02,-.03,length(f*vec2(1.35,1.))-.135);
        float eyes=smoothstep(.040,.018,length((vec2(abs(f.x)-.046,f.y-.022)+vec2(0.,.25*(abs(f.x)-.046)))*vec2(1.,1.25)));
        float mouth=smoothstep(.036,.014,length((f+vec2(0.,.068))*vec2(1.35,.62)));
        float spark=line(length(vec2(abs(f.x)-.046,f.y-.020)),.010);
        float fade=smoothstep(-1.,-.25,q.y);
        vec3 smoke=mix(vec3(.26,.045,.004),vec3(1.25,.40,.045),pow(mix(wisp,threads,.65),2.2)*2.3)*mix(.75,1.15,smoothstep(-.6,.5,q.y));
        c=(inside*smoke+rim*vec3(1.35,.50,.08))*fade;
        c=mix(c,vec3(1.45,.80,.26),.55*face);
        c=mix(c,vec3(.050,.012,.004),clamp(eyes+mouth,0.,1.)*face);
        c+=spark*face*vec3(3.,1.1,.20);
        cover=clamp(.34*inside*fade*(.5+threads)+.42*face,0.,.8);
    }else{
        // An arrow of light.
        float a=abs(uv.y);
        c=line(a,.30)*vec3(2.8,4.6,3.6)+line(a,.75)*tint.rgb*2.2*(1.-a*a);
        cover=.5*line(a,.5);
    }
    frag=vec4(c*show,clamp(cover*show,0.,1.));
}
