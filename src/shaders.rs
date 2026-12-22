//! GLSL. The sunset is one function, `sky()`: it paints the backdrop, lights the scene and is what the paint reflects.

pub const COMMON: &str = r#"#version 300 es
precision highp float;
precision highp sampler2DShadow;
uniform vec3 uSun;
uniform float uTime;
float h21(vec2 p){ p=fract(p*vec2(123.34,456.21)); p+=dot(p,p+45.32); return fract(p.x*p.y); }
float noise(vec2 p){
  vec2 i=floor(p), f=fract(p); f=f*f*(3.-2.*f);
  return mix(mix(h21(i),h21(i+vec2(1,0)),f.x),mix(h21(i+vec2(0,1)),h21(i+vec2(1,1)),f.x),f.y);
}
float sat(float x){ return clamp(x,0.,1.); }
vec3 sky(vec3 d){
  float y=max(d.y,0.);
  float s=max(dot(d,uSun),0.);
  vec2 h=normalize(d.xz+vec2(1e-5)), sh=normalize(uSun.xz);
  float az=pow(max(dot(h,sh)*.5+.5,0.),3.);
  vec3 hor=mix(vec3(.50,.47,.50),vec3(1.42,.80,.33),az);
  vec3 mid=mix(vec3(.42,.45,.53),vec3(1.12,.84,.50),az);
  vec3 zen=vec3(.26,.32,.43);
  vec3 c=mix(hor,mid,1.-exp(-y*9.));
  c=mix(c,zen,1.-exp(-y*1.5));
  float s8=s*s; s8*=s8; s8*=s8;
  c+=vec3(1.5,.85,.36)*(s8*s8*s8*.30);
  c+=vec3(1.1,.62,.22)*pow(s,260.)+vec3(26.,18.,10.)*pow(s,9000.);
  return c;
}
"#;

pub const FULL_VS: &str = r#"#version 300 es
out vec2 vUv;
void main(){ vec2 p=vec2(gl_VertexID==1?3.:-1., gl_VertexID==2?3.:-1.); vUv=p*.5+.5; gl_Position=vec4(p,1.,1.); }"#;

