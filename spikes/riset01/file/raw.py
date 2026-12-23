"""Builds raw XLSX samples (no openpyxl) + openpyxl sample. usage: raw.py <outdir>"""
import zipfile, sys, os, struct
o=sys.argv[1]
M='http://schemas.openxmlformats.org/spreadsheetml/2006/main'; R='http://schemas.openxmlformats.org/officeDocument/2006/relationships'; P='http://schemas.openxmlformats.org/package/2006/relationships'
def pkg(name, sheets, names='', wbpr='', styles=None, meta=None, extra=None, calc='', ct_extra='', rels_extra='', comp=zipfile.ZIP_DEFLATED):
    ct='<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>'
    rel=''
    sh=''
    for i,(n,x) in enumerate(sheets,1):
        ct+=f'<Override PartName="/xl/worksheets/sheet{i}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>'
        rel+=f'<Relationship Id="rId{i}" Type="{R}/worksheet" Target="worksheets/sheet{i}.xml"/>'
        sh+=f'<sheet name="{n}" sheetId="{i}" r:id="rId{i}"/>'
    styles = styles or '<cellXfs count="4"><xf numFmtId="0"/><xf numFmtId="14"/><xf numFmtId="164"/><xf numFmtId="22"/></cellXfs>'
    ct+='<Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>'
    rel+=f'<Relationship Id="rIdS" Type="{R}/styles" Target="styles.xml"/>'
    st=f'<styleSheet xmlns="{M}"><numFmts count="1"><numFmt numFmtId="164" formatCode="dd/mm/yyyy"/></numFmts><fonts count="1"><font/></fonts><fills count="1"><fill/></fills><borders count="1"><border/></borders><cellStyleXfs count="1"><xf/></cellStyleXfs>{styles}</styleSheet>'
    if meta:
        ct+='<Override PartName="/xl/metadata.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheetMetadata+xml"/>'
        rel+=f'<Relationship Id="rIdM" Type="{R}/sheetMetadata" Target="metadata.xml"/>'
    z=zipfile.ZipFile(os.path.join(o,name),'w',comp)
    w=z.writestr
    w('[Content_Types].xml',ct+ct_extra+'</Types>')
    w('_rels/.rels',f'<Relationships xmlns="{P}"><Relationship Id="rId1" Type="{R}/officeDocument" Target="xl/workbook.xml"/></Relationships>')
    w('xl/workbook.xml',f'<workbook xmlns="{M}" xmlns:r="{R}">{wbpr}<sheets>{sh}</sheets>{names}{calc}</workbook>')
    w('xl/_rels/workbook.xml.rels',f'<Relationships xmlns="{P}">{rel}{rels_extra}</Relationships>')
    w('xl/styles.xml',st)
    if meta: w('xl/metadata.xml',meta)
    for i,(n,x) in enumerate(sheets,1):
        w(f'xl/worksheets/sheet{i}.xml',f'<worksheet xmlns="{M}" xmlns:r="{R}">{x}</worksheet>')
    for k,v in (extra or {}).items(): w(k,v)
    z.close()
META=f'<metadata xmlns="{M}" xmlns:xda="http://schemas.microsoft.com/office/spreadsheetml/2017/dynamicarray"><metadataTypes count="1"><metadataType name="XLDAPR" minSupportedVersion="120000" copy="1" pasteAll="1" pasteValues="1" merge="1" splitFirst="1" rowColShift="1" clearFormats="1" clearComments="1" assign="1" coerce="1" cellMeta="1"/></metadataTypes><futureMetadata name="XLDAPR" count="1"><bk><extLst><ext uri="{{bdbb8cdc-fa1e-496e-a857-3c3f30c029c3}}"><xda:dynamicArrayProperties fDynamic="1" fCollapsed="0"/></ext></extLst></bk></futureMetadata><cellMetadata count="1"><bk><rc t="1" v="0"/></bk></cellMetadata></metadata>'
def sd(rows): return '<sheetData>'+rows+'</sheetData>'
# basic: numbers, stale cache (999), date styles, text, shared formula, table-less
basic=sd('<row r="1"><c r="A1"><v>100</v></c><c r="B1"><f>A1*2</f><v>999</v></c><c r="C1" s="2"><v>46379</v></c><c r="D1" s="2"><f>C1+1</f><v>46380</v></c><c r="E1" t="inlineStr"><is><t>apel</t></is></c><c r="F1" s="3"><v>46379.5</v></c><c r="G1" t="b"><v>1</v></c><c r="H1" t="e"><v>#N/A</v></c></row>'
 '<row r="2"><c r="A2"><v>1</v></c><c r="B2"><f t="shared" ref="B2:B4" si="0">A2+1</f><v>2</v></c></row><row r="3"><c r="A3"><v>2</v></c><c r="B3"><f t="shared" si="0"/><v>3</v></c></row><row r="4"><c r="A4"><v>3</v></c><c r="B4"><f t="shared" si="0"/><v>4</v></c></row>'
 '<row r="5"><c r="A5"><f>SUM(A1:A4)</f><v>106</v></c><c r="B5"><f>FOO(1)</f><v>77</v></c></row>')
