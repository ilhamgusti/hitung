// node --expose-gc bench.mjs <fz|hf> <salinan|unik> <N>
const [, , eng, pola, Ns] = process.argv;
const N = +Ns;
const mb = (x) => Math.round(x / 1048576);
const bulat = (x) => +x.toFixed(1);

function rumusC(i) {
  if (pola === 'salinan') return `=A${i}*B${i}`;
  switch (i % 4) {
    case 0: return `=A${i}*${i}.5+B${i}`;
    case 1: return `=IF(A${i}>B${i},A${i}+${i},B${i}-${i})`;
    case 2: return `=SUM(A${Math.max(1, i - 9)}:A${i})+${i}`;
    default: return `=ROUND(A${i}/B${i},2)+${i}`;
  }
}
if (!['salinan', 'unik'].includes(pola)) throw new Error(`pola: ${pola}`);

const nilai = [], rumus = [];
for (let i = 1; i <= N; i++) {
  nilai.push([(i % 97) + 1, (i % 13) + 1]);
  rumus.push([rumusC(i), i === 1 ? '=C1' : `=D${i - 1}+C${i}`]);
}

let edit, baca, t0;
if (eng === 'fz') {
  const m = await import('formualizer');
  await m.default();
  t0 = performance.now();
  const wb = new m.Workbook();
  wb.addSheet('S');
  const s = wb.sheet('S');
  s.setValues(1, 1, nilai);
  s.setFormulas(1, 3, rumus);
  wb.evaluateAll();
  edit = (r, v) => { wb.setValue('S', r, 1, v); wb.evaluateAll(); };
  baca = () => s.getValue(N, 4);
} else if (eng === 'hf') {
  const { HyperFormula } = await import('hyperformula');
  t0 = performance.now();
  const hf = HyperFormula.buildFromArray(nilai.map((v, i) => [...v, ...rumus[i]]), { licenseKey: 'gpl-v3', maxRows: 2e6 });
  edit = (r, v) => hf.setCellContents({ sheet: 0, row: r - 1, col: 0 }, v);
  baca = () => hf.getCellValue({ sheet: 0, row: N - 1, col: 3 });
} else throw new Error(`mesin: ${eng}`);
const buildMs = bulat(performance.now() - t0);

const median = (baris) => {
  const a = [];
  for (let k = 0; k < 5; k++) {
    const t = performance.now();
    edit(baris, 1000 + k);
    a.push(performance.now() - t);
  }
  return bulat(a.sort((x, y) => x - y)[2]);
};
const editTopMs = median(1);
const editLastMs = median(N);
global.gc?.();
console.log(JSON.stringify({
  eng, pola, N, buildMs, editTopMs, editLastMs,
  rssMB: mb(process.memoryUsage.rss()), peakMB: Math.round(process.resourceUsage().maxRSS / 1024), hasil: baca(),
}));