/// Sky, tree line and the race track, all from the view ray.
pub const BACK_FS: &str = r#"
in vec2 vUv; out vec4 o;
uniform mat4 uInv; uniform vec3 uEye; uniform mat4 uShadowM; uniform sampler2DShadow uShadow;
uniform vec4 uCars[2];      // middle, present, turned by, half length
uniform vec4 uName;         // centre x,z of the letters, half width, how far they are up
uniform vec2 uNameDir;
float boxd(vec2 p, vec2 b){ vec2 q=abs(p)-b; return length(max(q,0.))+min(max(q.x,q.y),0.); }
void main(){
  vec4 f=uInv*vec4(vUv*2.-1.,1.,1.); vec3 d=normalize(f.xyz/f.w-uEye);
  vec3 c;
  if(d.y>=0.){
    c=sky(d);
    float a=atan(d.z,d.x);
    float cl=noise(vec2(a*5.,d.y*42.))*noise(vec2(a*13.+7.,d.y*90.));
    c*=1.+(cl-.25)*.16*exp(-d.y*3.);
    // far trees and a grandstand, sunk in haze
    float t=.010+.013*noise(vec2(a*22.,1.))+.007*noise(vec2(a*90.,3.));
    t=mix(t,.021,step(.86,noise(vec2(floor(a*16.),9.))));
    c=mix(c,mix(vec3(.17,.13,.10),sky(vec3(d.x,0.,d.z)),.42),smoothstep(t+.0012,t-.0012,d.y));
  } else {
    float k=-uEye.y/d.y; vec3 p=uEye+d*k; float px=k*.0012+.002; float dist=length(p-uEye);
    // the track bends away behind the coach
    float cz=1.5+.0052*p.x*p.x+.045*p.x, q=p.z-cz; float slope=1./sqrt(1.+pow(.0104*p.x+.045,2.)); q*=slope;
    float near=exp(-dist*.045);
    float grain=mix(.5,noise(p.xz*38.),near)*.6+noise(p.xz*5.)*.25+noise(p.xz*.6)*.35;
    vec3 asph=vec3(.062,.072,.092)*(.55+grain*.8);
    float groove=noise(vec2(p.x*.05,q*1.7)); asph*=.82+.34*groove;
    float crack=abs(noise(p.xz*.33+noise(p.xz*1.3)*.6)-.5); asph*=mix(1.,.72,smoothstep(.0045+px*.4,.0,crack)*near);
    vec3 grass=mix(vec3(.10,.125,.035),vec3(.20,.19,.07),noise(p.xz*.23))*(.6+.7*mix(.5,noise(p.xz*17.),near));
    vec3 sand=vec3(.40,.27,.17)*(.8+.35*noise(p.xz*.9));
    float aq=abs(q), W=16.;
    c=mix(grass,asph,smoothstep(W+1.3+px,W+1.3-px,aq));
    c=mix(c,sand,smoothstep(27.,28.5,aq)*step(q,0.));
    c=mix(c,vec3(.62)*(.75+.3*grain),smoothstep(.13+px,.13-px,abs(aq-W+.35)));
    float kb=smoothstep(.62+px,.62-px,abs(aq-W-.55));
    float st=fract(p.x*.19); float sa=smoothstep(0.,.02+px*.2,abs(st-.5)-.25+.0);
    vec3 kerb=mix(mix(vec3(.50,.07,.06),vec3(.60,.40,.06),step(.5,fract(p.x*.095))),vec3(.10,.26,.30),sa);
    c=mix(c,kerb*(.7+.4*grain),kb);
    // sun, shadow and the soft dark patch under each coach
    vec4 s=uShadowM*vec4(p+vec3(0.,.02,0.),1.); float lit=1.;
    if(all(lessThan(abs(s.xy-.5),vec2(.497)))){
      lit=0.; for(int i=0;i<4;i++){ vec2 j=vec2(float(i&1)-.5,float(i>>1)-.5)*.0016; lit+=texture(uShadow,vec3(s.xy+j,s.z-.0012)); } lit*=.25;
    }
    float ao=1.;
    for(int i=0;i<2;i++) if(uCars[i].y>.5){
      vec2 r=p.xz-vec2(uCars[i].x,0.); float a=cos(uCars[i].z), e=sin(uCars[i].z);
      float b=boxd(vec2(r.x*a-r.y*e,r.x*e+r.y*a),vec2(uCars[i].w,1.05));
      ao*=1.-.88*exp(-max(b+.25,0.)*1.7);
    }
    vec2 r=p.xz-uName.xy; vec2 l=vec2(dot(r,uNameDir),dot(r,vec2(-uNameDir.y,uNameDir.x)));
    ao*=1.-.55*uName.w*exp(-max(boxd(l,vec2(uName.z,1.1)),0.)*.8);
    vec3 amb=vec3(.74,.78,.95);
    c*=ao*(amb+vec3(3.0,1.8,.95)*lit*(.24+.9*uSun.y));
    // low light skims the asphalt
    float fr=pow(1.-sat(-d.y),6.);
    vec3 rd=reflect(d,normalize(vec3((grain-.6)*.10,1.,(groove-.5)*.10)));
    c+=sky(rd)*fr*.055*ao*(.35+.65*lit)*step(aq,W+1.3);
    vec3 hz=sky(vec3(d.x,.0,d.z)); c=mix(c,hz*.92,1.-exp(-pow(dist/130.,1.35)));
  }
  o=vec4(c,1.);
}"#;

pub const VS: &str = r#"#version 300 es
precision highp float;
layout(location=0) in vec3 aPos; layout(location=1) in vec3 aNor; layout(location=2) in vec4 aCol;
layout(location=3) in vec4 iPos; layout(location=4) in vec4 iCol;
uniform mat4 uVP,uModel; uniform float uSpin;
out vec3 vW,vN,vL; out vec4 vC; flat out vec4 vI;
void main(){
  float s=sin(uSpin), c=cos(uSpin); mat2 r=mat2(c,s,-s,c);
  vec3 p=aPos, n=aNor; p.xy=r*p.xy; n.xy=r*n.xy;
  p.z*=iPos.w; n.z*=iPos.w;          // w mirrors a wheel to the other side
  p+=iPos.xyz; vL=p;
  vec4 w=uModel*vec4(p,1.); vW=w.xyz; vN=mat3(uModel)*n; vC=aCol; vI=iCol;
  gl_Position=uVP*w;
}"#;

