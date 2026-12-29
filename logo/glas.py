# Lunox-Logos als Glaskoerper: Sicheln als Abstandsfelder, weich verschmolzen, dann beleuchtet.
import numpy as np, sys
from PIL import Image, ImageDraw, ImageFont, ImageFilter
N=1024
_f=np.fft.fftfreq(N)[:,None]; _g=np.fft.rfftfreq(N)[None,:]
def gf(a,s): return np.fft.irfft2(np.fft.rfft2(a)*np.exp(-2*(np.pi*s)**2*(_f**2+_g**2)),s=a.shape)
y,x=np.mgrid[0:N,0:N]; x=(x+.5)/N*2-1; y=(y+.5)/N*2-1
ROT=((255,150,146),(255,38,52),(196,4,28)); WEISS=((255,255,255),(240,234,238),(176,164,172))
def kreis(cx,cy,r): return np.hypot(x-cx,y-cy)-r
def weichmin(a,b,k):
    h=np.clip(.5+.5*(b-a)/k,0,1); return b+(a-b)*h-k*h*(1-h)
def weichmax(a,b,k): return -weichmin(-a,-b,k)
def sichel(s,cx=.0,r=.60,dick=.20,tief=.0,g=1.0):
    # s=+1: Bauch nach rechts wie ')', s=-1: '('. dick = Staerke in der Mitte, Spitzen laufen aus
    b=s*dick*.5+cx                       # aeusserer Rand in der Mitte
    a=kreis(b-s*r,0,r); i=kreis(b-s*(r+dick)-s*tief,0,r+tief*.0+dick*.0+ (0 if tief==0 else tief*.0))
    return weichmax(weichmax(a,-kreis(b-s*(r+dick)*1.0-s*0.10,0,r+0.10),.015),np.abs(y)-g,.02)
def bogen(cx,cy,r,w,ab,bis):
    # Kreisbogen mit runden Enden, Winkel in Grad
    m=np.radians((ab+bis)/2); h=np.radians((bis-ab)/2); px,py=x-cx,y-cy
    u,v=px*np.cos(m)+py*np.sin(m),-px*np.sin(m)+py*np.cos(m); v=np.abs(v)
    e=np.hypot(u-r*np.cos(h),v-r*np.sin(h)); innen=np.arctan2(v,u)<=h
    return np.where(innen,np.abs(np.hypot(u,v)-r),e)-w
def drehe(f,grad):
    global x,y
    a=np.radians(grad); ox,oy=x,y; x,y=ox*np.cos(a)+oy*np.sin(a),-ox*np.sin(a)+oy*np.cos(a); r=f(); x,y=ox,oy; return r
def verlauf(c,t):
    t=np.clip(t,0,1)[...,None]; c=[np.array(k,float)/255 for k in c]
    return np.where(t<.5,c[0]+(c[1]-c[0])*t*2,c[1]+(c[2]-c[1])*(t*2-1))
