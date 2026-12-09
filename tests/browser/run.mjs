// Browser interaction tests of the page written by `plumb view` (004 research R11).
//
//   PLUMB_BIN=<plumb binary> PLUMB_CHROME=<Chrome binary> node run.mjs [suite ...]
//
// Optional: PLUMB_FIXTURES_BIN (the `plumb-fixtures` binary; default: next to PLUMB_BIN),
// PLUMB_SHOTS (a directory for screenshots), PLUMB_REFERENCE_HW=1 (strict frame-time bounds),
// PLUMB_LARGE=0 (`ui` leaves out the generated 2,000-file view; CI pull requests).
//
// Builds the view files of the test corpora into a temporary directory, launches headless Chrome
// with scrollbars shown, and runs every suite module of this directory (or the named ones). A
// suite is a `.mjs` file whose default export is `async (ctx) => {}`; it reports with
// `ctx.check(label, ok, info)`. Exits 1 when any check fails.

import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import puppeteer from 'puppeteer-core';

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, '..', '..');
const fixtures = path.join(repo, 'tests', 'fixtures');

function need(name, what) {
  const v = process.env[name];
  if (!v) {
    console.error(`run.mjs: set ${name} to ${what} (see tests/browser/README.md)`);
    process.exit(2);
  }
  if (!fs.existsSync(v)) {
    console.error(`run.mjs: ${name} names a file that does not exist: ${v}`);
    process.exit(2);
  }
  return v;
}

const plumb = need('PLUMB_BIN', 'the plumb binary, e.g. target/release/plumb');
const chrome = need('PLUMB_CHROME', 'an installed Chrome or Chromium binary');
const exe = process.platform === 'win32' ? '.exe' : '';
const fixturesBin = process.env.PLUMB_FIXTURES_BIN || path.join(path.dirname(plumb), 'plumb-fixtures' + exe);
const shots = process.env.PLUMB_SHOTS || null;
if (shots) fs.mkdirSync(shots, { recursive: true });

// The two viewports of research R11.
export const viewports = [
  { name: 'laptop', touch: false, vp: { width: 1280, height: 700, deviceScaleFactor: 1 } },
  { name: 'phone', touch: true, vp: { width: 390, height: 844, deviceScaleFactor: 2, isMobile: true, hasTouch: true } },
];

let failed = 0;
let passed = 0;
function check(label, ok, info) {
  const extra = info === undefined ? '' : ' ' + JSON.stringify(info);
  console.log(`${ok ? 'PASS' : 'FAIL'} ${label}${ok ? '' : extra}`);
  if (ok) passed++;
  else failed++;
  return ok;
}
const sleep = ms => new Promise(r => setTimeout(r, ms));
async function shot(page, name) {
  if (shots) await page.screenshot({ path: path.join(shots, `${name}.png`) });
}

// ---- suites ----
const wanted = process.argv.slice(2);
const suites = fs
  .readdirSync(here)
  .filter(f => f.endsWith('.mjs') && f !== 'run.mjs' && !f.startsWith('_'))
  .map(f => f.slice(0, -4))
  .filter(n => wanted.length === 0 || wanted.includes(n))
  .sort();
for (const w of wanted) if (!suites.includes(w)) check(`suite ${w} exists`, false);

