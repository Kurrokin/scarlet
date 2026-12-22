precision mediump float;
uniform sampler2D picture;
uniform sampler2D glass;
varying vec2 tex;
varying vec2 screen;
varying vec4 shape;
varying vec4 color;
varying vec4 options;
void main(){
 float r=options.x;
 float mode=options.y;
 // Letters, square fills, images and the full-screen scrim need no rounded edge.
 if(r==0. && options.z==0.){
  if(mode==0.0){gl_FragColor=color;return;}
  if(mode==1.0){gl_FragColor=color*texture2D(picture,tex);return;}
  if(mode==2.0){gl_FragColor=vec4(color.rgb,color.a*texture2D(picture,tex).a);return;}
  if(mode==3.0){gl_FragColor=vec4(texture2D(glass,vec2(screen.x,1.-screen.y)).rgb*(1.-options.w)+color.rgb,color.a);return;}
 }
 if(mode==14.0){
  vec2 p=tex*2.-1.;
  float r=length(p);
  float ring=smoothstep(.70,.78,r)*(1.-smoothstep(.93,1.,r));
  float arc=smoothstep(.65,.72,dot(p,options.zw)/max(r,.01));
  gl_FragColor=vec4(color.rgb,ring*mix(.16,1.,arc)*color.a);return;
 }
 if(mode==13.0){
  float horizontal=.867*(1.-min(1.,tex.x/.92));
  float vertical=max(0.,(tex.y-.1)/.9);
  gl_FragColor=vec4(.03,.034,.065,1.-(1.-horizontal)*(1.-vertical));return;
 }
 if(mode==12.0){
  float a=options.w==2. ? .85*tex.x : options.w==1. ?
    min(min(tex.y*2.22,.533+(tex.y-.24)*1.262),1.) :
    min(.98-.721*tex.y,1.298*(1.-tex.y));
  gl_FragColor=vec4(color.rgb,a*color.a);return;
 }
 if(mode==11.0){
  float dim=options.w==1.0 ? .22*max(0.,1.-screen.y/.20)+.34*max(0.,(screen.y-.62)/.38)
                            : .30*max(0.,1.-screen.y/.24)+.45*max(0.,(screen.y-.66)/.34);
  // The page's own scrim in the same pass.
  gl_FragColor=vec4(mix(texture2D(picture,tex).rgb*(1.-dim),color.rgb,options.z),color.a);
  return;
 }
 if(mode==16.0){
  // Hero art melts into the page: fades at the bottom, and from the left (Watched) or darker on the left.
  vec2 p=shape.xy/shape.zw*.5+.5;
  float a=1.-smoothstep(.42,1.,p.y);
  vec3 c=texture2D(picture,tex).rgb;
  if(options.w==2.){
   // Title page (Aurora .wdHeroBg): shaded from the left and at the top and bottom edges, over the page's own colours.
   float l=max(.78-.917*p.x,max(.06,.735-.8235*p.x));
   float t=max(.48-.842*p.y,max(.115+.1176*p.y,.857*p.y-.417));
   a=clamp(min(1.513-1.167*p.y,2.604-2.77*p.y),0.,1.);
   c*=(1.-l)*(1.-t);
  }else if(options.w==1.)a*=smoothstep(0.,.55,p.x);else c*=.5+.5*p.x;
  gl_FragColor=vec4(c,a*color.a);return;
 }
 if(mode==15.0){
  // Aurora's Liquid Glass catalog field: purple at the top left, blue at the bottom right.
  vec3 c=vec3(.043,.063,.125);
  c=mix(c,vec3(.278,.161,.353),max(0.,1.-length((screen-vec2(.07,0.))/vec2(1.315,1.414))/.65));
  c=mix(c,vec3(.09,.212,.349),max(0.,1.-length((screen-vec2(.91,.8))/vec2(1.287,1.131))/.65));
  gl_FragColor=vec4(c,1.);return;
 }
 if(mode==9.0){
  if(options.w==2.){
   // Title page: shade from the left, and the picture fades out before the episodes.
   float l=.78*(1.-smoothstep(0.,.82,tex.x));
   float b=max(.16,smoothstep(.44,.94,tex.y));
   gl_FragColor=vec4(color.rgb,(1.-(1.-l)*(1.-b))*color.a);return;
  }
  // Keep the leading edge of the inset Watched artwork under solid color.
  float left=options.w==1. ? 1.-smoothstep(.23,.73,tex.x) : .5*(1.-tex.x);
  gl_FragColor=vec4(color.rgb,max(left,smoothstep(.45,1.,tex.y))*color.a);return;
 }
 if(mode==8.0){
  float f=length(tex*2.-1.);
  float hot=1.-smoothstep(0.,.75,f);
  float a=f<.3?1.-.5*f:.85*clamp((1.-f)/.7,0.,1.);
  gl_FragColor=vec4(mix(color.rgb,vec3(1.),hot*.84),a*color.a);return;
 }
 if(mode==7.0){gl_FragColor=texture2D(picture,tex)*color.a;return;}
 vec2 q=abs(shape.xy)-shape.zw+r;
 float d=length(max(q,0.0))+min(max(q.x,q.y),0.0)-r;
 if(mode==10.0){
  float falloff=1.-smoothstep(-options.z,options.z,d+options.z);
  gl_FragColor=vec4(0.,0.,0.,color.a*falloff);return;
 }
 float mask=r==0.?1.:1.-smoothstep(-1.,0.,d);
 vec4 c=color;
 if(mode==1.0)c*=texture2D(picture,tex);
 if(mode==3.0){
  vec3 frosted=texture2D(glass,vec2(screen.x,1.-screen.y)).rgb;
  c=vec4(frosted*(1.-options.w)+color.rgb,color.a);
 }
 if(mode==4.0){
  float y=screen.y;
  c.rgb=mix(vec3(.044,.1,.23),vec3(.126,.245,.416),smoothstep(.0,.48,y));
  c.rgb=mix(c.rgb,vec3(.85,.51,.36),smoothstep(.44,.74,y));
  c.rgb=mix(c.rgb,vec3(.165,.14,.31),smoothstep(.72,1.,y));
 }
 if(mode==5.0)c.a*=.30*max(0.,1.-screen.y/.24)+.45*max(0.,(screen.y-.66)/.34);
 if(mode==6.0)c.a*=.22*max(0.,1.-screen.y/.20)+.34*max(0.,(screen.y-.62)/.38);
 float rim=options.z*smoothstep(-2.,-.5,d);
 if(mode==3.0 && options.z>0.2)rim+=.22*(1.-smoothstep(1.,2.5,shape.y+shape.w));
 c.rgb=mix(c.rgb,vec3(1.),rim);
 gl_FragColor=vec4(c.rgb,c.a*mask);
}