def koerper(rot,weiss,k=.10,misch=.075,rund=.075,hell=False,mehrrot=0.0,ausgleich=0.0):
    """Ein Glaskoerper aus roter und weisser Form: sie fliessen an der Beruehrung ineinander.
    ausgleich: Weiss strahlt und die helle Naht zaehlt fuers Auge zu Weiss. 1 gleicht das zugunsten von Rot aus."""
    d=weichmin(rot,weiss,k); a=np.clip(.5-d*N/2/1.2,0,1); innen=np.clip(-d,0,1)
    h=np.sqrt(1-(1-np.clip(innen/rund,0,1))**2)*rund; h=gf(h,N*.0035)
    gy,gx=np.gradient(h,2/N); nz=1/np.sqrt(1+gx*gx+gy*gy); nx,ny=-gx*nz,-gy*nz
    t=(y+.62)/1.24; w=1/(1+np.exp(-(weiss-rot+mehrrot)/misch*4))         # 1 = rot
    w=np.clip(w,0,1)[...,None]; ws=[(70,64,70),(34,29,33),(12,9,11)] if hell else WEISS
    rot3=[tuple(c+(z-c)*ausgleich for c,z in zip(a_,b_)) for a_,b_ in zip(ROT,((255,146,142),(255,46,58),(224,18,40)))]
    f=verlauf(rot3,t)*w+verlauf(ws,t)*(1-w)
    naht=(4*w*(1-w))[...,0]*np.clip(innen/.03,0,1); f=f+naht[...,None]*np.array([.55,.30,.32])*(.0 if hell else .8*(1-.6*ausgleich))  # die Verschmelzung leuchtet
    # Licht von oben links, Gegenlicht unten rechts im Glas, heller Rand
    l=np.clip(nx*-.55+ny*-.72+nz*.42,0,1); s=l**26*.95; geg=np.clip(nx*.5+ny*.75,0,1)**2*.42; rand=(1-nz)**2.2*.42
    dunkel=np.clip(nx*.35+ny*.55,0,1)*.30
    f=f*(1-dunkel[...,None])+(s+rand*.5)[...,None]*(1-w*np.array([.0,.55,.5])*ausgleich)+geg[...,None]*(verlauf(ROT,t*0+.12)*w+.9*(1-w))*.8
    # Schmaler Glanz ueber der oberen Haelfte
    glanz=np.clip(1-np.abs(innen-rund*.55)/(rund*.28),0,1)*np.clip(-(nx*.6+ny*.8),0,1)*np.clip(.25-y,0,1)*.7
    f=f+glanz[...,None]
    return np.clip(f,0,1),a,w[...,0]
def kachel(rot,weiss,**kw):   # Polarlicht, Stufe 2: dunkles Petrol, unten Mint
    f,a,w=koerper(rot,weiss,**kw); r=.44; oben,unten=np.array([12,60,71])/255,np.array([2,26,32])/255; mint,kante=np.array([126,233,201])/255,np.array([189,243,225])/255
    q=np.hypot(np.maximum(np.abs(x)-.94+r,0),np.maximum(np.abs(y)-.94+r,0))-r+np.minimum(np.maximum(np.abs(x),np.abs(y))-.94+r,0)
    t=np.clip((y+.94)/1.5,0,1)[...,None]; t=t*t*(3-2*t); b=oben*(1-t)+unten*t
    s=(np.exp(-((x/.8)**2+((y-1.04)/.50)**2))*.40)[...,None]; b=b*(1-s)+mint*np.array([.28,.78,.80])*s
    # roter Schein: ueberblenden statt addieren, sonst wird Rot auf Petrol grau-lila
    g=np.clip((gf(a*w,N*.045)*.85+gf(a*w,N*.014)*.45)*.62,0,1)[...,None]; b=b*(1-g)+np.array([.86,.05,.11])*g+gf(a*(1-w),N*.03)[...,None]*.08
    b=b*(1-gf(np.roll(a,int(N*.012),0),N*.01)[...,None]*.35)
    rand=np.clip(1-np.abs(q+.006)/.0065,0,1)[...,None]; b=b+rand*(kante*(np.clip(.75-y,.1,1.4)*.42)[...,None]+mint*(np.clip(y,0,1)*.75)[...,None])
    o=b*(1-a[...,None])+f*a[...,None]; m=np.clip(.5-q*N/2/1.2,0,1)
    return Image.fromarray((np.dstack([np.clip(o,0,1),m])*255).astype('uint8'),'RGBA')
def frei(rot,weiss,hell=False,**kw):
    f,a,w=koerper(rot,weiss,hell=hell,**kw); return Image.fromarray((np.dstack([f,a])*255).astype('uint8'),'RGBA')
R=dict(r=.66,dick=.235)
def deck(s=1.0,ab=.095,ox=0,rot=1.0): return sichel(1,ox-ab*s,.62*s,.235*s*rot,g=2),sichel(-1,ox+ab*s,.62*s,.235*s,g=2)
DECK=dict(k=.15,misch=.17,mehrrot=.008,ausgleich=1.0); DROT=1.05   # beides fuers Auge gleich gross
def mondring(c,s,R,innen,weg): return weichmax(kreis(c,0,R),-kreis(c-s*weg,0,innen),.02)
def web1():   # Das X, aussen duenn zu zwei Ringen geschlossen: Endlosschleife
    return mondring(-.345,1,.385,.275,.072),mondring(.345,-1,.385,.275,.072)
