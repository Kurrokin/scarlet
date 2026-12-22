attribute vec2 position;
attribute vec2 uv;
attribute vec4 box;
attribute vec4 tint;
attribute vec4 material;
// Places are kept in long numbers: short ones put a corner up to a quarter of a pixel away, and a letter's edge between two
// pixels of its picture, which made every edge and all text soft.
varying highp vec2 tex;
varying mediump vec2 screen;
varying highp vec4 shape;
varying mediump vec4 color;
varying mediump vec4 options;
void main(){
 highp vec2 at=position/vec2(1920.,1080.);
 gl_Position=vec4(at*vec2(2.,-2.)+vec2(-1.,1.),0.,1.);
 screen=at;
 tex=uv;shape=box;color=tint;options=material;
}
