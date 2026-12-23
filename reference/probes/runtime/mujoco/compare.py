# Same 15-body doll as physics/src/main.rs, rebuilt in MuJoCo (1 ball joint -> 3 hinges X,Y,Z).
import mujoco, numpy as np, time, math, statistics as st
P=[(None,.08,.10,11,(0,.95,0),(0,.95,0),0,0,0,0,0),(0,.14,.13,25,(0,1.05,0),(0,1.25,0),1,0,1000,100,200),(1,.04,.09,5,(0,1.5,0),(0,1.64,0),1,0,100,10,50),
(1,.12,.045,2,(-.2,1.42,0),(-.22,1.27,0),1,0,400,40,100),(3,.10,.04,1.2,(-.22,1.12,0),(-.22,.99,0),1,1,300,30,60),(4,.03,.04,.5,(-.22,.85,0),(-.22,.78,0),1,0,50,5,20),
(1,.12,.045,2,(.2,1.42,0),(.22,1.27,0),1,0,400,40,100),(6,.10,.04,1.2,(.22,1.12,0),(.22,.99,0),1,1,300,30,60),(7,.03,.04,.5,(.22,.85,0),(.22,.78,0),1,0,50,5,20),
(0,.15,.065,6.5,(-.1,.9,0),(-.1,.7,0),1,0,500,50,200),(9,.15,.05,3.2,(-.1,.49,0),(-.1,.29,0),1,1,500,50,150),(10,.08,.04,1,(-.1,.08,0),(-.1,.04,.05),2,0,400,40,90),
(0,.15,.065,6.5,(.1,.9,0),(.1,.7,0),1,0,500,50,200),(12,.15,.05,3.2,(.1,.49,0),(.1,.29,0),1,1,500,50,150),(13,.08,.04,1,(.1,.08,0),(.1,.04,.05),2,0,400,40,90)]
def f(v): return ' '.join('%.6g'%x for x in v)
def body(i,po):
    pa,hl,r,m,an,c,ax,hi,kp,kd,tm=P[i]
    o=an if pa is not None else c
    a=[0,0,0];a[ax]=hl
    lo=np.subtract(c,o)
    s='<body name="b%d" pos="%s">'%(i,f(np.subtract(o,po)))
    if pa is None: s+='ROOT'
    else:
        for k,d in enumerate(['1 0 0','0 1 0','0 0 1'][:1 if hi else 3]): s+='<joint name="j%d_%d" axis="%s"/>'%(i,k,d)
    s+='<geom type="capsule" fromto="%s %s" size="%g" mass="%g" friction="0.9"/><site name="s%d" pos="%s"/>'%(f(lo-a),f(lo+a),r,m,i,f(lo))
    for k in range(15):
        if P[k][0]==i: s+=body(k,o)
    return s+'</body>'
def model(dt,fixed,ground):
    act=''.join('<position name="a%d_%d" joint="j%d_%d" kp="%g" kv="%g" forcerange="-%g %g"/>'%(i,k,i,k,p[8],p[9],p[10],p[10]) for i,p in enumerate(P) if p[0] is not None for k in range(1 if p[7] else 3))
    g='<geom type="plane" size="20 20 1" zaxis="0 1 0" friction="0.9"/>' if ground else ''
    x='<mujoco><option timestep="%g" gravity="0 -9.81 0" integrator="implicitfast"/><worldbody>%s%s</worldbody><actuator>%s</actuator></mujoco>'%(dt,g,body(0,(0,-.05 if ground else 0,0)).replace('ROOT','' if fixed else '<freejoint/>'),act)
    return mujoco.MjModel.from_xml_string(x)
def gait(i,t):
    s=math.sin(2*math.pi*1.5*t)
    return {9:-.5*s,12:.5*s,10:.5+.5*s,13:.5-.5*s,3:.5*s,6:-.5*s,4:-.8,7:-.8,11:.15*s,14:.15*s}
def strike(hz):
    m=model(1/hz,True,False);d=mujoco.MjData(m);a=lambda n:m.actuator(n).id
    d.ctrl[a('a6_0')]=.4;d.ctrl[a('a7_0')]=-2;s=[]
    sid=m.site('s8').id;vel=np.zeros(6)
    for k in range(2*hz):
        if k==hz: d.ctrl[a('a6_0')]=-1.5;d.ctrl[a('a7_0')]=0
        mujoco.mj_step(m,d);mujoco.mj_forward(m,d) if False else None
        mujoco.mj_objectVelocity(m,d,mujoco.mjtObj.mjOBJ_SITE,sid,vel,0);s.append(vel[3:].copy())
    q=np.array(s[hz:]);n=np.linalg.norm(q,axis=1);k=n.argmax()
    w=np.array(s)[hz-1::max(1,hz//60)];a60=np.linalg.norm(np.diff(w,axis=0),axis=1).max()*60
    print('mujoco,%d,%.2f,%.1f,%.1f,%.0f'%(hz,n[k],(k+1)/hz*1e3,math.degrees(math.asin(q[k,1]/n[k])),a60))
def drop(hz):
    m=model(1/hz,False,True);d=mujoco.MjData(m);ts=[];a={i:m.actuator('a%d_0'%i).id for i in gait(0,0)}
    for fr in range(1,661):
        t=(fr-1)/60;t0=time.perf_counter()
        for i,x in gait(0,t).items(): d.ctrl[a[i]]=x
        mujoco.mj_step(m,d,hz//60)
        ts.append((time.perf_counter()-t0)*1e3)
        if fr in (15,30,45,60,90): print('mujoco,%d,-,%.2f,'%(hz,fr/60)+','.join('%.3f'%v for v in list(d.site('s0').xpos)+list(d.site('s2').xpos)))
    ts=sorted(ts[60:]);print('# mujoco timing, 1 doll flat floor, %d Hz: median %.3f ms, p99 %.3f ms per 1/60 s; warnings %s'%(hz,ts[300],ts[594],[w.number for w in d.warning]))
print('mujoco',mujoco.__version__);print('engine,hz,peak_fist_speed,t_peak_ms,elev_deg,peak_acc_60hz_window')
for h in (60,120,240,480,960,1920): strike(h)
print('engine,hz,-,t,pelvis xyz,head xyz')
for h in (240,480,960): drop(h)