// ---- view files ----
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'plumb-view-browser-'));
function copyCorpus(src, dst) {
  fs.cpSync(src, dst, { recursive: true });
  return dst;
}
// A temporary copy of `view-edge` with `variants/<name>.toml` as its `plumb.toml`.
function edgeVariant(name) {
  const dir = copyCorpus(path.join(fixtures, 'view-edge'), path.join(tmp, `corpus-view-edge-${name}`));
  fs.copyFileSync(path.join(dir, 'variants', `${name}.toml`), path.join(dir, 'plumb.toml'));
  return dir;
}
// name → { root (corpus directory), exit (expected exit code), prepare? }
const corpora = {
  invoicing: { root: () => path.join(fixtures, 'invoicing'), exit: 0 },
  'view-nist': { root: () => path.join(fixtures, 'view-nist'), exit: 0 },
  'view-hostile': { root: () => path.join(fixtures, 'view-hostile'), exit: 0 },
  // The untyped document's `type.missing` hides nothing (the view is complete) but is a
  // finding: exit 1, as `plumb graph`.
  'view-edge': { root: () => path.join(fixtures, 'view-edge'), exit: 1 },
  // Incomplete view: validation findings keep items out; the file is still written.
  'validate-broken': { root: () => copyCorpus(path.join(fixtures, 'validate-broken'), path.join(tmp, 'corpus-validate-broken')), exit: 1 },
  // Empty view: an `exclude` selector that matches every document.
  'view-edge-all-excluded': {
    root: () => {
      const dir = copyCorpus(path.join(fixtures, 'view-edge'), path.join(tmp, 'corpus-view-edge-all-excluded'));
      fs.copyFileSync(path.join(dir, 'variants', 'all-excluded.toml'), path.join(dir, 'plumb.toml'));
      return dir;
    },
    // `type.missing` of the (hidden) untyped document is still a finding.
    exit: 1,
  },
  // Group identity (US2): `view-edge` plus a real folder named `(top level)`, whose group has
  // the same display name as the root folder's group.
  'view-edge-top-level': {
    root: () => {
      const dir = copyCorpus(path.join(fixtures, 'view-edge'), path.join(tmp, 'corpus-view-edge-top-level'));
      fs.mkdirSync(path.join(dir, '(top level)'));
      fs.writeFileSync(path.join(dir, '(top level)', 'real.md'), '---\nid: note-real-top\ntype: note\ntitle: In a folder named top level\n---\n\n# Real\n\nA document in a folder literally named `(top level)`.\n\n3. third step\n4. fourth step\n');
      return dir;
    },
    // `type.missing` of `untyped.md`, as `view-edge`.
    exit: 1,
  },
  // US6 (search.mjs): a copy of invoicing with three documents that put one result in each
  // match class of the query `rule-payment`: ID equal (`rule-payment`), label prefix
  // (`Rule-payment exceptions`, other case), other match (a label containing it).
  'invoicing-search': {
    root: () => {
      const dir = copyCorpus(path.join(fixtures, 'invoicing'), path.join(tmp, 'corpus-invoicing-search'));
      fs.writeFileSync(path.join(dir, 'rules', 'payment.md'), '---\nid: rule-payment\ntype: rule\ntitle: Pay within the term\n---\n\n# Pay within the term\n\nCustomers pay within the agreed term.\n');
      fs.writeFileSync(path.join(dir, 'definitions', 'zz-exception.md'), '---\nid: def-exception\ntype: definition\ntitle: Rule-payment exceptions\n---\n\n# Exceptions\n\nCases where the payment rule does not apply.\n');
      fs.writeFileSync(path.join(dir, 'procedures', 'apply-rule.md'), '---\nid: proc-apply-rule\ntype: procedure\ntitle: Apply the rule-payment check\nrefs:\n  requires:\n    - rule-payment\n---\n\n# Apply the check\n\nCheck the term before sending.\n');
      return dir;
    },
    exit: 0,
  },
  // US5: `view-edge` variants (README "Variants"); exit 1 for the untyped document's finding.
  'view-edge-family': { root: () => edgeVariant('family'), exit: 1 },
  'view-edge-hide-ref-types': { root: () => edgeVariant('hide-ref-types'), exit: 1 },
  // US4 (T047): `view-hostile` plus a folder and a file named with `<`, `>` and `"`, which
  // cannot be committed (Windows); not on Windows.
  ...(process.platform === 'win32' ? {} : {
    'view-hostile-names': {
      root: () => {
        const dir = copyCorpus(path.join(fixtures, 'view-hostile'), path.join(tmp, 'corpus-view-hostile-names'));
        const folder = path.join(dir, '<b onclick="window.__pwned=1"> "a" \'b\'');
        fs.mkdirSync(folder);
        fs.writeFileSync(path.join(folder, '<img src=x onerror="window.__pwned=1"> \'q\'.md'), '---\nid: src-path-names\ntype: source\ntitle: Path names\n---\n\nText.\n');
        return dir;
      },
      exit: 0,
    },
  }),
  // US4 review r1: `view-hostile` plus a document with a 300-character unbroken title,
  // direction overrides (U+202E) in a field and a list, and a footnote (all platforms).
  'view-hostile-text': {
    root: () => {
      const dir = copyCorpus(path.join(fixtures, 'view-hostile'), path.join(tmp, 'corpus-view-hostile-text'));
      fs.writeFileSync(path.join(dir, 'sources', 'bidi.md'), `---\nid: src-bidi\ntype: source\ntitle: Unbroken${'x'.repeat(300)}\nowner: "\\u202Eevil owner"\ntags:\n  - "\\u202Efirst"\n  - second\n---\n\n# Bidi\n\nA note[^1] here.\n\n[^1]: The note <b>x</b>.\n`);
      return dir;
    },
    exit: 0,
  },
  // A corpus without documents: `view-edge`'s schema and no file.
  empty: {
    root: () => {
      const dir = path.join(tmp, 'corpus-empty');
      fs.mkdirSync(dir, { recursive: true });
      fs.copyFileSync(path.join(fixtures, 'view-edge', 'plumb.toml'), path.join(dir, 'plumb.toml'));
      return dir;
    },
    exit: 0,
  },
  'gen-2000': {
    root: () => {
      const dir = path.join(tmp, 'corpus-gen-2000');
      execFileSync(fixturesBin, ['generate', '--seed', '1', '--files', '2000', '--out', dir], { stdio: 'pipe' });
      return dir;
    },
    exit: 0,
  },
};

