'use strict';
// Files that must never be half written: written next to it and then moved over it, so a power cut or a full disk never leaves an empty file where your keys and settings were.
const fs = require('fs'), path = require('path');
let n = 0;
function write(file, data) {
  let real = file; try { real = fs.realpathSync(file); } catch { /* new file */ }
  const tmp = path.join(path.dirname(real), `${path.basename(real)}.${process.pid}-${n++}.tmp`);
  try { const h = fs.openSync(tmp, 'w', 0o600); try { fs.writeFileSync(h, data); fs.fdatasyncSync(h); } finally { fs.closeSync(h); } fs.renameSync(tmp, real); }
  catch (e) { try { fs.unlinkSync(tmp); } catch { /* not there */ } throw e; }
}
module.exports = { write };
