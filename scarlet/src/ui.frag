precision mediump float;
uniform sampler2D picture;
uniform sampler2D glass;
varying highp vec2 tex;
varying vec2 screen;
// Long numbers, as in ui.vert.
varying highp vec4 shape;
varying vec4 color;
varying vec4 options;
// Dim menus (Quick Settings): 1, or 0.3. The video below the window is not drawn here, so it keeps its brightness.
uniform float light;
// Coloured glass (tints.rs): the picture loses some of its own colour, is multiplied and then lit from above. Every step caps
// each channel, so white text stays readable on any picture. Below 0: no colour.
uniform vec3 tintMul;
uniform vec4 tintAdd;
uniform vec4 tintLine;
vec3 stain(vec3 v,float y){
 if(tintLine.w<0.)return v;
 v=mix(v,vec3(dot(v,vec3(.3,.59,.11))),tintLine.w)*tintMul;
 return 1.-(1.-v)*(1.-tintAdd.rgb*mix(1.,tintAdd.w,y));
}
// x: how far a point lies outside a rounded corner. Along the straight sides no root is taken: the GPU's short numbers would blur
// the 1 px lines there. y: how wide the fade over that edge is: a pixel along the straight sides, which stay sharp, and up to
// almost two on a diagonal. The TV shows every pixel four times as large, and a narrower fade shows there as steps.
highp vec2 edge(highp vec2 q,highp float r){
 if(min(q.x,q.y)<=0.)return vec2(max(q.x,q.y)-r,1.);
 highp float l=length(q);
 // A square corner (r 0.01) has none.
 return vec2(l-r,1.+1.1*min(r,1.)*min(q.x,q.y)/l);
}
// How much of a pixel lies inside the shape, or inside a line of this width along its edge.
float within(highp vec2 q,highp float r,float line){
 highp vec2 e=edge(q,r);
 return clamp(.5-(e.x+line)/e.y,0.,1.);
}
// Dark gradients show steps on an OLED: a little noise, half a step at most, hides them.
vec4 dither(vec3 c){
 highp vec2 f=floor(shape.xy)+960.;
 highp float n=fract(52.9829*fract(dot(f,vec2(.06711,.005837))));
 return vec4(c+(n-.5)/255.,color.a);
}
void shade(){
 float r=options.x;
 float mode=options.y;
 // Asked for in the order of how much of a page they cover: the wallpaper, a hero, then the small ones.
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
  }else if(options.w==3.){
   // A poster at the right of a title page: its own shade under the header.
   a=(1.-smoothstep(.5,1.,p.y))*smoothstep(0.,.55,p.x);
   c*=1.-.4*(1.-smoothstep(0.,.24,p.y));
  }else if(options.w==1.)a*=smoothstep(0.,.55,p.x);else c*=.5+.5*p.x;
  gl_FragColor=vec4(c,a*color.a);return;
 }
 // Letters, square fills, images and the full-screen scrim need no rounded edge.
 if(r==0. && options.z==0.){
  if(mode==0.0){gl_FragColor=color;return;}
  if(mode==1.0){gl_FragColor=color*texture2D(picture,tex);return;}
  if(mode==2.0){gl_FragColor=vec4(color.rgb,color.a*texture2D(picture,tex).a);return;}
  if(mode==3.0){gl_FragColor=vec4(stain(texture2D(glass,vec2(screen.x,1.-screen.y)).rgb*(1.-options.w)+color.rgb,tex.y),color.a);return;}
 }
 // Rounded shapes, pictures, glass, shadows and outlines are none of these.
 if(mode>3.5 && mode!=10.0 && mode!=17.0){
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
  float a=options.w==3. ? (1.-tex.y*tex.y)*(1.-tex.y*tex.y) : options.w==2. ? .85*tex.x : options.w==1. ?
    min(min(tex.y*2.22,.533+(tex.y-.24)*1.262),1.) :
    min(.98-.721*tex.y,1.298*(1.-tex.y));
  gl_FragColor=vec4(color.rgb,a*color.a);return;
 }
 if(mode==15.0){
  // Aurora's Liquid Glass catalog field: purple at the top left, blue at the bottom right.
  vec3 c=vec3(.043,.063,.125);
  c=mix(c,vec3(.278,.161,.353),max(0.,1.-length((screen-vec2(.07,0.))/vec2(1.315,1.414))/.65));
  c=mix(c,vec3(.09,.212,.349),max(0.,1.-length((screen-vec2(.91,.8))/vec2(1.287,1.131))/.65));
  gl_FragColor=dither(c);return;
 }
 if(mode==18.0){
  // Blue Crimson: blue light from the top left, crimson from the bottom right. options.z: how much of the wallpaper is in it,
  // graded into the same two colours.
  float b=max(0.,1.-length((screen-vec2(.08,0.))/vec2(1.05,1.15)));
  float k=max(0.,1.-length((screen-vec2(.96,1.05))/vec2(.95,1.05)));
  b=b*b*(3.-2.*b);k=k*k*(3.-2.*k);
  vec3 c=mix(vec3(.027,.039,.094),vec3(.071,.188,.431),.92*b);
  c=mix(c,vec3(.416,.071,.188),.9*k);
  if(options.z>0.){
   vec3 w=texture2D(picture,tex).rgb;
   w=mix(vec3(dot(w,vec3(.2126,.7152,.0722))),w,.55);
   w*=mix(vec3(.55,.72,1.25),vec3(1.25,.62,.78),smoothstep(.15,.85,(screen.x+screen.y)*.5));
   c=mix(c,min(w*.8,1.),options.z);
  }
  gl_FragColor=dither(c);return;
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
 }
 highp vec2 q=abs(shape.xy)-shape.zw+r;
 highp vec2 e=edge(q,r);
 highp float d=e.x;
 if(mode==10.0){
  float falloff=1.-smoothstep(-options.z,options.z,d+options.z);
  // A shape thinner than the blur casts less: across each axis it cannot be darker than its own width allows.
  highp vec2 p=abs(shape.xy),h=shape.zw-options.z;
  vec2 k=smoothstep(-options.z,options.z,p+h)-smoothstep(-options.z,options.z,p-h);
  falloff=min(falloff,k.x*k.y);
  gl_FragColor=vec4(color.rgb,color.a*falloff);return;
 }
 // As a browser fills a shape: a pixel counts by how much of it lies inside, so a straight edge on the pixel grid is sharp.
 float mask=r>0.?clamp(.5-d/e.y,0.,1.):1.;
 // Inside its 1 px line, which is as thick around a corner as along a side.
 float body=clamp(.5-(d+1.)/e.y,0.,1.);
 vec4 c=color;
 if(mode==1.0)c*=texture2D(picture,tex);
 if(options.z>0. && (mode==0.0 || mode==17.0)){
  // A resting button's lit top line; mode 17 is a 1 px outline with that line, over what is already drawn.
  float in0=mode==0.0?mask:body;
  float lit=in0*(1.-within(abs(shape.xy-vec2(0.,1.))-shape.zw+r,r,mode==0.0?0.:1.))*options.z;
  float a=mode==0.0?c.a*mask:c.a*(mask-body);
  gl_FragColor=vec4(mix(c.rgb,tintLine.rgb,lit),1.-(1.-a)*(1.-lit));return;
 }
 if(mode==3.0){
  // Aurora's glass, edge by edge: a 1 px border of white over the picture itself (the dark tint ends inside it), a lit line
  // under the top border, and on panels a dark one over the bottom border. tex.x: the top line in whole hundredths plus the
  // border; tex.y: how far down the surface; options.z: bottom.
  vec3 frosted=texture2D(glass,vec2(screen.x,1.-screen.y)).rgb;
  vec3 inside=stain(frosted*(1.-options.w)+color.rgb,tex.y);
  float top=floor(tex.x)*.01,border=fract(tex.x);
  // The border has one colour all around: another one on the straight sides would end at every corner.
  vec3 rim=mix(inside,tintLine.rgb,border);
  float lit=within(abs(shape.xy-vec2(0.,1.))-shape.zw+r,r,1.);
  float low=within(abs(shape.xy+vec2(0.,1.))-shape.zw+r,r,1.);
  inside=mix(inside,tintLine.rgb,body*(1.-lit)*top)*(1.-body*(1.-low)*options.z);
  c=vec4(mix(rim,inside,body),color.a);
 }
 if(mode==4.0){
  float y=screen.y;
  c.rgb=mix(vec3(.044,.1,.23),vec3(.126,.245,.416),smoothstep(.0,.48,y));
  c.rgb=mix(c.rgb,vec3(.85,.51,.36),smoothstep(.44,.74,y));
  c.rgb=mix(c.rgb,vec3(.165,.14,.31),smoothstep(.72,1.,y));
 }
 if(mode==5.0)c.a*=.30*max(0.,1.-screen.y/.24)+.45*max(0.,(screen.y-.66)/.34);
 if(mode==6.0)c.a*=.22*max(0.,1.-screen.y/.20)+.34*max(0.,(screen.y-.62)/.38);
 gl_FragColor=vec4(c.rgb,c.a*mask);
}
void main(){
 shade();
 gl_FragColor.rgb*=light;
}
