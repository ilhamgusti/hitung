// cek.cjs <varian> — fungsi yang harus ada dan yang harus hilang di lite
const assert = require('node:assert/strict');
const varian = process.argv[2];
const { Workbook } = require(`./out/${varian}/formualizer_wasm.js`);
const lite = varian === 'lite';
const kasus = [
  ['=SUM(1,2,3)', 6, true],
  ['=XLOOKUP(2,{1,2,3},{10,20,30})', 20, true],
  ['=MEDIAN(1,5,9)', 5, true],
  ['=TEXT(0.5,"0%")', '50%', true],
  ['=ROUND(PMT(0.01,12,-1000),2)', 88.85, false],
  ['=NORM.S.DIST(0,TRUE)', 0.5, false],
  ['=BIN2DEC("101")', 5, false],
];
const wb = new Workbook();
wb.addSheet('S');
const s = wb.sheet('S');
kasus.forEach(([f], i) => wb.setFormula('S', i + 1, 1, f));
wb.evaluateAll();
kasus.forEach(([f, harap, adaDiLite], i) => {
  const v = s.getValue(i + 1, 1);
  if (lite && !adaDiLite) assert.match(JSON.stringify(v), /#NAME\?/, f);
  else if (typeof harap === 'number') assert.ok(Math.abs(v - harap) < 1e-9, `${f} => ${JSON.stringify(v)}`);
  else assert.equal(v, harap, f);
});
console.log(`cek ${varian}: ${kasus.length} lulus`);
