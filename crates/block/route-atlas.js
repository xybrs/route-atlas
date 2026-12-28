// Defines <route-atlas>. A custom element has to be a JavaScript class, so this is the one script written by hand.
// Everything behind it is WebAssembly, fetched when the first block appears on a page.

const home = new URL('.', import.meta.url).href;
// Changes with every build, so that browsers never mix old files with new ones.
const version = 'VERSION';
const file = name => `${home}${name}?v=${version}`;

let ready;
async function load() {
  // Fonts only work when the page itself knows them, not just the inside of the block.
  document.head.append(Object.assign(document.createElement('link'), { rel: 'stylesheet', href: file('fonts.css') }));
  const [code, packed, index] = await Promise.all([
    import(file('block.js')), fetch(file('block.packed')), fetch(file('index.json')).then(answer => answer.text()),
  ]);
  const unpacked = packed.body.pipeThrough(new DecompressionStream('gzip'));
  await code.default({ module_or_path: new Response(unpacked, { headers: { 'Content-Type': 'application/wasm' } }) });
  return { code, index };
}

class RouteAtlas extends HTMLElement {
  async connectedCallback() {
    const { code, index } = await (ready ??= load());
    if (this.isConnected && !this.block) this.block = code.mount(this, home, index);
  }

  disconnectedCallback() {
    this.block?.free();
    this.block = null;
  }
}

if (!customElements.get('route-atlas')) customElements.define('route-atlas', RouteAtlas);