/// Shared by the body and everything else: sun with shadow, sky from all sides, a clear coat.
pub const LIGHT: &str = r#"
in vec3 vW,vN,vL; in vec4 vC; flat in vec4 vI; out vec4 o;
uniform vec3 uEye; uniform float uClip; uniform float uInside; uniform float uTurn; uniform float uAisle;
uniform mat4 uShadowM; uniform sampler2DShadow uShadow; uniform vec3 uFabric,uAccent;
float shadow(vec3 p,vec3 n){
  vec4 s=uShadowM*vec4(p+n*.05,1.);
  if(any(greaterThan(abs(s.xy-.5),vec2(.497)))) return 1.;
  float l=0.; for(int i=0;i<4;i++){ vec2 j=vec2(float(i&1)-.5,float(i>>1)-.5)*.0011; l+=texture(uShadow,vec3(s.xy+j,s.z-.0016)); }
  return l*.25;
}
vec3 around(vec3 n){ // what the sky and the track send to a surface facing n
  float az=dot(normalize(n.xz+vec2(1e-4)),normalize(uSun.xz))*length(n.xz);
  vec3 up=vec3(.62,.64,.74), side=mix(vec3(.66,.60,.62),vec3(1.05,.78,.52),az*.5+.5), dn=vec3(.13,.115,.11);
  return n.y>0.?mix(side,up,n.y):mix(side,dn,sqrt(-n.y));
}
vec3 mirror(vec3 r){
  vec3 g=vec3(.10,.095,.10); vec3 s=sky(r);
  return mix(g,s,smoothstep(-.10,.03,r.y));
}
vec3 paint(vec3 base,float rough,float metal,vec3 n,vec3 v,float lit){
  float nl=max(dot(n,uSun),0.); vec3 h=normalize(uSun+v); float nh=max(dot(n,h),0.), nv=max(dot(n,v),.02);
  float a=rough*rough; a*=a; float D=a/(3.14159*pow(nh*nh*(a-1.)+1.,2.));
  vec3 F0=mix(vec3(.045),base,metal); vec3 F=F0+(1.-F0)*pow(1.-nv,5.);
  vec3 c=base*(1.-metal*.8)*(around(n)+vec3(3.6,2.3,1.25)*nl*lit);
  vec3 r=reflect(-v,n); vec3 e=mix(mirror(r),around(r),smoothstep(.12,.7,rough));
  c+=e*F*(1.-rough*.75);
  c+=vec3(3.6,2.3,1.25)*min(D*.25,24.)*F*nl*lit;
  return c;
}
vec3 indoors(vec3 base,float gloss,vec3 n,vec3 v,float lit){
  // the lamps turn with the bus, the sun doesn't
  float sun=max(dot(n,uSun),0.), k=cos(uTurn), s=sin(uTurn); mat3 back=mat3(k,0.,s, 0.,1.,0., -s,0.,k); n=back*n; v=back*v;
  vec3 p=vL; vec3 c=vec3(.23,.19,.17)*(.72+.28*n.y);
  for(int i=0;i<4;i++){
    vec3 l=vec3(-4.9+float(i)*3.0,3.25,uAisle)-p; float d2=dot(l,l); l*=inversesqrt(d2);
    c+=vec3(1.0,.74,.50)*(.25+.75*max(dot(n,l),0.))/(1.+d2*.85);
    c+=vec3(1.,.8,.6)*gloss*pow(max(dot(n,normalize(l+v)),0.),40.)/(1.+d2);
  }
  // dusk through the windows
  c+=vec3(.36,.33,.36)*(.5+.5*abs(n.z))*smoothstep(1.7,2.5,p.y)*.55;
  c+=vec3(1.5,.92,.48)*sun*lit;
  return base*c*mix(.42,1.15,uInside);
}
"#;

