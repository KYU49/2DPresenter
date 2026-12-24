# 腕を1本ずつのパーツにする。腕のない体(body)・机・左右の腕(姿勢ごと)を作る。左右は画面で見た向き。
# 使い方: python tools/build_arms.py 確認画像を置くフォルダ
from build_body import *
from concurrent.futures import ThreadPoolExecutor
SRC={"deskL":("11_pose_desk_explain.png","10_pose_desk_b.png"),"deskR":("11_pose_desk_explain_right.png","10_pose_desk_b.png"),
     "standL":("12_pose_stand_explain.png","08_pose_clasp.png"),"standR":("12_pose_stand_explain_right.png","08_pose_clasp.png"),"wave":("13_pose_wave.png","08_pose_clasp.png"),"down":("09_pose_down.png",None),"open":(None,None)}
AB=CFG['arm_box']; AY=AB[1]-TOP; DK=CFG['desk']; CA=CFG['colors'].get('arm')
# 腕だけ・机だけの絵(14〜21)。そろっていればそのまま部品にする。なければ character.json の服の色で切り分ける
ONLY={'deskL':'14','deskR':'15','standL':'16','standR':'17','wave':'18','down':'19','open':'20','desk':'21'}
FILES={k:next(iter(sorted(GEN.glob(n+"_*.png"))),None) for k,n in ONLY.items()}; LAYERS=all(FILES.values())
if not LAYERS and not CA: sys.exit("gen_output/ に足りない絵: "+" ".join(ONLY[k] for k,f in FILES.items() if f is None))
if not LAYERS:
    with ThreadPoolExecutor(7) as t: R=dict(zip(SRC,t.map(lambda v:pose(v[0],None,v[1])[1],SRC.values())))
def tuck(a,key,under):   # 元のポーズの絵で襟などの下に隠れている所を、腕の絵から除く
    p=src if key=='open' else up(load(GEN/SRC[key][0])) if key=='down' else to_box(load(GEN/SRC[key][0]),BOX,FULL,S)
    b=body if under is None else over(body,under); d=lambda q:blur(np.abs(q-p).max(-1),1.5); arm_,bare,hair_=d(over(b,a)),d(b),d(over(b,HAIR))
    covered=(HAIR[...,3]>.3)&(hair_<np.minimum(arm_,bare)-.02)   # 髪に隠れて見えない所は、近くに合わせる
    torso_=(bare<.10)&(bare<arm_-.04); sure=~covered&(torso_|(arm_<bare-.04))   # 体と腕のどちらかがはっきり合う所。同じ色で決められない所は近くに合わせる
    if key not in ('down','open'): sure&=(X>176)&(X<1360)&(Y>26)&(Y<1208)
    _,(iy,ix)=ndi.distance_transform_edt(~sure,return_indices=True); on_=a[...,3]>.02; m=~torso_[iy,ix]&on_
    m=cv2.morphologyEx(m.astype(np.uint8),cv2.MORPH_OPEN,el(4)); lab,n=ndi.label(m); sz=ndi.sum(m,lab,range(1,n+1)); m=ndi.binary_fill_holes(np.isin(lab,[i+1 for i in range(n) if sz[i]>1500]))
    m|=(cv2.morphologyEx(m.astype(np.uint8),cv2.MORPH_CLOSE,el(22))>0)&on_&~dil(torso_&sure,2)   # 同じ色の所にできた欠けを埋める
    hide=on_&~m; lab,n=ndi.label(hide); sz=ndi.sum(hide,lab,range(1,n+1)); hide=np.isin(lab,[i+1 for i in range(n) if sz[i]>400])
    hide=dil(hide,2)&~ero(m,1)&(body[...,3]>.5)   # 体に重なる、まとまった所だけ
    return a*(1-np.clip(blur(hide,1.0),0,1))[...,None]
