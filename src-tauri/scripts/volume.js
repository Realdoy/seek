// A tab's own volume (0 to 1), called with it as a function. The engines only
// know "muted", so Seek turns down what the page plays: its videos and sounds,
// and what it makes itself (Web Audio, most games). Runs in every frame; the
// top page hands a change on to the frames.
//
// At full volume nothing of the page is touched (bot checks look for that):
// only once you turn a tab down are the few functions below wrapped. The page
// goes on seeing its own volume, so its slider doesn't move and the site
// doesn't remember yours for other tabs.
(function (first) {
  if ("__seekVolume" in window) { window.__seekVolume(first); return; }
  let level = 1, refresh = null;

  function set(v) {
    level = Math.min(1, Math.max(0, Number(v)));
    if (!(level >= 0)) level = 1;
    if (level < 1 && !refresh) refresh = wrap();
    if (refresh) refresh();
    for (let i = 0; i < window.length; i++) try { window[i].postMessage({ __seekVolume: level }, "*"); } catch {}
  }
  Object.defineProperty(window, "__seekVolume", { value: set });
  if (window.top !== window) addEventListener("message", (e) => {
    const v = e.data && e.data.__seekVolume;
    if (typeof v !== "number") return;
    e.stopImmediatePropagation();
    if (e.source === window.parent || e.source === window.top) set(v);
  }, true);

  function wrap() {
    // Before the page's own scripts, or in a page that is already running?
    const early = !document.head;
    const call = Reflect.apply;
    // Looks like the original from outside (a Proxy says "native code").
    const over = (proto, name, how) => {
      const d = Object.getOwnPropertyDescriptor(proto, name), was = d.value;
      Object.defineProperty(proto, name, { ...d, value: new Proxy(was, { apply: (_f, self, args) => how(was, self, args) }) });
      return was;
    };
    const all = (refs, f) => { for (const r of refs) { const x = r.deref(); x ? f(x) : refs.delete(r); } };

    // ---- videos and sounds
    const P = HTMLMediaElement.prototype;
    const { get: read, set: write, ...rest } = Object.getOwnPropertyDescriptor(P, "volume");
    const want = new WeakMap(); // element -> the volume the page gave it
    const routed = new WeakSet(); // heard through Web Audio, turned down there
    const known = new Set();
    const heard = (el) => want.get(el) * (routed.has(el) ? 1 : level);
    function put(el) {
      if (!want.has(el)) { want.set(el, call(read, el, [])); known.add(new WeakRef(el)); }
      const v = heard(el);
      if (Math.abs(call(read, el, []) - v) > 1e-4) call(write, el, [v]);
    }
    Object.defineProperty(P, "volume", {
      ...rest,
      get: new Proxy(read, { apply: (f, el, args) => (want.has(el) ? want.get(el) : call(f, el, args)) }),
      set: new Proxy(write, { apply(f, el, args) {
        call(f, el, args); // a wrong value throws here, as always
        if (!want.has(el)) known.add(new WeakRef(el));
        want.set(el, call(read, el, []));
        put(el);
      } }),
    });
    over(P, "play", (f, el, args) => { if (el instanceof HTMLMediaElement) put(el); return call(f, el, args); });
    for (const type of ["loadstart", "loadedmetadata", "play"])
      addEventListener(type, (e) => { if (e.target instanceof HTMLMediaElement) put(e.target); }, true);
    // The browser's own controls set it without the page: that is what you want to hear.
    addEventListener("volumechange", (e) => {
      const el = e.target;
      if (!(el instanceof HTMLMediaElement) || !want.has(el)) return;
      const now = call(read, el, []);
      if (Math.abs(now - heard(el)) > 1e-3) want.set(el, routed.has(el) || !level ? now : Math.min(1, Math.round(now / level * 1e4) / 1e4));
    }, true);

    // ---- Web Audio
    const gains = new Set();
    if (window.AudioNode && window.GainNode) {
      const Gain = GainNode, Offline = window.OfflineAudioContext;
      const is = (x, name) => typeof window[name] === "function" && x instanceof window[name];
      const live = (node) => !(Offline && node.context instanceof Offline);
      const ends = new WeakMap(); // context -> the last step before the speakers
      const own = new WeakMap(); // source -> its own step
      let link, cut;
      const step = (ctx) => { const g = new Gain(ctx, { gain: level }); gains.add(new WeakRef(g)); return g; };

      link = over(AudioNode.prototype, "connect", (f, node, args) => {
        const to = args[0];
        if (!(node instanceof AudioNode) || !live(node) || !(to instanceof AudioNode)) return call(f, node, args);
        if (is(node, "MediaElementAudioSourceNode")) {
          if (early) routed.add(node.mediaElement);
          put(node.mediaElement);
        }
        if (early) {
          if (!is(to, "AudioDestinationNode") || to.context !== node.context) return call(f, node, args);
          let g = ends.get(to.context);
          if (!g) { g = step(to.context); call(link, g, [to]); ends.set(to.context, g); }
          call(f, node, [g, ...args.slice(1)]);
          return to;
        }
        // What the page has wired already can't be found any more: each sound
        // that starts from now on is turned down where it begins.
        if (!is(node, "AudioScheduledSourceNode") && !is(node, "MediaStreamAudioSourceNode")) return call(f, node, args);
        let g = own.get(node);
        if (!g) g = step(node.context);
        call(f, g, [to, ...args.slice(1)]); // a wrong one throws here
        if (!own.has(node)) { call(link, node, [g]); own.set(node, g); }
        return to;
      });
      cut = over(AudioNode.prototype, "disconnect", (f, node, args) => {
        const g = own.get(node);
        if (g) {
          if (!(args[0] instanceof AudioNode)) { own.delete(node); call(cut, g, []); return call(f, node, args); }
          try { return call(cut, g, args); } catch { return call(f, node, args); } // wired before
        }
        const end = is(args[0], "AudioDestinationNode") && ends.get(args[0].context);
        return call(f, node, end ? [end, ...args.slice(1)] : args);
      });
    }

    return () => {
      document.querySelectorAll("video, audio").forEach(put);
      all(known, put);
      all(gains, (g) => { g.gain.value = level; });
    };
  }

  set(first);
})