/// Seats, cabins, wheels, letters: one shader, the material is in the vertex colour.
pub const SOLID_FS: &str = r#"
uniform float uTiles;     // 1 in the top view
uniform float uIndoor;    // lit by the cabin lamps instead of the sky
uniform vec4 uTint;       // letters: colour, and haze
void main(){
  if(vW.y>uClip) discard;
  float m=vC.w; vec3 n=normalize(vN), v=normalize(uEye-vW); if(dot(n,v)<0.) n=-n;
  vec3 b=vC.rgb; float rough=min(m,1.);
  if(m>3.9&&m<4.1){ if(uTiles<.5) discard; o=vec4(vI.rgb*.80,1.); return; }
  if(uTiles>.5&&m>6.9&&m<7.6) discard;
  if(m>1.9&&m<2.1){ o=vec4(b*mix(1.5,2.1,uInside),1.); return; }
  if(m>2.9&&m<3.1){ o=vec4(vI.rgb*mix(1.2,1.35,uInside),1.); return; }
  if(m>4.9&&m<5.1){ // a looped night drive
    vec2 u=vC.xy; float t=uTime*.7; vec3 c=mix(vec3(1.,.45,.22),vec3(.13,.12,.34),sat((u.y-.42)*2.));
    c+=vec3(1.,.75,.4)*smoothstep(.10,.085,length((u-vec2(.62,.55))*vec2(1.7,1.)));
    float hill=.44+.07*sin(u.x*7.+t*.15)+.04*sin(u.x*17.+t*.3); c=mix(c,vec3(.10,.06,.16),step(u.y,hill));
    if(u.y<.36){ float k=1./(.40-u.y); float w=(u.x-.5)*k; c=vec3(.07,.07,.10);
      c=mix(c,vec3(.9,.8,.5),step(abs(w),.07)*step(.5,fract(k*.5+t))); c=mix(c,vec3(.05,.12,.08),step(1.6,abs(w))); }
    o=vec4(c*mix(.5,1.15,uInside),1.); return; }
  if(m>5.9&&m<6.1){ b=uFabric*mix(1.,.30,vI.w)*(.86+.28*h21(floor(vL.xz*260.)+floor(vL.y*260.))); rough=.95; }
  if(m>6.9&&m<7.1){ b=uFabric*.55; rough=.95; }
  if(m>7.4){ // wood, grain along the coach
    vec3 q=abs(n); float al=q.x>.5?vL.z:vL.x, ac=q.y>.5?vL.z:vL.y; float g=noise(vec2(al*2.2,ac*46.)); float k=noise(vec2(al*.7,ac*9.));
    b*=.62+.5*g+.35*k; if(n.y>.9) b*=.75+.25*smoothstep(.0,.03,abs(fract(vL.z*6.5)-.5)*2.-.02); rough=.42; }
  if(uTint.w>=0.){ // lacquered letters, cut at the ground
    if(vW.y<0.) discard;
    float lit=1.; vec3 c=paint(uTint.rgb,.34,0.,n,v,lit);
    vec3 d=normalize(vW-uEye); o=vec4(mix(c,sky(vec3(d.x,.02,d.z)),uTint.w),1.); return; }
  float lit=shadow(vW,n);
  vec3 c;
  if(uIndoor>.5) c=indoors(b,1.-rough,n,v,lit);
  else c=paint(b,rough,rough<.3?.9:0.,n,v,lit);
  o=vec4(c,1.);
}"#;