def ellipse(a,b,w):
    f=np.sqrt((x/a)**2+(y/b)**2)+1e-6; g=np.sqrt((x/a**2)**2+(y/b**2)**2)/f+1e-6; return np.abs((f-1)/g)-w
def web2():   # Das X mit Umlaufbahn: rundum erreichbar
    r,w=deck(.86,.10); X=np.minimum(r,w); o=drehe(lambda:ellipse(.80,.235,.036),-24); vorn=drehe(lambda:y,-24)>0
    o_h=np.where(vorn,9,np.maximum(o,-(X-.038))); o_v=np.where(vorn,o,9); lu=np.where(vorn,-(o-.040),-9)
    r,w=np.maximum(r,lu),np.maximum(w,lu); o=np.minimum(o_h,o_v)
    return np.minimum(r,np.where(x>=0,o,9)),np.minimum(w,np.where(x<0,o,9))
def os1():    # Das X im Ring: der Kern
    r,w=deck(.70); o=np.abs(np.hypot(x,y)-.65)-.036
    return np.minimum(r,np.where(x<0,o,9)),np.minimum(w,np.where(x>=0,o,9))
def os2():    # Vier Sicheln, Ruecken an Ruecken
    f=lambda g:drehe(lambda:sichel(1,-.185,.43,.19,g=2),g)
    return np.minimum(f(0),f(180)),np.minimum(f(90),f(270))
def capture(dreh=-40,cx=.60,r=.68,dick=.295,dy=.115,punkt=.205):
    # Die zwei Sicheln aus dem X, vertauscht: aus ')(' wird '()', eine Blende um den roten Aufnahmepunkt.
    # Gegeneinander versetzt, damit jede Spitze an der anderen vorbeilaeuft
    def s(gr):
        def f():
            global y
            oy=y; y=oy-dy; d=sichel(1,cx-dick*.5,r,dick,g=2); y=oy; return d
        return drehe(f,gr)
    return np.minimum(s(dreh),kreis(0,0,punkt)),s(dreh+180)
CAPTURE=dict(rund=.075,k=.02,misch=.10)
if __name__=='__main__':   # python glas.py: Logo hier, Programmsymbol und das X fuer den Kopf nach ../res
    import os
    hier=os.path.dirname(os.path.abspath(__file__)); res=os.path.join(hier,'..','res')
    for n,h in (('x.png',False),('x-hell.png',True)):
        z=frei(*deck(rot=DROT),hell=h,**DECK); z.crop(z.getbbox()).resize((152,172),Image.LANCZOS).save(os.path.join(res,n))
    q=kachel(*capture(),**CAPTURE); q.save(os.path.join(hier,'lunox-capture.png')); frei(*capture(),**CAPTURE).save(os.path.join(hier,'lunox-capture-frei.png'))
    q=q.crop(q.getbbox()); gr=[16,20,24,32,40,48,64,128,256]
    # Klein zaehlt die Form: weniger Rand, dickere Sicheln
    k=kachel(*capture(dick=.33,punkt=.24,cx=.64,r=.72,dy=.10),**CAPTURE); k=k.crop(k.getbbox())
    b=[(k if g<=32 else q).resize((g,g),Image.LANCZOS) for g in gr]
    b[-1].save(os.path.join(res,'symbol-256.png')); b[-1].save(os.path.join(res,'symbol.ico'),sizes=[(g,g) for g in gr],append_images=b[:-1])
    # Neben der Uhr, solange nichts aufgenommen wird: dasselbe ohne Rot
    def grau(i): a=i.getchannel('A'); g=i.convert('L').point(lambda v:min(255,int(v*1.25+14))); return Image.merge('RGBA',(g,g,g,a))
    r=[grau(i) for i in b[:5]]; r[-1].save(os.path.join(res,'symbol-ruhe.ico'),sizes=[(g,g) for g in gr[:5]],append_images=r[:-1])
