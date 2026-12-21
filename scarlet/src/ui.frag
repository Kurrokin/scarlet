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
 // Square fills, images and the full-screen scrim need no rounded edge.
 if(r==0. && options.z==0.){
  if(mode==0.0){gl_FragColor=color;return;}
  if(mode==1.0){gl_FragColor=color*texture2D(picture,tex);return;}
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
  gl_FragColor=vec4(texture2D(picture,tex).rgb*(1.-dim),1.);
  return;
 }
 if(mode==9.0){
  // Keep the leading edge of the inset Watched artwork under solid color.
  float left=options.w==1. ? 1.-smoothstep(.23,.73,tex.x) : .5*(1.-tex.x);
  gl_FragColor=vec4(color.rgb,max(left,smoothstep(.45,1.,tex.y)));return;
 }
 if(mode==8.0){
  float f=length(tex*2.-1.);
  float hot=1.-smoothstep(0.,.75,f);
  float a=f<.3?1.-.5*f:.85*clamp((1.-f)/.7,0.,1.);
  gl_FragColor=vec4(mix(color.rgb,vec3(1.),hot*.84),a*color.a);return;
 }
 if(mode==7.0){gl_FragColor=texture2D(picture,tex)*color.a;return;}
 if(mode==2.0){gl_FragColor=vec4(color.rgb,color.a*texture2D(picture,tex).a);return;}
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
