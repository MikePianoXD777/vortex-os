# Lo usa generar.sh: del índice de Ajustes y los renglones PERILLA saca launcher/ajustes.json
import json,re,sys
G,R=sys.argv[1:3]
en=json.load(open(R+'/shell/src/assets/languages/en.json'))
def hay(k):
    o=en
    for p in k.split('.'):
        if not isinstance(o,dict) or p not in o: return False
        o=o[p]
    return isinstance(o,str)
# Las filas de cada monitor (DisplayMonitorCard.qml) no salen en un sway sin pantalla
FIJOS=[
    {'t': 'guide.display.gamma.title', 'k': 'luz azul nocturna noche brillo calida ojos night light gamma blue filter', 'd': 'guide.display.gamma.desc', 'tab': 'display', 'sub': 'display_general', 'i': '\U000f0594', 'c': '@luz'},
    {'t': 'guide.display.schedule.title', 'd': 'guide.display.schedule.desc', 's': 'guide.display.gamma.title', 'tab': 'display', 'sub': 'display_general', 'i': '\U000f0954'},
    {'t': 'guide.display.temperature.title', 'd': 'guide.display.temperature.desc', 's': 'guide.display.gamma.title', 'tab': 'display', 'sub': 'display_general', 'i': '\U000f050f'},
    {'t': 'guide.display.uiscale.title', 'k': 'tamaño letra texto grande chico pequeño zoom escala interfaz font size ui scale dpi', 'd': 'guide.display.uiscale.desc', 'tab': 'display', 'sub': 'display_general', 'i': '\U000f034d'},
]
per={}; grupo={}
for l in open(G+'/log.txt',errors='replace'):
    if 'GRUPO ' in l: k,g=json.loads(l.split('GRUPO ',1)[1]); grupo[k]=g
    if 'PERILLA ' in l:
        x=json.loads(l.split('PERILLA ',1)[1]); per[x['k']]=x
sal=[];fuera=[];con=[];sin=[]
for a in json.load(open(G+'/indice.json'))['items']:
    if not hay(a['title']): fuera.append(a['title']); continue
    o={'t':a['title']}
    if a['desc'] and hay(a['desc']): o['d']=a['desc']
    if a['section'] and hay(a['section']): o['s']=a['section']
    g=grupo.get(a['tab']+'|'+a['subtab']+'|'+a['id'].lower())
    if 's' not in o and g and hay(g) and g!=a['title']: o['s']=g
    o['tab']=a['tab']; o['sub']=a['subtab']; o['i']=a['icon']
    if a['keywords']: o['k']=a['keywords']
    if a['id']!=re.sub(r'[\x00-\x2f\x3a-\x5e\x60\x7b-\x7f\s]','_',a['title'].lower()): o['id']=a['id']
    p=per.get(a['tab']+'|'+a['subtab']+'|'+a['id'].lower())
    if p:
        d=p['d']
        if len(d)==1 and not d[0][0].startswith(('lockscreen.','idle.manualInhibit')) and d[0][2] in('true','false') and p.get('refleja') and p.get('vuelve') and p.get('sigue'):
            o['c']=d[0][0]; 
            if (d[0][2]=='true')==p['c']: o['inv']=True
            if p['fabrica']: o['f']=True
            con.append((o['c'],o['t']))
        else: sin.append((a['id'],[x[0] for x in d],p.get('refleja'),p.get('sigue')))
    sal.append(o)
sal+=[o for o in FIJOS if o['t'] not in {x['t'] for x in sal}]
open(R+'/shell/src/quickshell/launcher/ajustes.json','w').write('[\n'+',\n'.join(json.dumps(o,ensure_ascii=False) for o in sal)+'\n]\n')
print(len(sal),'ajustes;',len(con),'de prender'); print('FUERA',fuera); print('CON'); [print('  ',*c) for c in con]; print('SIN'); [print('  ',*c) for c in sin]
