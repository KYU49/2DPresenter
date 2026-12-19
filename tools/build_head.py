# 頭のパーツ(顔・目・口・眉・髪)を作る。使い方: python tools/build_head.py 確認画像を置くフォルダ
# 頭の座標系は HEAD の範囲を 1024px に写したもの。
import sys; from pathlib import Path; sys.path.insert(0, str(Path(__file__).resolve().parent))
from common import *
from scipy import ndimage as ndi
N=1024; S=(N,N); Y,X=np.mgrid[0:N,0:N].astype(np.float32)
lin=lambda a,b,v: np.clip((v-a)/(b-a),0,1)
blur=lambda m,s: cv2.GaussianBlur(m.astype(np.float32),(0,0),s)
dil=lambda m,r: cv2.dilate(m.astype(np.uint8),cv2.getStructuringElement(cv2.MORPH_ELLIPSE,(2*r+1,2*r+1)))>0
def inpaint(rgb,mask,r=5): return cv2.inpaint((np.clip(rgb,0,1)*255).astype(np.uint8),mask.astype(np.uint8),r,cv2.INPAINT_TELEA).astype(np.float32)/255
src=to_box(load(IN/"full_body.png"),FULL,HEAD,S); g4=load(GEN/"04_face_base.png"); g5=to_box(load(GEN/"05_eyes.png"),EYES,HEAD,S)
g6=load(GEN/"06_head_closed_ah.png"); g7=load(GEN/"07_head_smile_oh.png"); g3=load(GEN/"03_front_hair.png"); hair=to_box(g3,UPPER,HEAD,S)
C=src[...,:3]
hd=CFG['head']; col=CFG['colors']; dm=DM*1024/500   # dm: 口の高さのずれ(頭の画像の px)
ex,ey=hd['eye_scale']; by=np.float32(hd['brows'])[...,1]   # 目の大きさの倍率と、眉の高さ
# --- 顔の肌: 見えている部分は元の絵、隠れている部分は生成画像 ---
e=hd['ear_cut']   # 髪からはみ出す耳を切り落とす。耳の上と下の輪郭を、なめらかな曲線でつなぐ
if e:
    from scipy.interpolate import PchipInterpolator
    a,b=e['y']; m=g4[...,3]>.5; yy=np.r_[np.arange(a-60,a),np.arange(b,b+40)]; mid=np.arange(a,b); cut=np.ones_like(g4[...,3])
    L=ndi.gaussian_filter1d(m.argmax(1).astype(float),2); R=ndi.gaussian_filter1d((N-1-m[:,::-1].argmax(1)).astype(float),2)
    for edge,sg in ((L,1),(R,-1)): q=PchipInterpolator(yy,edge[yy])(mid)[:,None]; cut[a:b]=np.minimum(cut[a:b],lin(-1,1,sg*(X[a:b]-q)))
    g4=g4*cut[...,None]
fa=g4[...,3]; notear=(X>310)&(X<690)
sm=col['skin_min']; skinlike=(C[...,0]>sm[0])&(C[...,1]>sm[1])&(C[...,2]>sm[2])
inside=cv2.erode((fa>.99).astype(np.uint8),np.ones((13,13)))>0
eyezone=(((X-392)/(105*ex))**2+((Y-522)/(62*ey))**2<1)|(((X-603)/(105*ex))**2+((Y-522)/(62*ey))**2<1)
browzone=(Y>by.min()-13)&(Y<by.max()+10)&(X>300)&(X<700)
mouthzone=(X>440)&(X<560)&(Y>650+dm)&(Y<695+dm)
valid=skinlike&inside&notear&~dil(hair[...,3]>.05,14)&(Y<745+dm)
nose=(X>480)&(X<520)&(Y>560+dm/2)&(Y<625+dm/2)
valid=(valid|nose)&~eyezone&~browzone&~mouthzone
valid=cv2.morphologyEx(valid.astype(np.uint8),cv2.MORPH_OPEN,np.ones((5,5)))>0; valid|=nose
# 元の絵との色の差をなめらかに広げて生成画像に足す(継ぎ目を作らない)
w=valid.astype(np.float32); diff=(C-g4[...,:3])*w[...,None]
low=blur(diff,9)/np.maximum(blur(w,9),1e-3)[...,None]*lin(0.0,.25,blur(w,16))[...,None]
if hd.get('match_skin'):   # 生成した肌の色を、遠くまで元の絵の色に寄せる
    far=(diff.sum((0,1))/max(w.sum(),1))*np.ones((N,N,1),np.float32)
    for s in (120,50,22): far=far+(blur(diff,s)/np.maximum(blur(w,s),1e-3)[...,None]-far)*lin(0.0,.25,blur(w,s))[...,None]
    k=lin(0.0,.25,blur(w,16))[...,None]; low=low+far*(1-k)
