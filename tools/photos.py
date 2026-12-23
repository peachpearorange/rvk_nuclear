"""Street photos of a place from Mapillary, cropped towards it, to compare the game with.

usage: MAPILLARY_TOKEN=... python tools/photos.py CACHE_DIR OUT.png NAME=X,Y[,PITCH] NUMBER ...
X is metres east and Y metres north, as in city.json. NUMBER is a building there: every long wall of it is looked at. The first run lists every photo in town (half a minute).
Prints where each photo was taken and which way it looks. N, NEAR, FAR and BEST choose how many and how far off.
"""
import json,sys,math,io,urllib.request,urllib.parse,os,concurrent.futures as cf
from pyproj import Transformer
from shapely.geometry import Polygon,LineString,Point
from shapely import STRtree
from PIL import Image,ImageDraw
import numpy as np
from pathlib import Path
S=Path(sys.argv[1]); S.mkdir(parents=True,exist_ok=True)
tok=os.environ['MAPILLARY_TOKEN']
T=Transformer.from_crs('EPSG:4326','+proj=aeqd +lat_0=64.1435 +lon_0=-21.9325 +datum=WGS84',always_xy=True)
B=Transformer.from_crs('+proj=aeqd +lat_0=64.1435 +lon_0=-21.9325 +datum=WGS84','EPSG:4326',always_xy=True)
def box(b):
    a=B.transform(*b); c=B.transform(b[0]+200,b[1]+200)
    F='id,computed_geometry,geometry,computed_compass_angle,compass_angle,captured_at,is_pano,width'
    u='https://graph.mapillary.com/images?'+urllib.parse.urlencode({'fields':F,'limit':2000,'bbox':f'{a[0]:.6f},{a[1]:.6f},{c[0]:.6f},{c[1]:.6f}'})
    return json.load(urllib.request.urlopen(urllib.request.Request(u,headers={'Authorization':'OAuth '+tok}),timeout=25))['data']
if not (S/'all.json').exists():
    with cf.ThreadPoolExecutor(8) as ex: found=[i for d in ex.map(box,[(x,y) for x in range(-1300,1300,200) for y in range(-1400,1400,200)]) for i in d]
    (S/'all.json').write_text(json.dumps(list({i['id']:i for i in found}.values())))
A=json.load(open(S/'all.json'))
for i in A:
    g=(i.get('computed_geometry') or i['geometry'])['coordinates']; i['p']=T.transform(*g); i['h']=i.get('computed_compass_angle') or i.get('compass_angle') or 0
city=json.load(open(Path(__file__).resolve().parent.parent/'assets/city/city.json'))['buildings']
P=[Polygon(b['ring']).buffer(0) for b in city]; tree=STRtree(P)
N=int(os.environ.get('N',3)); FAR=float(os.environ.get('FAR',55)); NEAR=float(os.environ.get('NEAR',10))
def pick(x,y):
    t=Point(x,y); own={int(k) for k in tree.query(t) if P[k].buffer(1).contains(t)}
    c=[]
    for i in A:
        d=math.dist(i['p'],(x,y))
        if not NEAR<d<FAR: continue
        b=math.degrees(math.atan2(x-i['p'][0],y-i['p'][1])); off=(b-i['h']+180)%360-180
        if not i.get('is_pano') and abs(off)>28: continue
        l=LineString([i['p'],(x,y)])
        if any(int(k) not in own and P[k].intersection(l).length>1 for k in tree.query(l)): continue
        year=1970+i['captured_at']/31557600000
        c.append((abs(d-float(os.environ.get('BEST',28)))/12+(0 if i.get('is_pano') else abs(off)/14)-(year-2017)*.12-(i.get('width') or 0)/4000,i,off,d))
    c.sort(key=lambda q:q[0]); out=[]
    for q in c:
        if all(math.dist(q[1]['p'],o[1]['p'])>9 for o in out): out.append(q)
        if len(out)==N: break
    return out
