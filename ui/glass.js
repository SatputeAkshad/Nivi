// Liquid glass: the app sends a picture of what is behind the island. The
// graphics card blurs it and bends it where it meets the rounded rim.

const SHADER=`#version 300 es
precision highp float;
uniform sampler2D picture;
uniform vec2 size;      // the island, in page pixels
uniform vec4 box;       // where the picture sits, seen from the island
uniform vec2 radius;    // top and bottom corners
uniform float frost;
out vec4 colour;
vec3 frosted(vec2 p){
  vec2 uv=(p-box.xy)/box.zw;
  float level=log2(max(frost*.3,1.));
  vec3 sum=textureLod(picture,uv,level).rgb;
  // Points on a spiral spread the blur evenly.
  for(int i=1;i<16;i++){
    float a=float(i)*2.39996,r=frost*sqrt(float(i)/16.)*1.4;
    sum+=textureLod(picture,uv+vec2(cos(a),sin(a))*r/box.zw,level).rgb;
  }
  return sum/16.;
}
void main(){
  vec2 p=vec2(gl_FragCoord.x,size.y-gl_FragCoord.y);
  vec2 from=p-size*.5;
  float r=min(from.y<0.?radius.x:radius.y,min(size.x,size.y)*.5);
  vec2 q=abs(from)-size*.5+r;
  float inside=-(length(max(q,0.))+min(max(q.x,q.y),0.)-r);
  // Which way the nearest edge lies.
  vec2 out_=max(q.x,q.y)>0.?normalize(max(q,0.)):(q.x>q.y?vec2(1,0):vec2(0,1));
  out_*=sign(from);
  float rim=clamp(size.y*.16,7.,30.);
  float bend=pow(1.-clamp(inside/rim,0.,1.),2.2)*rim*.95;
  // Red and blue bend a touch differently, as light does in a lens.
  vec3 c=vec3(frosted(p+out_*bend*1.08).r,frosted(p+out_*bend).g,frosted(p+out_*bend*.92).b);
  float grey=dot(c,vec3(.213,.715,.072));
  // Only bright things are dimmed, so white words stay readable over them.
  float dim=mix(.96,.6,smoothstep(.5,.95,grey));
  colour=vec4(clamp(mix(vec3(grey),c,1.6)*dim,0.,1.),1.);
}`;

let gl=null,uniforms={},behindBox=null,behindBusy=false,behindNext=null,painting=false;
function setUpGlass(){
  gl=$('#behind').getContext('webgl2',{antialias:false,powerPreference:'low-power'});
  if(!gl)return;
  const program=gl.createProgram();
  for(const[type,code]of[[gl.VERTEX_SHADER,'#version 300 es\nvoid main(){gl_Position=vec4(gl_VertexID==1?3:-1,gl_VertexID==2?3:-1,0,1);}'],[gl.FRAGMENT_SHADER,SHADER]]){
    const part=gl.createShader(type);gl.shaderSource(part,code);gl.compileShader(part);gl.attachShader(program,part);
  }
  gl.linkProgram(program);
  if(!gl.getProgramParameter(program,gl.LINK_STATUS)){gl=null;return}
  gl.useProgram(program);
  for(const n of['size','box','radius','frost'])uniforms[n]=gl.getUniformLocation(program,n);
  gl.bindTexture(gl.TEXTURE_2D,gl.createTexture());
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR_MIPMAP_LINEAR);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
}
// Draws the glass for where the island is at this moment.
function paintGlass(){
  if(!gl||!behindBox)return;
  const box=island(),w=box.offsetWidth,h=box.offsetHeight,c=$('#behind');
  if(c.width!==w||c.height!==h){c.width=w;c.height=h}
  const r=box.getBoundingClientRect(),look=getComputedStyle(box),[x,y,pw,ph]=behindBox;
  gl.viewport(0,0,w,h);
  gl.uniform2f(uniforms.size,w,h);
  gl.uniform4f(uniforms.box,x-r.left,y-r.top,pw,ph);
  gl.uniform2f(uniforms.radius,parseFloat(look.borderTopLeftRadius)||0,parseFloat(look.borderBottomLeftRadius)||0);
  gl.uniform1f(uniforms.frost,prefs.frost);
  gl.drawArrays(gl.TRIANGLES,0,3);
}
// Repaints every frame for as long as the island is moving.
function followIsland(){
  if(painting)return;
  painting=true;
  requestAnimationFrame(function step(){
    paintGlass();
    if(island().getAnimations().length)requestAnimationFrame(step);else painting=false;
  });
}
window.behind=async(n,x,y,w,h)=>{
  if(!gl)return;
  // Only the newest picture is worth fetching.
  if(behindBusy){behindNext=[n,x,y,w,h];return}
  behindBusy=true;
  try{
    const picture=await createImageBitmap(await(await fetch('behind?'+n)).blob(),{premultiplyAlpha:'none',imageOrientation:'none'});
    gl.texImage2D(gl.TEXTURE_2D,0,gl.RGB,gl.RGB,gl.UNSIGNED_BYTE,picture);
    gl.generateMipmap(gl.TEXTURE_2D);picture.close();
    behindBox=[x,y,w,h];island().classList.add('lit');followIsland();
  }catch{}
  behindBusy=false;
  if(behindNext){const next=behindNext;behindNext=null;window.behind(...next)}
};
function startGlass(){
  setUpGlass();
  new ResizeObserver(followIsland).observe(island());
  island().addEventListener('transitionrun',followIsland);
}