wf=np.minimum(blur(cv2.erode(w,np.ones((5,5))),1.5),1)[...,None]
rgb=(g4[...,:3]+low*inside[...,None])*(1-wf)+C*wf
fl=hd.get('face_line',1)
if fl<1:   # 顔の輪郭線を薄くする。1 で生成した絵のまま、0 で線なし
    core=cv2.erode((fa>.99).astype(np.uint8),cv2.getStructuringElement(cv2.MORPH_ELLIPSE,(19,19)))>0; _,(iy,ix)=ndi.distance_transform_edt(~core,return_indices=True)
    soft=cv2.GaussianBlur(rgb[iy,ix],(0,0),3); k=(1-blur(core,1.5))[...,None]*(Y>480)[...,None]; rgb=rgb+(soft-rgb)*k*(1-fl)
sh=blur(np.roll(hair[...,3],(9,0),(0,1)),2.2)*.8
rgb=rgb*(1-sh[...,None]*(1-np.float32([.985,.84,.82])))
face=np.dstack([np.clip(rgb,0,1)*1.0,fa]); face[...,:3]=np.minimum(face[...,:3],fa[...,None])
save(face,OUT/"face.png")
# --- 目玉 ---
a5=g5[...,3]; e=g5[...,:3]/np.maximum(a5,1e-3)[...,None]
sat=(e.max(-1)-e.min(-1)); dark=e.max(-1)<.45
im=((sat>.16)|dark)&(a5>.5); lab,n=ndi.label(im); sz=ndi.sum(im,lab,range(1,n+1)); keep=np.argsort(-sz)[:2]+1
iris=np.zeros((N,N),np.uint8)
for k in keep:
    p=cv2.findContours((lab==k).astype(np.uint8),cv2.RETR_EXTERNAL,cv2.CHAIN_APPROX_NONE)[0]; cv2.drawContours(iris,[cv2.convexHull(np.vstack(p))],-1,1,-1)
ia=blur(iris,1.0)*a5; irisL=np.dstack([e*ia[...,None],ia])
cen=[ (float(X[(iris>0)&s].mean()),float(Y[(iris>0)&s].mean())) for s in (X<497,X>=497)]; print("瞳の中心",cen)
sc=inpaint(e,dil(iris>0,4)|(a5<.9),6); row=np.zeros_like(sc)
for s in (X<497,X>=497):   # 白目は横方向に平均した濃淡で埋める
    m=(a5>.95)&s&~dil(iris>0,5)
    for y in np.where((a5>.5)[:, :].any(1))[0]:
        if m[y].sum()>3: row[y][s[y]]=sc[y][m[y]].mean(0)
        else: row[y][s[y]]=(.78,.77,.78)