/// The body skin. Paint, windows, door and lamps are decided per pixel from where the pixel is on the coach.
pub const SHELL_FS: &str = r#"
uniform int uPart;        // 0 body, 1 door
uniform int uGlass;       // 0 solid pass, 1 glass pass, 2 shadow
uniform vec3 uPaint,uDark; uniform sampler2D uText; uniform float uLamps;
// the model: see `Shape` in mesh.rs
uniform vec3 uAxles,uSign; uniform vec4 uPanes; uniform vec2 uPane; uniform float uTail,uHead; uniform int uFace,uArt;
float line(float d,float w){ float f=fwidth(d); return 1.-smoothstep(w-f,w+f,abs(d)); }
float below(float d){ float f=fwidth(d)+1e-5; return 1.-smoothstep(-f,f,d); }
float row(float y,float a,float b){ return max(a-y,y-b); }
void main(){
  if(vW.y>uClip) discard;
  vec3 p=vL; float x0=vC.x, nose=vC.z; float az=abs(p.z);
  bool two=uPanes.w>0.; float sill=uPanes.x, top=two?uPanes.w:uPanes.y;
  bool side=az>1.04;
  bool door=side&&p.z>0.&&x0>5.18&&x0<6.32&&p.y<3.02;
  if((uPart==1)!=door) discard;
  for(int i=0;i<3;i++) if(az>.8&&length(p.xy-vec2(uAxles[i],.50))<.64) discard;
  // --- where the glass is
  float g=0.; float frame=0.;
  if(door){
    vec2 q=abs(vec2(x0-5.75,p.y-1.72)); float e=max(q.x-.44,q.y-1.12); g=below(e)*(1.-line(p.y-1.25,.03)); frame=1.;
  } else if(side&&x0<5.0){
    float r=row(p.y,uPanes.x,uPanes.y); if(two) r=min(r,row(p.y,uPanes.z,uPanes.w));
    float e=max(row(x0,uTail+.59,4.86),r);
    // whole windows only: stretch them to fill the side
    float span=4.27-uTail, w=span/max(1.,floor(span/uPane.x+.5)); float post=abs(fract((4.86-x0)/w+.5)-.5)*w;
    float d=max(e,uPane.y-post); g=below(d); frame=below(uPane.y>.04?d-.028:e-.11);
  } else if(nose>.02||x0>6.55){
    float e;
    if(uFace==1){ e=max(max(row(p.y,1.62,uHead-.52),az-1.10),.022-az); frame=below(e-.03); }
    else {
      e=uFace==3?min(row(p.y,1.42,2.72),row(p.y,3.04,uHead-.48)):row(p.y,uFace==2?1.30:1.50,uHead-.48);
      e=max(e,az-1.13); frame=below(row(p.y,uFace==2?1.18:1.36,uHead-.08));
    }
    g=below(e)*step(6.6,x0);
  } else if(x0>5.0){
    float d=max(abs(x0-5.78)-.60,row(p.y,1.80,2.95)); if(p.z<0.) g=below(d);
    if(uFace==1) frame=p.z<0.?below(d-.028):0.;
    else frame=below(max(1.62-p.y+(x0-5.)*.20,p.y-top-.11));
    if(uFace==3) g=max(g,below(max(abs(x0-5.75)-.70,row(p.y,3.06,uPanes.w))));
  }
  else if(x0<uTail+.25){ float e=max(row(p.y,2.25,top-.1),az-.95); g=below(e); frame=below(e-.07); }
  bool glass=g>.5;
  if(uGlass==2){ if(glass) discard; o=vec4(1.); return; }
  if((uGlass==1)!=glass) discard;
  vec3 n=normalize(vN), v=normalize(uEye-vW); bool inside=dot(n,v)<0.;
  float lit=shadow(vW,n);
  if(glass){
    if(inside){ o=vec4(vec3(.010,.009,.010),.06); return; }
    float f=.05+.95*pow(1.-max(dot(n,v),0.),5.); vec3 r=reflect(-v,n);
    vec3 c=mirror(r)*f*.95; vec3 h=normalize(uSun+v); c+=vec3(9.,6.,3.)*pow(max(dot(n,h),0.),500.)*lit;
    o=vec4(c+vec3(.010,.011,.014)*.5,nose>.3?.26:.42); return;
  }
  if(inside){ vec3 b=door||frame>.5?vec3(.05):vec3(.72,.62,.53); o=vec4(indoors(b,.1,-n,v,shadow(vW,-n)),1.); return; }
  // --- paint: six patterns, all dark behind the name so it can be read
  float high=uSign.y*.102, name=uSign.z+high+.07, t=(x0-uTail)/(7.45-uTail), stripe=0.;
  vec3 b, lid=uPaint;
  if(uArt==1){ // a wave along the skirt, bright tail
    float e=p.y-(uSign.z-.16+.10*sin(x0*.75+.4))-2.2*smoothstep(.16,.0,t); b=mix(uDark,uPaint,below(e)); stripe=line(e-.06,.024);
  } else if(uArt==2){ // slanted blocks
    float s=x0-p.y*.75-uSign.x+2.1; b=mix(uDark,uPaint,below(s)); stripe=max(line(s-.24,.07),line(s-.52,.035));
  } else if(uArt==3){ // bright, with a dark scoop at the front
    float e=p.y-name-.08+1.5*smoothstep(uSign.x-.1,uSign.x-1.9,x0); b=mix(uPaint,uDark,below(e)); stripe=line(e-.05,.026);
  } else if(uArt==4){ // a belt and a cream roof
    float e=row(p.y,uSign.z-.07,name); b=mix(uPaint,uDark,below(e)); stripe=line(e-.035,.02); lid=vec3(.70,.66,.56);
  } else if(uArt==5){ // dark below, arrows at the back
    b=mix(uPaint,uDark,below(p.y-name)); stripe=line(p.y-name-.04,.02);
    float k=fract((x0-abs(p.y-uSign.z-high*.5)*.7)/.46); stripe=max(stripe,step(k,.42)*below(p.y-name)*step(uSign.z-.07,p.y)*step(x0,min(uAxles.z+.55,uSign.x-.35)));
  } else { // a bright sweep rising to the back
    float e=p.y-(.86+1.02*(1.-t)*(1.-t)); b=mix(uDark,uPaint,below(e)); stripe=line(e-.045,.022); lid=mix(uDark,uPaint,.42);
  }
  float roof=smoothstep(-.05,.05,p.y-top-.16);
  b=mix(b,lid,roof*(1.-frame));
  b=mix(b,uAccent,stripe*(1.-roof));
  float rough=.2, metal=.25;
  // panel gaps
  if(side&&!door&&p.y<sill){ float k=fract((x0+7.05)/1.42)*1.42; b*=1.-.6*line(k-.7,.006); b*=1.-.55*line(p.y-uSign.z+.08,.005)*step(x0,4.9); }
  if(side&&!door){ // the operator's name, read left to right on both sides
    vec2 u=vec2(p.z>0.?x0-uSign.x:uSign.x+uSign.y-x0,p.y-uSign.z)/vec2(uSign.y,high);
    if(all(greaterThan(u,vec2(0.)))&&all(lessThan(u,vec2(1.)))){ vec4 s=texture(uText,vec2(u.x,u.y*.5)); b=mix(b,s.rgb/max(s.a,.001),s.a); rough=.35; metal=0.; }
  }
  if(frame>.5){ b=vec3(.012,.012,.014); rough=.12; metal=0.; }
  if(p.y<.46&&!door){ b=vec3(.02); rough=.6; metal=0.; }
  if(door){ b=vec3(.014); rough=.2; metal=0.; }
  vec3 glow=vec3(0.);
  if(nose>.02||x0>7.0){
    if(p.y<.80&&az<.86&&p.y>.46) { b=vec3(.018)*(1.+step(.5,fract(p.y*14.))); rough=.4; }
    vec3 white=vec3(1.,.93,.80)*uLamps;
    if(uFace==1){ // grille, round lamps, a box for the route board
      if(az<.62&&p.y>.80&&p.y<1.34){ float s=step(.45,fract(p.y*13.)); b=mix(vec3(.02),vec3(.60),s); rough=.25; metal=.9*s; }
      float r=length(vec2(az-.90,p.y-1.02)); if(r<.185){ b=vec3(.62); rough=.18; metal=.9; }
      glow+=white*(smoothstep(.15,.06,r)*3.0); float r2=length(vec2(az-.90,p.y-.72)); if(r2<.075) glow+=vec3(1.,.42,.06)*1.1;
      if(max(az-1.02,row(p.y,uHead-.46,uHead-.13))<0.){ b=vec3(.012); rough=.3; metal=0.; }
    } else if(uFace==2){ // one line of light from side to side
      glow+=white*line(p.y-1.09,.016)*3.0;
      vec2 q=vec2(az-.92,p.y-.94); float lamp=below(max(abs(q.x)-.27,abs(q.y)-.06)); b=mix(b,vec3(.03),lamp);
      glow+=white*lamp*step(.35,fract(q.x*7.5))*2.4;
    } else { // slanted lamps with a running light above
      vec2 q=vec2(az-.93,p.y-1.02-(az-.93)*.30); float lamp=below(max(abs(q.x)-.25,abs(q.y)-.095));
      b=mix(b,vec3(.03),lamp); if(lamp>.5) rough=.1;
      float beam=smoothstep(.075,.03,length(vec2(abs(q.x)-.11,q.y)));
      glow+=white*(beam*3.2+line(q.y-.075,.012)*lamp*2.6);
    }
    // route board
    vec2 u=vec2(.5-p.z/1.9,(p.y-(uFace==3?2.745:uHead-.43))/.27);
    if(all(greaterThan(u,vec2(0.)))&&all(lessThan(u,vec2(1.)))){ vec4 s=texture(uText,vec2(u.x,.5+u.y*.5)); glow+=s.rgb*s.a*2.4; }
    // number plate
    vec2 pl=abs(vec2(p.z,p.y-.62)); if(pl.x<.26&&pl.y<.06){ b=vec3(.62); rough=.5; b*=1.-.8*step(pl.y,.03)*step(.4,fract(p.z*19.))*step(pl.x,.21); }
  }
  if(x0<uTail+.15){
    float lamp=uArt==2?line(p.y-1.72,.035)*step(az,1.12):below(max(abs(az-1.0)-.09,abs(p.y-1.35)-.33)); glow+=vec3(1.,.05,.03)*lamp*1.3;
    vec2 pl=abs(vec2(p.z,p.y-.75)); if(pl.x<.26&&pl.y<.06){ b=vec3(.5,.42,.08); }
  }
  b*=.55+.45*smoothstep(.3,1.1,p.y);
  o=vec4(paint(b,rough,metal,n,v,lit)+glow,1.);
}"#;

