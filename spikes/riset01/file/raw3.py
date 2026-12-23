import sys,os
s=open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'raw.py')).read().split('# basic:')[0]
exec(s)
F=[ # (formula, ref-rows, dynamic)
('_xlfn.LET(_xlpm.x,A1,_xlpm.x+1)',1,0),('_xlfn._xlws.FILTER(A1:A3,A1:A3&gt;1)',2,1),('SUM(_xlfn.ANCHORARRAY(E1))',1,1),('SUM(_xlfn.SINGLE(A1:A3)*A1:A3)',1,1),('_xlfn.SINGLE(A1:A3)',1,0),
('_xlfn.LAMBDA(_xlpm.a,_xlpm.a*2)(A1)',1,0),('DISKON(A2,10%)',1,0),('_xlfn.SEQUENCE(3)',3,1),('_xlfn.BYROW(A1:A3,_xlfn.LAMBDA(_xlpm.r,SUM(_xlpm.r)))',3,1),('SUM(Buah[Isi])',1,0),('SUM(A1:A3*A1:A3)',1,1),('{1,2,3}',1,1)]
def col(n):
    r=''
    while n: n,m=divmod(n-1,26); r=chr(65+m)+r
    return r
c1=''
for i,(f,h,d) in enumerate(F):
    c=col(4+i*1)
    ref=f'{c}1' + (f':{c}{h}' if h>1 else '')
    c1+= f'<c r="{c}1" cm="1"><f t="array" ref="{ref}">{f}</f></c>' if d else f'<c r="{c}1"><f>{f}</f></c>'
pkg('dinamis.xlsx',[('S',sd(f'<row r="1"><c r="A1"><v>1</v></c>{c1}</row><row r="2"><c r="A2"><v>2</v></c></row><row r="3"><c r="A3"><v>3</v></c></row>'))],names='<definedNames><definedName name="DISKON">_xlfn.LAMBDA(_xlpm.harga,_xlpm.persen,_xlpm.harga*(1-_xlpm.persen))</definedName></definedNames>',meta=META)