row=cv2.GaussianBlur(row,(0,0),2); k=blur(dil(iris>0,4),2)[...,None]; sc=cv2.GaussianBlur(row,(0,0),1.5)
scl=np.dstack([np.clip(sc,0,1)*a5[...,None],a5]); save(scl,OUT/"sclera.png"); save(irisL,OUT/"iris.png")
hl=np.max((C-g5[...,:3])/np.maximum(1-g5[...,:3],.05),-1); hl=np.clip((hl-.35)/.5,0,1)*(cv2.erode(iris,np.ones((5,5)))>0)*(Y<545)
hl=np.where(blur(hl,2)>.12,hl,0); save(np.dstack([hl]*4),OUT/"highlight.png")
# --- 線の取り出し: 背景 B に重ねると絵 I になる暗い線だけの層 ---
def matte(I,B,F=(.16,.05,.08),zone=None,lo=.03):
    a=np.max((B-I)/np.maximum(B-np.float32(F),.05),-1); a=np.clip((a-lo)/(1-lo),0,1)
    if zone is not None: a=a*zone
    col=np.clip(I-(1-a[...,None])*B,0,1); col=np.minimum(col,a[...,None]); return np.dstack([col,a])
facergb=face[...,:3]
def zone_eye(cx,cy,rx,ry): return np.clip((1-np.sqrt(((X-cx)/(rx*ex))**2+((Y-cy)/(ry*ey))**2))*8,0,1)
hz=1.
def under_hair(L,reach=16):
    ok=~dil(hair[...,3]>.04,2); d,(iy,ix)=ndi.distance_transform_edt(~ok,return_indices=True)
    return L[iy,ix]*np.clip((reach-d)/6,0,1)[...,None]
def clean(L,amin=.25,area=60,near=10):   # 髪の縁などの小さな残りを捨てる
    lab,n=ndi.label(L[...,3]>amin); s=ndi.sum(L[...,3]>amin,lab,range(1,n+1)); m=np.isin(lab,[i+1 for i,v in enumerate(s) if v>area])
    return L*np.clip(blur(dil(m,near),2),0,1)[...,None]
B=over(over(face,scl),irisL)[...,:3]; z=np.maximum(zone_eye(388,520,104,66),zone_eye(607,520,104,66))
lash=under_hair(clean(under_hair(matte(C,B,zone=z),1e9)*(z>0)[...,None],.5,150,14))
# 右目の下まつ毛にある描き損じは、左目の下まつ毛を左右反転して置き換える
ax=(cen[0][0]+cen[1][0])/2; M=np.float32([[-1,0,2*ax],[0,1,cen[1][1]-cen[0][1]]]); mir=cv2.warpAffine(lash,M,S)
if hd['mirror_lower_lash']: lash=lash*(1-blur(dil(iris>0,5)&(cv2.erode((a5>.5).astype(np.uint8),cv2.getStructuringElement(cv2.MORPH_ELLIPSE,(17,17)))>0),1))[...,None]
t=(lin(538,546,Y)*(X>497)*(X<668))[...,None]*(1 if hd['mirror_lower_lash'] else 0); lash=lash*(1-t)+mir*t
save(lash,OUT/"lash.png")
def closed(I,name,cy,ry):
    J=I[...,:3]; z=np.maximum(zone_eye(388,cy,108,ry),zone_eye(607,cy,108,ry)); bgm=z>0
    L=matte(J,facergb,zone=z,lo=.08); save(under_hair(clean(under_hair(L,1e9)*(z>0)[...,None],.5,150,12)),OUT/name)
closed(g6,"eye_closed.png",530,46); closed(g7,"eye_smile.png",520,52)
# --- 口 ---
def mouth(I,name,box,fill):
    x0,y0,x1,y1=box; J=I[...,:3]; m=((X>x0)&(X<x1)&(Y>y0)&(Y<y1)); BG=inpaint(J,m,7); z=np.clip(np.minimum.reduce([X-x0,x1-X,Y-y0,y1-Y])/6,0,1)
    L=matte(J,BG,zone=z,lo=.05)
    if fill:
        c=cv2.findContours((L[...,3]>.45).astype(np.uint8),cv2.RETR_EXTERNAL,cv2.CHAIN_APPROX_NONE)[0]; c=max(c,key=cv2.contourArea); f=np.zeros((N,N),np.uint8); cv2.drawContours(f,[cv2.convexHull(c)],-1,1,-1)
        a=np.maximum(blur(cv2.erode(f,np.ones((3,3))),.7),L[...,3]*dil(f,3)); L=np.dstack([np.minimum(J,1)*a[...,None],a]); ys,xs=np.where(f); print(name,"範囲",xs.min(),ys.min(),xs.max(),ys.max())
    save(L,OUT/name)
