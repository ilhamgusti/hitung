import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import importlib.util
s=open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'raw.py')).read().split('# basic:')[0]
exec(s)
ab='<c r="A1"><v>1</v></c><c r="B1"><v>10</v></c>'
pkg('tanpachain.xlsx',[('S',sd(f'<row r="1">{ab}<c r="C1"><f>SUM(A1:A3*B1:B3)</f><v>140</v></c></row><row r="2"><c r="A2"><v>2</v></c><c r="B2"><v>20</v></c></row><row r="3"><c r="A3"><v>3</v></c><c r="B3"><v>30</v></c></row>'))])
pkg('sirkular.xlsx',[('S',sd('<row r="1"><c r="A1"><f>B1</f><v>0</v></c><c r="B1"><f>A1</f><v>0</v></c></row>'))])
pkg('banyak_kolom.xlsx',[('S',sd('<row r="1"><c r="A1"><f>ZZ1+1</f><v>0</v></c><c r="ZZ1"><v>4</v></c></row>'))])
pkg('presisi.xlsx',[('S',sd('<row r="1"><c r="A1"><f>1/3</f><v>0.33</v></c></row>'))],calc='<calcPr fullPrecision="0"/>')
