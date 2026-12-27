// Translating on this computer (packs.rs): Firefox's translator, in a worker so the toolbar never waits for it. It takes
// about 400 MB while it runs, so it ends after a minute without work.

// Runs in the worker, after Firefox's own script, which gives loadBergamot.
function translatorWorker() {
  let translate;
  const build = ({ wasm, pairs }, ready) => {
    const engine = loadBergamot({ INITIAL_MEMORY: 41943040, wasmBinary: wasm, print() {}, printErr() {}, onAbort() { throw new Error('stopped'); }, onRuntimeInitialized() {
      const load = (file, align) => { const m = new engine.AlignedMemory(file.byteLength, align); m.getByteArrayView().set(new Uint8Array(file)); return m; };
      const models = pairs.map(({ name, files }) => {
        const find = (start) => Object.keys(files).find((f) => f.startsWith(start));
        const vocabs = new engine.AlignedMemoryList();
        for (const f of find('vocab') ? [find('vocab')] : [find('srcvocab'), find('trgvocab')]) vocabs.push_back(load(files[f], 64));
        const config = { // as Firefox sets it
          'beam-size': 1, normalize: '1.0', 'word-penalty': 0, 'max-length-break': 128, 'mini-batch-words': 1024, workspace: 128, 'max-length-factor': '2.0',
          'skip-cost': true, 'cpu-threads': 0, quiet: true, 'quiet-translation': true, alignment: 'soft',
          'gemm-precision': find('model').endsWith('intgemm8.bin') ? 'int8shiftAll' : 'int8shiftAlphaAll',
        };
        const [from, to] = name.startsWith('en-') ? ['en', name.slice(3)] : [name.slice(0, -3), 'en'];
        const text = Object.entries(config).map(([k, v]) => k + ': ' + v + '\n').join('');
        return new engine.TranslationModel(from, to, text, load(files[find('model')], 256), load(files[find('lex')], 64), vocabs, null);
      });
      const service = new engine.BlockingService({ cacheSize: 0 });
      translate = (texts) => {
        const messages = new engine.VectorString(), options = new engine.VectorResponseOptions();
        for (const t of texts) { messages.push_back(t); options.push_back({ qualityScores: false, alignment: true, html: true }); }
        const answers = models[1] ? service.translateViaPivoting(models[0], models[1], messages, options) : service.translate(models[0], messages, options);
        const out = texts.map((_, i) => answers.get(i).getTranslatedText());
        for (const used of [messages, options, answers]) used.delete();
        return out;
      };
      ready();
    } });
  };
  onmessage = ({ data }) => {
    try {
      if (data.wasm) build(data, () => postMessage(true));
      else postMessage(translate(data));
    } catch { postMessage(null); }
  };
}

let translator = null, translatorPairs = '', translatorIdle, translatorTurn = Promise.resolve();
function endTranslator() {
  translator?.terminate();
  translator = null;
}
const askTranslator = (message, files = []) => new Promise((done, fail) => {
  translator.onmessage = (e) => (e.data ? done(e.data) : fail());
  translator.onerror = fail;
  translator.postMessage(message, files);
});
async function startTranslator({ base, pairs }) {
  const get = async (path) => { const r = await fetch(base + path); if (!r.ok) throw r.status; return r.arrayBuffer(); };
  const [script, wasm] = await Promise.all([get('engine/bergamot.js'), get('engine/bergamot.wasm')]);
  const loaded = await Promise.all(pairs.map(async ({ name, files }) => ({ name, files: Object.fromEntries(await Promise.all(files.map(async (f) => [f, await get(name + '/' + f)]))) })));
  const link = URL.createObjectURL(new Blob([script, '\n(' + translatorWorker + ')()'], { type: 'text/javascript' }));
  translator = new Worker(link);
  URL.revokeObjectURL(link);
  await askTranslator({ wasm, pairs: loaded }, [wasm, ...loaded.flatMap((p) => Object.values(p.files))]);
}
// job: { tab, run, id, base, pairs: [{ name, files }], texts }. One at a time, in the order they come.
// shortcut: tabs in different languages, translated at the same moment, make it start over for each; keep both loaded if that's ever common.
function localTranslate({ tab, run, id, texts, ...job }) {
  translatorTurn = translatorTurn.then(async () => {
    clearTimeout(translatorIdle);
    let answer = null;
    try {
      const pairs = job.pairs.map((p) => p.name).join();
      if (pairs !== translatorPairs) endTranslator();
      translatorPairs = pairs;
      if (!translator) await startTranslator(job);
      answer = await askTranslator(texts);
    } catch { endTranslator(); }
    sendJson('local-done', { tab, run, id, texts: answer });
    translatorIdle = setTimeout(endTranslator, 60000);
  });
}