pub const SHADOW_FS: &str = "#version 300 es\nprecision mediump float; out vec4 o; void main(){ o=vec4(1.); }";

/// Bright pass, then a chain of halvings.
pub const DOWN_FS: &str = r#"#version 300 es
precision highp float; in vec2 vUv; out vec4 o; uniform sampler2D uTex; uniform vec2 uPx; uniform float uFirst;
void main(){
  vec3 c=vec3(0.);
  for(int i=0;i<4;i++){ vec3 s=texture(uTex,vUv+uPx*(vec2(float(i&1),float(i>>1))*2.-1.)).rgb;
    if(uFirst>.5){ s=min(s,vec3(12.)); float l=max(s.r,max(s.g,s.b)); s*=smoothstep(1.05,1.9,l)/(1.+l*.12); } c+=s; }
  o=vec4(c*.25,1.);
}"#;
pub const UP_FS: &str = r#"#version 300 es
precision highp float; in vec2 vUv; out vec4 o; uniform sampler2D uTex; uniform vec2 uPx;
void main(){ vec3 c=texture(uTex,vUv).rgb*4.;
  for(int i=0;i<4;i++){ vec2 s=vec2(float(i&1),float(i>>1))*2.-1.; c+=texture(uTex,vUv+uPx*s).rgb*2.; }
  c+=(texture(uTex,vUv+uPx*vec2(2,0)).rgb+texture(uTex,vUv-uPx*vec2(2,0)).rgb+texture(uTex,vUv+uPx*vec2(0,2)).rgb+texture(uTex,vUv-uPx*vec2(0,2)).rgb);
  o=vec4(c/16.,1.); }"#;

