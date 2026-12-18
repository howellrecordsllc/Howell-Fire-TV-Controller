// Sync the editable theme sources with the self-contained Tauri page.
// Usage: node tools/themes.cjs [--check] [--preview]
const fs = require('node:fs');
const path = require('node:path');
const root = path.join(__dirname, '..');
const target = path.join(root, 'ui', 'index.html');
const read = file => fs.readFileSync(file, 'utf8').replace(/\r\n/g, '\n');
const current = read(target);
let page = current;
function embed(file, start, end) {
  const source = read(path.join(root, 'appearance', file));
  const i = page.indexOf(start);
  const j = page.indexOf(end, i + start.length);
  if (i < 0 || j < 0 || !source.startsWith(start) || page.lastIndexOf(start) !== i)
    throw Error('Check embedding markers in ' + file);
  page = page.slice(0, i) + source + page.slice(j);
}
embed('themes.css', '/* Appearance.', '</style>');
embed('appearance.html', '<dialog id="appearance"', '\n<script>');
embed('themes.js', '// Appearance is a local transaction.', '\ninit();');
if (page !== current) {
  if (process.argv.includes('--check')) throw Error('Run node tools/themes.cjs to sync the theme sources.');
  fs.writeFileSync(target, page);
}
if (process.argv.includes('--preview')) {
  const native = 'const native=!!window.__TAURI__?.core?.invoke;';
  const init = 'init();\n</script>';
  if (!page.includes(native) || !page.includes(init)) throw Error('Cannot locate startup code.');
  const output = page.replace(native, 'const native=false;').replace(init, 'init();\nappearance.open();\n</script>');
  fs.writeFileSync(path.join(root, 'Howell-Theme-Picker.html'), output);
}