def layer(key,side,shadow):   # 腕だけの絵から、片側の腕を取り出す
    raw=load(FILES[key]); a=use_src(raw,up(raw)) if key in ('down','open') else to_box(raw,BOX,FULL,S)
    lab,n=ndi.label(dil(a[...,3]>.3,2)); r=range(1,n+1); cx=ndi.center_of_mass(a[...,3],lab,r); sz=ndi.sum(a[...,3],lab,r)
    mine=[i for i in range(n) if side*(cx[i][1]-CFG['mirror'])>0]
    if not mine: sys.exit(f"{FILES[key].name}: 画面の{'右' if side>0 else '左'}側の腕が見つからない。左右の腕がつながっていないか確かめる")
    big=max(sz[i] for i in mine); a=a*np.isin(lab,[i+1 for i in mine if sz[i]>big*.01])[...,None]
    a=tuck(a,key,desk if shadow else None)
    if shadow:   # 机に落ちる影
        s=cv2.warpAffine(a[...,3],np.float32([[1,0,0],[0,1,9]]),S); s=blur(s,6)*.30*(desk[...,3]>.9)*lin(DK+4,DK+24,Y); a=over(np.dstack([s*.10,s*.08,s*.12,s]),a)
    return a
# --- 机: 腕を上げた側どうしを継ぎ合わせ、残った手のあたりは横からなめらかに埋める ---
if LAYERS: desk=up(load(FILES['desk'])); HAIR=to_box(load(GEN/"03_front_hair.png"),UPPER,FULL,S)
else:
    full=up(load(GEN/"10_pose_desk_b.png"))
    def light(a): c=a[...,:3]; return (c.min(-1)>.60)&(c.max(-1)-c.min(-1)<.07)&(a[...,3]>.95)
    dk=np.where((X<768)[...,None],R["deskR"],R["deskL"]); top=DK
    known=light(dk)&(Y>top+6); band=(Y>top-6)&(Y<DK+114)&(X>190)&(X<1346); bad=band&dil(~known&(Y>top+6)&band,7)
    desk=np.where((Y<DK+118)[...,None],dk,full); c=desk[...,:3].copy()
    for y in range(top-6,DK+114):
        row=bad[y]; 
        if row.any(): 
            g=np.flatnonzero(~row); 
            for k in range(3): c[y,row,k]=np.interp(np.flatnonzero(row),g,cv2.GaussianBlur(c[y:y+1],(0,0),3)[0][g,k])
    desk[...,:3]=c; edge=Y[:,0]; alpha=full[...,3].copy(); span=(X>250)&(X<1290)
    ya=desk[:,300,3]; print("机の上端",int(np.argmax((R['deskL'][...,3]>.5)[:,1300])),int(np.argmax((R['deskR'][...,3]>.5)[:,236])))
    line=R["deskL"][:,1290]                  # 上端の縁は、腕のかからない列を横にのばす
    for x in range(240,1300): desk[DK-32:top+8,x]=line[DK-32:top+8]
    desk[:DK-32]=0
def plain(file,column,bottom):   # ロゴや手のない机を、別の絵の右半分から作る。手のかかる高さは、手のない列 column を横にのばす
    a=up(load(GEN/file)); x0,x1=column; d=a*(Y>=DK-6)[...,None]; k=(lin(x0+4,x0-6,np.float64(X))*lin(bottom,bottom-10,np.float64(Y))*(Y>=DK-6))[...,None]
    d=d*(1-k)+np.repeat(a[:,x0:x1].mean(1,keepdims=True),W,1)*k; r=d[:,768:].copy(); d[:,:768]=r[:,::-1]; return d
