precision mediump float;
uniform sampler2D picture;
uniform vec2 stepSize;
varying vec2 tex;
void main(){
 // Linear filtering combines adjacent Gaussian taps. Two passes at 1/12 resolution.
 vec3 c=texture2D(picture,tex).rgb*.227027;
 vec2 a=stepSize*1.384615, b=stepSize*3.230769;
 c+=(texture2D(picture,tex+a).rgb+texture2D(picture,tex-a).rgb)*.316216;
 c+=(texture2D(picture,tex+b).rgb+texture2D(picture,tex-b).rgb)*.070270;
 // Apply saturation once on the last, low-resolution pass.
 if(stepSize.y>0.) {
  float l=dot(c,vec3(.2126,.7152,.0722));
  c=clamp(mix(vec3(l),c,1.35),0.,1.);
 }
 gl_FragColor=vec4(c,1.);
}
