// Loose hair stirs in the wind, more the further it hangs from the head. Both the solid hair and the strands on it
// use this, so that they move as one. `beat` is the second of the loop, and each wave fits the loop's six seconds.
uniform float beat;
vec3 flutter(vec3 at){
    int id=material%10;
    if(id!=1 && id!=3 && id!=4 && id!=5) return vec3(0.);
    vec3 from=at-vec3(.02,id==3?1.86:1.82,0.);
    float loose=smoothstep(.10,.34,length(from));
    // Behind and beside the face it is free. The beard in front hangs by its own weight.
    loose*=1.-.8*smoothstep(.02,.10,from.x);
    float t=beat*1.0471976,s=length(from)*11.;
    return loose*.020*vec3(sin(3.*t-s)+.5*sin(7.*t-1.7*s+at.z*20.),.6*sin(4.*t-1.2*s+1.),sin(2.*t-s+2.)+.6*sin(5.*t-1.4*s+at.y*14.));
}