def walls(k):
    """The best photo of each long wall of a building, from anywhere in front of it."""
    q=P[k]; r=list(q.simplify(1.5).exterior.coords); s=1 if q.exterior.is_ccw else -1; c=[]
    for a,b in zip(r,r[1:]):
        l=math.dist(a,b)
        if l<8: continue
        n=((b[1]-a[1])/l*s,(a[0]-b[0])/l*s); m=((a[0]+b[0])/2+n[0]*.5,(a[1]+b[1])/2+n[1]*.5)
        for i in A:
            dx,dy=i['p'][0]-m[0],i['p'][1]-m[1]; d=math.hypot(dx,dy)
            if not NEAR<d<FAR or (dx*n[0]+dy*n[1])/d<.35 or q.buffer(2).contains(Point(i['p'])): continue
            off=(math.degrees(math.atan2(-dx,-dy))-i['h']+180)%360-180
            if not i.get('is_pano') and abs(off)>32: continue
            l2=LineString([i['p'],m])
            if any(P[j].intersection(l2).length>1 for j in tree.query(l2)): continue
            year=1970+i['captured_at']/31557600000
            c.append((abs(d-l*.9-12)/12+(0 if i.get('is_pano') else abs(off)/14)-(year-2017)*.1-(i.get('width') or 0)/4000-l/25,i,off,d,(a,b)))
    c.sort(key=lambda q:q[0]); out=[]; seen={}
    for q in c:
        if seen.get(q[4],0)<1+(len(seen)<2) and all(math.dist(q[1]['p'],o[1]['p'])>12 for o in out): out.append(q[:4]); seen[q[4]]=seen.get(q[4],0)+1
        if len(out)==N: break
    return out
def load(i):
    f=S/f"{i['id']}.jpg"
    if not os.path.exists(f):
        big='thumb_original_url' if i.get('is_pano') else 'thumb_2048_url'
        r=urllib.request.Request(f"https://graph.mapillary.com/{i['id']}?fields={big}",headers={'Authorization':'OAuth '+tok})
        u=json.load(urllib.request.urlopen(r,timeout=25))[big]
        open(f,'wb').write(urllib.request.urlopen(u,timeout=60).read())
    return Image.open(f).convert('RGB')
def view(i,off,pitch=8,fov=80,w=900,h=640):
    im=load(i)
    if not i.get('is_pano'): im.thumbnail((w,h*1.2)); return im
    if im.width>5000: im=im.resize((5000,2500))
    a=np.asarray(im); f=w/2/math.tan(math.radians(fov/2)); X,Y=np.meshgrid(np.arange(w)-w/2,h/2-np.arange(h)); Z=np.full_like(X,f)
    p=math.radians(pitch); Y2=Y*math.cos(p)+Z*math.sin(p); Z2=Z*math.cos(p)-Y*math.sin(p)
    lon=np.arctan2(X,Z2)+math.radians(off); lat=np.arctan2(Y2,np.hypot(X,Z2))
    u=((lon/(2*math.pi)+.5)%1*a.shape[1]).astype(int)%a.shape[1]; v=((.5-lat/math.pi)*a.shape[0]).astype(int).clip(0,a.shape[0]-1)
    return Image.fromarray(a[v,u])
if __name__=='__main__':
    rows=[]
    for arg in sys.argv[3:]:
        if '=' not in arg: rows.append((arg,[0,0,10],walls(int(arg)))); continue
        n,c=arg.split('='); c=[float(v) for v in c.split(',')]; rows.append((n,c,pick(c[0],c[1])))
    with cf.ThreadPoolExecutor(6) as ex:
        ims=list(ex.map(lambda q:view(q[1],q[2],q[4]),[(*q,(r[1]+[8])[2]) for r in rows for q in r[2]]))
    W,H=900,680; C=int(os.environ.get('C',4)); tot=max(1,len(ims)); sheet=Image.new('RGB',(W*C,H*-(-tot//C))); d=ImageDraw.Draw(sheet); k=0; log={}
    for j,(n,c,qs) in enumerate(rows):
        for m,q in enumerate(qs):
            x0,y0=W*(k%C),H*(k//C); sheet.paste(ims[k],(x0,y0)); k+=1; i=q[1]
            s=f"{n} {i['id']} from ({i['p'][0]:.0f},{i['p'][1]:.0f}) {q[3]:.0f} m {int(1970+i['captured_at']/31557600000)}"
            d.rectangle([x0,y0,x0+560,y0+16],fill=0); d.text((x0+3,y0+2),s,fill='white'); print(s,'yaw',round((q[2]+i['h'])%360))
        if not qs: print(n,'NONE')
    sheet.thumbnail((2000,2000)); sheet.save(sys.argv[2])
