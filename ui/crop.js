// Choosing the part of a photo that becomes a profile picture: drag to move,
// wheel, slider or +/- to zoom, arrows to nudge. Only the cropped square
// (256 px) is kept, so the original costs nothing afterwards.
(function () {
  const { el } = Seek;
  const VIEW = 240, OUT = 256, MOST = 1600, MAX_FILE = 30 * 1024 * 1024;
  const TYPES = ["image/png", "image/jpeg", "image/webp"];

  // The file as a bitmap no bigger than needed (upright, whatever the camera did).
  async function read(file) {
    if (!TYPES.includes(file.type)) throw "Choose a PNG, JPG or WebP picture.";
    if (file.size > MAX_FILE) throw "That picture is too big (30 MB at most).";
    let img = await createImageBitmap(file, { imageOrientation: "from-image" }).catch(() => { throw "That file isn't a picture Seek can open."; });
    const k = MOST / Math.max(img.width, img.height);
    if (k < 1) {
      const small = await createImageBitmap(img, { resizeWidth: Math.max(1, Math.round(img.width * k)), resizeHeight: Math.max(1, Math.round(img.height * k)), resizeQuality: "high" });
      img.close();
      img = small;
    }
    return img;
  }

  // Resolves to { box, data() }: the control, and the cropped picture.
  Seek.cropper = async function (file, onChange) {
    const img = await read(file);
    const box = el("div", "crop");
    const canvas = el("canvas", "crop-view");
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    canvas.width = canvas.height = VIEW * dpr;
    canvas.tabIndex = 0;
    canvas.setAttribute("aria-label", "Your picture. Drag or use the arrow keys to move it, plus and minus to zoom.");
    const zoom = el("input", "crop-zoom");
    zoom.type = "range";
    zoom.min = 1;
    zoom.max = 6;
    zoom.step = 0.01;
    zoom.value = 1;
    zoom.setAttribute("aria-label", "Zoom");

    const cover = VIEW / Math.min(img.width, img.height); // zoom 1 just fills the circle
    let z = 1, x = 0, y = 0; // x, y: how far the picture's centre is from the circle's

    function paint(g, size) {
      const k = size / VIEW, w = img.width * cover * z, h = img.height * cover * z;
      g.clearRect(0, 0, size, size);
      g.imageSmoothingQuality = "high";
      g.drawImage(img, (VIEW / 2 + x - w / 2) * k, (VIEW / 2 + y - h / 2) * k, w * k, h * k);
    }
    let queued = false;
    function draw() {
      const mx = (img.width * cover * z - VIEW) / 2, my = (img.height * cover * z - VIEW) / 2;
      x = Math.max(-mx, Math.min(mx, x));
      y = Math.max(-my, Math.min(my, y));
      paint(canvas.getContext("2d"), canvas.width);
      if (queued) return;
      queued = true;
      requestAnimationFrame(() => { queued = false; onChange && onChange(); });
    }
    function zoomTo(next) {
      next = Math.max(1, Math.min(6, next));
      x *= next / z;
      y *= next / z;
      z = next;
      zoom.value = z;
      draw();
    }
    let from = null;
    canvas.addEventListener("pointerdown", (e) => {
      if (e.button) return;
      from = [e.clientX - x, e.clientY - y];
      canvas.setPointerCapture(e.pointerId);
    });
    canvas.addEventListener("pointermove", (e) => {
      if (!from) return;
      x = e.clientX - from[0];
      y = e.clientY - from[1];
      draw();
    });
    for (const ev of ["pointerup", "pointercancel"]) canvas.addEventListener(ev, () => (from = null));
    canvas.addEventListener("wheel", (e) => { e.preventDefault(); zoomTo(z * Math.exp(-e.deltaY / 500)); }, { passive: false });
    canvas.addEventListener("keydown", (e) => {
      const step = e.shiftKey ? 20 : 4;
      const move = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[e.key];
      if (move) { x += move[0]; y += move[1]; draw(); }
      else if (e.key === "+" || e.key === "=") zoomTo(z * 1.1);
      else if (e.key === "-") zoomTo(z / 1.1);
      else return;
      e.preventDefault();
    });
    zoom.addEventListener("input", () => zoomTo(Number(zoom.value)));
    box.append(canvas, zoom);
    draw();

    const out = el("canvas");
    out.width = out.height = OUT;
    return {
      box,
      data() {
        paint(out.getContext("2d"), OUT);
        return out.toDataURL("image/webp", 0.85);
      },
      done: () => img.close(),
    };
  };
})();