# 腕は元の机(desk)との差で切り分けるので、書き出す机(shown)だけを差し替える
shown=plain(**CFG['plain_desk']) if CFG.get('plain_desk') and not LAYERS else desk
save(shown,OUT/"desk.png")
def longneck(b):
    # 首は頭と一緒に曲がるので、あごの裏で切れないよう上へ伸ばす。縁の白い線は内側の肌の色に置き換え、色は元の絵の首に合わせる
    nx,ny=CFG['neck']; nx=int(nx); sk=CFG['colors']['skin_min']; c=b[...,:3]/np.maximum(b[...,3:],1e-3); y0=int(CFG['chin']-70-TOP)
    m=(b[...,3]>.9)&(c[...,0]>sk[0]-.05)&(c[...,1]>sk[1]-.12)&(c[...,2]>sk[2]-.12)&(np.abs(X-nx)<70)&(Y>CFG['chin']-60)&(Y<ny+45)
    lab,_=ndi.label(cv2.morphologyEx(m.astype(np.uint8),cv2.MORPH_OPEN,el(3))); m=lab==lab[int(ny-8-TOP),nx]
    core=cv2.erode(m.astype(np.uint8),el(7))>0; _,(iy,ix)=ndi.distance_transform_edt(~core,return_indices=True); skin=cv2.GaussianBlur(c[iy,ix],(0,0),2)
    s=src[...,:3]; v=core&(src[...,3]>.99)&(Y>CFG['chin']+6)&(hair<.02)&(s[...,0]>sk[0]-.05)&(s[...,1]>sk[1]-.2)&(s[...,2]>sk[2]-.2); print("首の見えている画素",int(v.sum()))
    if v.sum()>60: skin=np.clip(skin+np.median(s[v],0)-np.median(skin[v],0),0,1)
    k=np.clip(blur(m,.8),0,1)[...,None]; c=c*(1-k)+skin*k; r=np.dstack([c*b[...,3:],b[...,3]])
    top=np.flatnonzero(m[:,nx])[0]+14; row=np.flatnonzero(m[top]); l,h=row[0],row[-1]+1; pad=7 if b[top,l-12,3]<.3 else 0   # 首の外に何もなければ、輪郭線ごと伸ばす
    line=r[top:top+4,l-pad:h+pad].mean(0); r[y0:top,l-pad:h+pad]=line; return r
body=longneck(body); save(body,OUT/"body.png")
# --- 腕 ---
INK=np.float32([.09,.045,.07])
def arm(name,key,side,under=None):
    if LAYERS: return layer(key,side,under is not None)
    r=R[key]
    b=body if under is None else over(body,under); half=side*(X-768)>-150; rest=name.startswith("rest")
    d=blur(np.abs(r-b).max(-1),.8); c=r[...,:3]/np.maximum(r[...,3:],1e-3); 
    m=(d>.035)&(r[...,3]>.4)&(blur(tint(c,CA['axis']),1.2)>CA['cut'])&half&(Y>430+DS)
    for q in CFG['not_arm']:   # 腕と同じ色の飾りなど、腕ではない所を除く
        if q['part']==name: x0,y0,x1,y1=q['box']; m&=~((Y>y0)&(Y<y1)&(X>x0)&(X<x1)&(blur(tint(c,q['axis']),1.5)>q['cut']))
    m=cv2.morphologyEx(m.astype(np.uint8),cv2.MORPH_OPEN,el(4)); lab,n=ndi.label(m); sz=ndi.sum(m,lab,range(1,n+1)); m=lab==1+int(np.argmax(sz))
    m=ndi.binary_fill_holes(cv2.morphologyEx(m.astype(np.uint8),cv2.MORPH_CLOSE,el(14 if "clasp" in name else 7)))
    skin=m&(c[...,0]>.55)&((c[...,0]-c[...,2]>.03)|(under is None)); skin=cv2.morphologyEx(skin.astype(np.uint8),cv2.MORPH_OPEN,el(3))>0
    # 体に重なる袖の縁: 輪郭をなめらかに取り直し、線を引き直す
    z=(body[...,3]>.5)&(Y>690+DS)&(Y<DK-7)&~dil(skin,16) if rest else np.zeros_like(m)
    zs=blur(z,3)[...,None]; ms=blur(m,6)>.5; m=np.where(z,ms,m)
    e=dil(m,5)&(d>.05)&(r[...,3]>.05)&(c.max(-1)<.30)&~z; m=cv2.morphologyEx((m|e).astype(np.uint8),cv2.MORPH_OPEN,el(2))>0
    m|=dil(skin,4)&(r[...,3]>.05)&((c.max(-1)<.62)|(d>.06) if under is not None else True)&(Y>DK-182 if rest else True)   # 手の輪郭線
    if under is not None: m&=~((c.min(-1)>.50)&(c.max(-1)-c.min(-1)<.09)&~ero(m,7)&(Y>DK+6))   # 手の縁に残った机の白を除く
    a=np.clip(blur(m,.9)*2-.35,0,1); out=r*a[...,None]
    edge=dil(m,3)&(r[...,3]<.98)&(b[...,3]<.02); out=np.where(edge[...,None],r*np.clip(blur(dil(m,2),.8)*1.6-.3,0,1)[...,None],out)
    ring=np.clip(blur(dil(m,1)&~ero(m,2),.8),0,1)[...,None]*zs*(d>-1)[...,None]; inner=dil(body[...,3]<.5,6)   # 体の外側の縁はそのまま
    ring*=(~inner)[...,None]; out=np.dstack([INK*ring,ring])+out*(1-ring)
    if under is not None:   # 机に落ちる影
        l=lambda q:blur(q[...,:3].mean(-1),2); sh=np.clip(1-l(r)/np.maximum(l(desk),.05),0,.6)*(light(r)|((c.min(-1)>.35)&(c.max(-1)-c.min(-1)<.06)))*(Y>DK+10)*~dil(m,2)*(desk[...,3]>.9)*half
        near=cv2.GaussianBlur(cv2.dilate(sh.astype(np.float32),el(4)),(0,0),2)*np.maximum(dil(m,2),sh>.004); sh=np.where(sh>.02,sh,0)+np.where(dil(m,2),near,0); sh=blur(sh,1.2)
        out=over(np.dstack([sh*.10,sh*.08,sh*.12,sh]),out)
    return out