mouth(src,"mouth_closed.png",hd['mouth_closed'],False); mouth(g6,"mouth_a.png",hd['mouth_a'],True); mouth(g7,"mouth_o.png",hd['mouth_o'],True)
# --- 眉: 元の絵の線をなぞって描く ---
br=np.zeros((N*4,N*4),np.uint8)
for pts in hd['brows']:
    p=np.float32(pts); t=np.linspace(0,1,160)[:,None]; q=(1-t)**3*p[0]+3*(1-t)**2*t*(p[1]*1.5-p[0]*.25-p[2]*.25)+3*(1-t)*t**2*(p[2]*1.5-p[1]*.25-p[3]*.25)+t**3*p[3]
    for (x,y),u in zip(q,t[:,0]): cv2.circle(br,(int(x*4),int(y*4)),int(4*(.6+2.4*np.sin(np.pi*min(u*1.15+.08,1))**.7)),255,-1)
b=cv2.resize(br,S,interpolation=cv2.INTER_AREA).astype(np.float32)/255*.85; save(np.dstack([b*k for k in col['brow']]+[b]),OUT/"brow.png")
# --- 髪 ---
# 前髪・横髪・ツインテールに分ける。奥の層は、手前の層に隠れる所まで隣の髪の色で描き足す
hs=CFG.get("hair_split") or {}; hh,hw=g3.shape[:2]; sx,sy=hw/UPPER[2],hh/UPPER[3]; HY,HX=np.mgrid[0:hh,0:hw].astype(np.float32); HX=HX/sx+UPPER[0]; HY=HY/sy+UPPER[1]
def region(polys):
    m=np.zeros((hh,hw),np.uint8)
    for q in polys: cv2.fillPoly(m,[np.int32([[(x-UPPER[0])*sx,(y-UPPER[1])*sy] for x,y in q])],1)
    return m>0
def layer(m,hide=None,reach=0,edge=3):   # m: この層の範囲、hide: 描き足してよい所
    L=g3*blur(m,.6)[...,None]
    if hide is None: return L
    seed=m&(g3[...,3]>.98)&~dil(~m,edge); d,(iy,ix)=ndi.distance_transform_edt(~seed,return_indices=True);
    spot=cv2.morphologyEx(((d<reach*sx)&(hide|dil(hide,3))).astype(np.uint8),cv2.MORPH_OPEN,cv2.getStructuringElement(cv2.MORPH_ELLIPSE,(13,13)))
    fill=blur(spot,.8)*g3[...,3]; col=cv2.GaussianBlur(g3[iy,ix],(0,0),2.5); col=col/np.maximum(col[...,3:],.01)
    return over(col*fill[...,None],L)
