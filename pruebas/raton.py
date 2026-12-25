#!/usr/bin/env python3
# raton.py ANCHO ALTO: ratón virtual para probar el shell en sway o Hyprland (wlr-virtual-pointer). Lee órdenes: «mueve X Y», «clic [izq|der|medio]», «baja», «sube», «rueda N», «espera S».
import os,socket,struct,sys,time
W,H=int(sys.argv[1]),int(sys.argv[2])
s=socket.socket(socket.AF_UNIX); s.connect(os.path.join(os.environ['XDG_RUNTIME_DIR'],os.environ['WAYLAND_DISPLAY']))
def st(t): b=t.encode()+b'\0'; return struct.pack('I',len(b))+b+b'\0'*(-len(b)%4)
def m(o,op,d=b''): s.sendall(struct.pack('IHH',o,op,8+len(d))+d)
def lee(cb):
    buf=b''
    while True:
        while len(buf)<8: buf+=s.recv(65536)
        o,op,n=struct.unpack('IHH',buf[:8])
        while len(buf)<n: buf+=s.recv(65536)
        d=buf[8:n]; buf=buf[n:]
        if cb(o,op,d): return
m(1,1,struct.pack('I',2)); m(1,0,struct.pack('I',3)); g={}
def reg(o,op,d):
    if o==2 and op==0:
        n,l=struct.unpack('II',d[:8]); g[d[8:8+l-1].decode()]=n
    return o==3
lee(reg); n=g['zwlr_virtual_pointer_manager_v1']
m(2,0,struct.pack('I',n)+st('zwlr_virtual_pointer_manager_v1')+struct.pack('II',1,4)); m(4,0,struct.pack('II',0,5))
t=lambda: int(time.monotonic()*1000)&0xffffffff
B={'izq':272,'der':273,'medio':274}
def boton(b,e): m(5,2,struct.pack('III',t(),b,e)); m(5,4)
time.sleep(.3)
for l in sys.stdin:
    a=l.split()
    if not a: continue
    if a[0]=='mueve': m(5,1,struct.pack('IIIII',t(),int(a[1]),int(a[2]),W,H)); m(5,4)
    elif a[0]=='clic': b=B[a[1] if len(a)>1 else 'izq']; boton(b,1); time.sleep(.08); boton(b,0)
    elif a[0]=='baja': boton(272,1)
    elif a[0]=='sube': boton(272,0)
    elif a[0]=='rueda': m(5,5,struct.pack('I',0)); m(5,3,struct.pack('IIi',t(),0,int(float(a[1])*15*256))); m(5,4)
    elif a[0]=='espera': time.sleep(float(a[1]))
    time.sleep(.12)
