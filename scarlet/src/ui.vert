attribute vec2 position;
attribute vec2 uv;
attribute vec4 box;
attribute vec4 tint;
attribute vec4 material;
varying mediump vec2 tex;
varying mediump vec2 screen;
varying mediump vec4 shape;
varying mediump vec4 color;
varying mediump vec4 options;
void main(){
 screen=position/vec2(1920.,1080.);
 gl_Position=vec4(screen*vec2(2.,-2.)+vec2(-1.,1.),0.,1.);
 tex=uv;shape=box;color=tint;options=material;
}
