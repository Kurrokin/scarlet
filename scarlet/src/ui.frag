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
 if(mode==2.0){gl_FragColor=vec4(color.rgb,color.a*texture2D(picture,tex).a);return;}
 vec2 q=abs(shape.xy)-shape.zw+r;
 float d=length(max(q,0.0))+min(max(q.x,q.y),0.0)-r;
 float mask=1.-smoothstep(-1.,0.,d);
 vec4 c=color;
 if(mode==1.0)c*=texture2D(picture,tex);
 if(mode==3.0){
  vec3 frosted=texture2D(glass,vec2(screen.x,1.-screen.y)).rgb;
  float l=dot(frosted,vec3(0.2126,0.7152,0.0722));
  vec3 boosted=mix(vec3(l),frosted,1.35);
  c=vec4(mix(boosted,color.rgb,options.w)+0.065*(1.-tex.y),color.a);
 }
 if(mode==4.0){
  float y=screen.y;
  c.rgb=mix(vec3(.044,.1,.23),vec3(.126,.245,.416),smoothstep(.0,.48,y));
  c.rgb=mix(c.rgb,vec3(.85,.51,.36),smoothstep(.44,.74,y));
  c.rgb=mix(c.rgb,vec3(.165,.14,.31),smoothstep(.72,1.,y));
 }
 if(mode==5.0)c.a*=.3*(1.-smoothstep(.0,.24,screen.y))+.45*smoothstep(.66,1.,screen.y);
 c.rgb=mix(c.rgb,vec3(1.),options.z*smoothstep(-2.,-.5,d));
 gl_FragColor=vec4(c.rgb,c.a*mask);
}