bodyd=over(body,desk); arms={}
J=[("rest_desk_l","deskL",-1,desk),("rest_desk_r","deskR",1,desk),("rest_clasp_l","standL",-1,None),("rest_clasp_r","standR",1,None),("up_l","standR",-1,None),("up_r","standL",1,None),("wave","wave",-1,None),("down_l","down",-1,None),("down_r","down",1,None),("open_l","open",-1,None),("open_r","open",1,None)]
with ThreadPoolExecutor(5) as t: res=list(t.map(lambda j:arm(*j),J))
# 振る手は顔の高さまで上がるので、髪から離れた手の部分は元の画像をそのまま使う
i=[j[0] for j in J].index("wave"); wx,wy=CFG['wave_wrist']; k=(lin(wx+61,wx+55,X)*lin(wy+53,wy+33,Y))[...,None]
if not LAYERS: res[i]=gesture(*SRC["wave"])[1]*k+res[i]*(1-k)
for j,a in zip(J,res):
    out=a[...,3].copy(); out[AY:AY+AB[3],AB[0]:AB[0]+AB[2]]=0
    if (out>.1).sum()>200: print('★',j[0],'が arm_box からはみ出している')
    arms[j[0]]=a; save(a[AY:AY+AB[3],AB[0]:AB[0]+AB[2]],OUT/f"arm_{j[0]}.png")
if len(sys.argv)>1:
    f=lambda *l:(lambda q:cv2.resize(on(q,(.6,.85,.95))[330-TOP:1190-TOP,100:1436],None,fx=.72,fy=.72,interpolation=cv2.INTER_AREA))(__import__("functools").reduce(over,l))
    A=arms; D=over(body,shown)
    Image.fromarray(np.vstack([np.hstack([f(D),f(D,A["rest_desk_l"],A["rest_desk_r"]),f(D,A["rest_desk_l"],A["up_r"])]),np.hstack([f(body,A["rest_clasp_l"],A["rest_clasp_r"]),f(body,A["up_l"],A["rest_clasp_r"]),f(body,A["down_l"],A["up_r"])])])).save(sys.argv[1]+"/arms1.png")
    Image.fromarray(np.vstack([np.hstack([f(A[k]) for k in ("rest_desk_l","rest_desk_r","rest_clasp_l")]),np.hstack([f(A[k]) for k in ("rest_clasp_r","up_l","up_r")]),np.hstack([f(over(A["down_l"],A["down_r"])),f(over(A["open_l"],A["open_r"])),f(body,A["wave"],A["rest_clasp_r"])])])).save(sys.argv[1]+"/arms2.png")
    D2=over(over(D,A["rest_desk_l"]),A["rest_desk_r"]); C2=over(over(body,A["rest_clasp_l"]),A["rest_clasp_r"]); z=lambda q:on(q,(.6,.85,.95))[DK-322-TOP:DK+148-TOP,430:1110]
    Image.fromarray(np.vstack([np.hstack([z(D2),z(over(D,A["rest_desk_l"])),z(over(D,A["rest_desk_r"]))]),np.hstack([z(C2),z(over(body,A["rest_clasp_l"])),z(over(body,A["rest_clasp_r"]))])])).save(sys.argv[1]+"/arms3.png")