pkg('basic.xlsx',[('Data',basic),("It&apos;s Ok",sd('<row r="1"><c r="A1"><f>Data!A1+1</f><v>101</v></c></row>'))],names='<definedNames><definedName name="TOTAL">Data!$A$2:$A$4</definedName><definedName name="SATU">Data!$A$1</definedName></definedNames>')
nofoo=basic.replace('<c r="B5"><f>FOO(1)</f><v>77</v></c>','')
pkg('bersih.xlsx',[('Data',nofoo)])
pkg('d1904.xlsx',[('Data',nofoo)],wbpr='<workbookPr date1904="1"/>')
# legacy vs dynamic
leg=sd('<row r="1"><c r="A1"><v>1</v></c><c r="B1"><v>10</v></c><c r="C1"><f>A1:A3*2</f><v>2</v></c><c r="D1"><f>TOTAL</f><v>1</v></c><c r="E1"><f>SUM(A1:A3*B1:B3)</f><v>10</v></c><c r="F1"><f t="array" ref="F1">SUM(A1:A3*B1:B3)</f><v>140</v></c><c r="G1" cm="1"><f t="array" ref="G1:G3">A1:A3*2</f><v>2</v></c><c r="H1"><f>SATU</f><v>1</v></c><c r="I1"><f t="array" ref="I1:I3">A1:A3+1</f><v>2</v></c><c r="J1"><f>_xlfn.IFS(A1=1,"x")</f><v>x</v></c></row>'
 '<row r="2"><c r="A2"><v>2</v></c><c r="B2"><v>20</v></c><c r="C2"><f>A1:A3*2</f><v>4</v></c><c r="G2"><v>4</v></c><c r="I2"><v>3</v></c></row><row r="3"><c r="A3"><v>3</v></c><c r="B3"><v>30</v></c><c r="G3"><v>6</v></c><c r="I3"><v>4</v></c></row>')
pkg('legacy.xlsx',[('S',leg)],names='<definedNames><definedName name="SATU">S!$A$1</definedName><definedName name="TOTAL">S!$A$1:$A$3</definedName></definedNames>',meta=META)
# sparse
pkg('jarang.xlsx',[('S',sd('<row r="1"><c r="A1"><v>1</v></c></row><row r="1048576"><c r="XFD1048576"><v>2</v></c></row>'))])
pkg('jarang2.xlsx',[('S',sd('<row r="1"><c r="A1"><v>1</v></c></row><row r="200000"><c r="CV200000"><v>2</v></c></row>'))])
# bomb: 400MB of spaces in a sheet
pkg('bom.xlsx',[('S','<sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData>'+' '*(300<<20))])
# external link
pkg('luar.xlsx',[('S',sd('<row r="1"><c r="A1"><f>[1]Src!$A$1+1</f><v>43</v></c><c r="B1"><f>[2]Src!A1</f><v>5</v></c></row>'))],
 extra={'xl/externalLinks/externalLink1.xml':f'<externalLink xmlns="{M}"><externalBook xmlns:r="{R}" r:id="rId1"><sheetNames><sheetName val="Src"/></sheetNames><sheetDataSet><sheetData sheetId="0"><row r="1"><cell r="A1"><v>42</v></cell></row></sheetData></sheetDataSet></externalBook></externalLink>',
 'xl/externalLinks/_rels/externalLink1.xml.rels':f'<Relationships xmlns="{P}"><Relationship Id="rId1" Type="{R}/externalLinkPath" Target="lain.xlsx" TargetMode="External"/></Relationships>'},
 calc='', names='<externalReferences><externalReference r:id="rIdX"/></externalReferences>', rels_extra=f'<Relationship Id="rIdX" Type="{R}/externalLink" Target="externalLinks/externalLink1.xml"/>',
 ct_extra='<Override PartName="/xl/externalLinks/externalLink1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.externalLink+xml"/>')
# broken
open(os.path.join(o,'rusak1.xlsx'),'wb').write(b'bukan zip')
b=open(os.path.join(o,'basic.xlsx'),'rb').read(); open(os.path.join(o,'rusak2.xlsx'),'wb').write(b[:len(b)//2])
pkg('rusak3.xlsx',[('S','<sheetData><row r="1"><c r="A1"><v>abc</v></c></row></sheetData>')])
pkg('rusak4.xlsx',[('S','<sheetData><row r="1"><c r="A1"><v>1</v>')])
open(os.path.join(o,'ole.xlsx'),'wb').write(bytes.fromhex('d0cf11e0a1b11ae1')+b'\0'*600)
