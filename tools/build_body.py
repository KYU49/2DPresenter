# 体の絵から髪と頭を取り除く処理。build_arms.py から使う。髪と頭を取り除き、元の絵と同じ部分は元の解像度の絵を使う。
import sys; from pathlib import Path; sys.path.insert(0,str(Path(__file__).resolve().parent))
from common import *
from scipy import ndimage as ndi
S=(W,H); Y,X=np.mgrid[0:H,0:W].astype(np.float32); Y+=TOP
blur=lambda m,s: cv2.GaussianBlur(m.astype(np.float32),(0,0),s)
el=lambda r: cv2.getStructuringElement(cv2.MORPH_ELLIPSE,(2*r+1,2*r+1))
dil=lambda m,r: cv2.dilate(m.astype(np.uint8),el(r))>0
ero=lambda m,r: cv2.erode(m.astype(np.uint8),el(r))>0
lin=lambda a,b,v: np.clip((v-a)/(b-a),0,1)
src=load(IN/"full_body.png"); lo=to_box(src,FULL,FULL,HALF)
def up(a):
    u=to_box(a,FULL,FULL,S); s=np.clip(u+.55*(u-cv2.GaussianBlur(u,(0,0),1.6)),0,1); s[...,:3]=np.minimum(s[...,:3],s[...,3:]); return s
body_lo=load(GEN/"02_body.png"); body=up(body_lo)
hair=to_box(load(GEN/"03_front_hair.png"),UPPER,FULL,S)[...,3]; face=to_box(load(GEN/"04_face_base.png"),HEAD,FULL,S)[...,3]
back=to_box(load(GEN/"01_back_hair.png"),FULL,FULL,S)[...,3]
head=dil(hair>.04,4)|dil((face>.04)&(Y<425+DN),3)
def use_src(a_lo,a,ban=None):   # 元の絵と同じ部分は元の絵に差し替える
    d=blur(np.abs(a_lo-lo).max(-1),1.2)<.03; d=cv2.morphologyEx(d.astype(np.uint8),cv2.MORPH_OPEN,el(9))
    m=cv2.resize(d,S,interpolation=cv2.INTER_NEAREST)>0; m&=~head
    if ban is not None: m&=~ban
    k=blur(ero(m,4),1.5)[...,None]; return a*(1-k)+src*k
body=use_src(body_lo,body)
SL=CFG['colors'].get('sleeve')
def gesture(name,under):  # 上半身だけの画像を全身の大きさに戻す。下側は元の姿勢の絵を使う
    b=up(load(GEN/under)); a=to_box(load(GEN/name),BOX,FULL,S); k=(lin(170,176,X)*lin(1366,1360,X)*lin(1218,1208,Y))[...,None]; a=a*k+b*(1-k)
    return to_box(a,FULL,FULL,HALF),a
def pose(name,out,under=None):
    if under: p_lo,p=gesture(name,under); p=use_src(p_lo,p)
    else: p_lo=lo if name is None else load(GEN/name); p=src.copy() if name is None else use_src(p_lo,up(p_lo))
    rgb=p[...,:3]/np.maximum(p[...,3:],1e-3)
    # 後ろ髪: 肩より外側で、色が袖より髪に近い画素
    purple=blur(tint(rgb,SL['axis']),2.0)>SL['outline']
    behind=(p[...,3]>.02)&(body[...,3]<.5)&dil(back>.3,6)&(Y<CFG['hair_end'])
    cloth=(p[...,3]>.5)&purple&~head&(Y>430+DS); cloth=cv2.morphologyEx(cloth.astype(np.uint8),cv2.MORPH_OPEN,el(5))
    lab,n=ndi.label(cloth); 
    if n: sz=ndi.sum(cloth,lab,range(1,n+1)); cloth=np.isin(lab,[i+1 for i,v in enumerate(sz) if v>4000])
    cloth=dil(cv2.morphologyEx(cloth.astype(np.uint8),cv2.MORPH_CLOSE,el(9))>0,4)
    backhair=behind&~cloth
    gone=head|dil(backhair,1)|((Y<430+DS)&(np.abs(X-768)>120))|(Y<385+DN)
    keep=cv2.GaussianBlur((~gone).astype(np.float32),(0,0),.8)*(~dil(gone,0)); q=p*keep[...,None]
    # 髪の下に隠れた袖を、近くの色で埋める
    hole=dil(hair>.04,4)&(body[...,3]<.9)&(Y>440+DS)
    solid=(p[...,3]>.95)&cloth&~gone; d,(iy,ix)=ndi.distance_transform_edt(~ero(solid,3),return_indices=True)
    shape=cv2.morphologyEx((solid|(body[...,3]>.9)).astype(np.uint8),cv2.MORPH_CLOSE,el(26))>0
    f=(hole&shape&(d<60)).astype(np.float32); f=blur(f,1.0)*(shape); fill=np.dstack([cv2.GaussianBlur(rgb[iy,ix],(0,0),2)*f[...,None],f])
    r=over(over(fill,body),q) if "desk" not in str(name) else over(over(fill,body*lin(CFG['desk']+88,CFG['desk']+58,Y)[...,None]),q)
    # 肩の縁: 袖の色の部分だけで輪郭を取り直し、髪の残りを落として輪郭線を引き直す
    c=r[...,:3]/np.maximum(r[...,3:],1e-3); core=((r[...,3]>.5)&(blur(tint(c,SL['axis']),1.5)>SL['shoulder']))|(body[...,3]>.9)
    core=cv2.morphologyEx(cv2.morphologyEx(core.astype(np.uint8),cv2.MORPH_CLOSE,el(6)),cv2.MORPH_OPEN,el(22)); core=blur(core,4)>.5
    z=np.minimum(lin(425+DS,435+DS,Y),lin(620+DS,600+DS,Y))*lin(100,112,np.abs(X-768))*lin(300,270,np.abs(X-768)-.35*(Y-440-DS)); ma=np.clip(blur(dil(core,3),.8),0,1); ink=np.clip(blur(dil(core,3)&~ero(core,0),.8),0,1)[...,None]
    n=np.dstack([c*(1-ink)+np.float32([.09,.045,.07])*ink,np.ones((H,W),np.float32)])*ma[...,None]; r=r*(1-z[...,None])+n*z[...,None]
    if out: save(r,OUT/out)
    return p,r
