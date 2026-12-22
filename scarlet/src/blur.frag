precision highp float;
uniform sampler2D picture;
uniform vec2 stepSize;
varying highp vec2 tex;
// Aurora's glass picture (app/main.js bakeGlass): the wallpaper at a sixth of its size, blurred by 4 px there, then richer in
// colour. Two passes; stepSize is one pixel along the pass, and zero for the first pass that only makes the picture small.
void main(){
 vec3 c=vec3(0.);
 if(stepSize.x+stepSize.y==0.){
  // Every pixel of the 6 x 6 block counts once: nine samples between four pixels each.
  for(int y=-1;y<=1;y++)for(int x=-1;x<=1;x++)c+=texture2D(picture,tex+vec2(x,y)*vec2(1./960.,1./540.)).rgb;
  gl_FragColor=vec4(c/9.,1.);return;
 }
 // Gaussian of 4 px, two neighbours in one sample.
 c=texture2D(picture,tex).rgb*.09995;
 c+=(texture2D(picture,tex+stepSize*1.4766).rgb+texture2D(picture,tex-stepSize*1.4766).rgb)*.18502;
 c+=(texture2D(picture,tex+stepSize*3.4454).rgb+texture2D(picture,tex-stepSize*3.4454).rgb)*.13604;
 c+=(texture2D(picture,tex+stepSize*5.4144).rgb+texture2D(picture,tex-stepSize*5.4144).rgb)*.07820;
 c+=(texture2D(picture,tex+stepSize*7.3838).rgb+texture2D(picture,tex-stepSize*7.3838).rgb)*.03513;
 c+=(texture2D(picture,tex+stepSize*9.3536).rgb+texture2D(picture,tex-stepSize*9.3536).rgb)*.01233;
 c+=(texture2D(picture,tex+stepSize*11.324).rgb+texture2D(picture,tex-stepSize*11.324).rgb)*.00330;
 if(stepSize.y>0.){
  float l=dot(c,vec3(.2126,.7152,.0722));
  c=clamp(mix(vec3(l),c,1.35),0.,1.);
 }
 gl_FragColor=vec4(c,1.);
}