/// Tone curve, a light grade, vignette and grain.
pub const FINISH_FS: &str = r#"#version 300 es
precision highp float; in vec2 vUv; out vec4 o;
uniform sampler2D uTex,uBloom; uniform float uTime,uBloomOn,uExposure; uniform vec2 uPx;
vec3 aces(vec3 x){ return clamp((x*(2.51*x+.03))/(x*(2.43*x+.59)+.14),0.,1.); }
void main(){
  vec3 c=texture(uTex,vUv).rgb;
  vec3 blur=(texture(uTex,vUv+vec2(uPx.x,0)).rgb+texture(uTex,vUv-vec2(uPx.x,0)).rgb+texture(uTex,vUv+vec2(0,uPx.y)).rgb+texture(uTex,vUv-vec2(0,uPx.y)).rgb)*.25;
  c=max(c+clamp(c-blur,-.08,.08)*.35,0.);
  c+=texture(uBloom,vUv).rgb*uBloomOn*.55;
  c=aces(c*uExposure);
  float l=dot(c,vec3(.2126,.7152,.0722)); c=mix(vec3(l),c,1.10); c=mix(c*vec3(.95,.99,1.07),c*vec3(1.03,1.,.96),smoothstep(.1,.7,l));
  vec2 q=vUv-.5; c*=1.-dot(q,q)*.62;
  c=pow(c,vec3(1./2.2));
  c+=(fract(sin(dot(gl_FragCoord.xy+fract(uTime)*61.,vec2(12.9898,78.233)))*43758.5453)-.5)*.014;
  o=vec4(c,1.);
}"#;