const views = {};
function buildView(name, extra = []) {
  const key = extra.length ? `${name}${extra.join('')}` : name;
  if (views[key]) return views[key];
  const c = corpora[name];
  if (!c) throw new Error(`unknown corpus ${name}`);
  const root = c.root();
  const file = path.join(tmp, `${key.replace(/[^A-Za-z0-9-]/g, '_')}.html`);
  const r = spawnSync(plumb, ['--cwd', root, '--format', 'json', 'view', '--out', file, ...extra], { encoding: 'utf8', maxBuffer: 1 << 26 });
  let report = null;
  try {
    report = JSON.parse(r.stdout);
  } catch {
    // reported by the check below
  }
  check(`build view ${key}: exit ${c.exit}`, r.status === c.exit && fs.existsSync(file), { status: r.status, stderr: r.stderr?.slice(0, 400), stdout: r.stdout?.slice(0, 400) });
  views[key] = { name: key, file, url: pathToFileURL(file).href, exit: r.status, report };
  return views[key];
}

// ---- browser ----
const browser = await puppeteer.launch({
  executablePath: chrome,
  headless: true,
  // Scrollbars shown, as on a real desktop (the prototype's setting).
  ignoreDefaultArgs: ['--hide-scrollbars'],
});

async function newPage(v) {
  const page = await browser.newPage();
  await page.setViewport(v.vp);
  return page;
}

// Harness self-check: a scroll box with always-visible scrollbar styles (as the view's panel)
// draws a scrollbar that takes room in both viewports. (Unstyled boxes get overlay scrollbars
// of width 0 in headless Chrome on macOS.)
for (const v of viewports) {
  const page = await newPage(v);
  await page.setContent('<style>#s::-webkit-scrollbar{width:10px}#s::-webkit-scrollbar-thumb{background:#888}</style><div id="s" style="width:200px;height:100px;overflow-y:scroll"><div style="height:1000px"></div></div>');
  const w = await page.evaluate(() => {
    const s = document.getElementById('s');
    return s.offsetWidth - s.clientWidth;
  });
  check(`harness ${v.name}: styled scrollbars take room`, w >= 8, { width: w });
  await page.close();
}

const ctx = { browser, viewports, check, sleep, shot, newPage, view: buildView, corpora: Object.keys(corpora), tmp, repo, referenceHw: process.env.PLUMB_REFERENCE_HW === '1', large: process.env.PLUMB_LARGE !== '0' };
try {
  if (suites.length === 0) console.log('run.mjs: no suite modules found');
  for (const s of suites) {
    console.log(`# ${s}`);
    const mod = await import(pathToFileURL(path.join(here, `${s}.mjs`)).href);
    try {
      await mod.default(ctx);
    } catch (e) {
      check(`suite ${s} ran to the end`, false, { error: String(e && e.stack || e) });
    }
  }
} finally {
  await browser.close();
  fs.rmSync(tmp, { recursive: true, force: true });
}
console.log(`${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