dot=np.zeros((hh,hw,4),np.float32); dot[hh//2,hw//2]=1/255
tail=region(hs.get("tails",[])); bang=region([hs["bangs"]])&~tail if "bangs" in hs else ~tail; gear=region(hs.get("gear",[]))&~tail&~bang; side=~tail&~bang&~gear   # gear: ヘッドホンの耳当てなど、形を崩さずに動かす硬い飾り
save(layer(gear,side&(HY>235),22) if gear.any() else dot,OUT/"head_gear.png")
save(layer(bang),OUT/"front_hair.png"); save(layer(side,bang&(HY>(CFG.get('ring') or [0,0,0,-999])[3]),45) if "bangs" in hs else dot,OUT/"hair_side.png")
shut=cv2.morphologyEx((tail&(g3[...,3]>.5)).astype(np.uint8),cv2.MORPH_CLOSE,cv2.getStructuringElement(cv2.MORPH_ELLIPSE,(91,91)))>0
save(layer(tail,~tail&(shut|((HY<150+np.clip(np.abs(HX-760.7)-70,0,60)*1.5)&(np.abs(HX-760.7)<145))),26,11) if tail.any() else dot,OUT/"hair_tail.png")
bk=load(GEN/"01_back_hair.png"); yy,xx=np.mgrid[0:HALF[1],0:HALF[0]]*2.; yy=yy+TOP
# 長すぎる下側は、肩の横の巻き毛の外側に沿ったなめらかな線で切る(下端は体に隠れる)
from scipy.interpolate import PchipInterpolator as Curve
hc=CFG['back_hair_cut'] or {}
if 'top' in hc: bk*=np.clip((yy-hc['top'])/2+.5,0,1)[...,None].astype(np.float32)   # 頭頂の側は前髪の部品に任せる
if 'left' in hc:
    edge=lambda k:Curve(*np.float64(hc[k]).T)(np.clip(yy[:,0],hc[k][0][0],hc[k][-1][0]))[:,None]
    bk*=(np.clip((xx-edge('left'))/2+.5,0,1)*np.clip((edge('right')-xx)/2+.5,0,1)*(yy<hc['bottom']))[...,None].astype(np.float32)
x0,y0,w0,h0=CFG['back_hair_box']
ih=col['inner_hair']; Z=(np.abs(X-499)<190)&(Y>560)&(Y<800); bd=to_box(load(GEN/"02_body.png"),FULL,HEAD,S)
ok=Z&~dil(hair[...,3]>.04,4)&~dil(fa>.04,4)&~dil(bd[...,3]>.04,4)&(tint(C,ih['axis'])>ih['cut'] if ih else False); print("内側の髪の画素",int(ok.sum()))
if ok.sum()<200: ok=np.zeros_like(ok); ok[0,0]=True; C=C.copy(); C[0,0]=np.median(bk[bk[...,3]>.98][:,:3],0)*.55   # 首の横に見える髪がなければ、後ろ髪の影の色で埋める

_,(iy,ix)=ndi.distance_transform_edt(~ok,return_indices=True); inner=cv2.GaussianBlur(C[iy,ix],(0,0),1.2)
ia=lin(0,40,188-np.abs(X-499))*lin(540,640,Y)*lin(0,25,815-Y)
inner=np.dstack([inner*ia[...,None],ia]); save(inner,OUT/"inner_hair.png")
save(bk[(y0-TOP)//2:(y0-TOP+h0)//2,x0//2:(x0+w0)//2],OUT/"back_hair.png")
# --- 確認用 ---
L=lambda n:load(OUT/n); body=to_box(load(GEN/"02_body.png"),FULL,HEAD,S); bh=to_box(L("back_hair.png"),(x0,y0,w0,h0),HEAD,S)
def comp(eye,mo):
    c=over(over(over(bh,L('inner_hair.png')),body),L('face.png'))
    for n in {"open":["sclera.png","iris.png","highlight.png","lash.png"],"closed":["eye_closed.png"],"smile":["eye_smile.png"]}[eye]+[mo]: c=over(c,L(n))
    return over(over(c,hair),L("brow.png"))
t=lambda a:on(a)[330:800,230:770]
Image.fromarray(np.vstack([np.hstack([t(src),t(comp("open","mouth_closed.png")),t(over(np.zeros_like(face),L("face.png")))]),np.hstack([t(comp("closed","mouth_a.png")),t(comp("smile","mouth_o.png")),t(over(over(L("sclera.png"),L("lash.png")),L("mouth_a.png")))])])).save(sys.argv[1]+"/face2.png")
