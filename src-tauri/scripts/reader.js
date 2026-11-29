// Reading mode: the article and nothing around it. Uses Mozilla's
// Readability (Readability.js, Apache 2.0) and a calm page of Seek's own.
(function (dark) {
  if (typeof Readability !== "function") return "no-reader";
  const article = new Readability(document.cloneNode(true)).parse();
  if (!article || !article.content) return "no-article";
  const esc = (s) => String(s || "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
  const bg = dark ? "#1b1b1d" : "#fbfaf7", ink = dark ? "#e8e6e1" : "#1d1d1f", quiet = dark ? "#9a9890" : "#76746e";
  document.documentElement.innerHTML = `<head><meta charset="utf-8"><title>${esc(article.title)}</title><style>
    html{background:${bg};color:${ink}} body{max-width:680px;margin:0 auto;padding:64px 24px 120px;font:19px/1.65 Georgia,"Iowan Old Style",serif}
    h1{font:700 34px/1.2 system-ui,"Segoe UI",sans-serif;letter-spacing:-.02em;margin:0 0 12px}
    .by{font:14px system-ui,"Segoe UI",sans-serif;color:${quiet};margin-bottom:40px}
    img,video,figure{max-width:100%;height:auto} a{color:inherit} pre,code{font-size:15px;overflow:auto}
    blockquote{margin:0;padding-left:20px;border-left:3px solid ${quiet};color:${quiet}}
  </style></head><body><h1>${esc(article.title)}</h1><div class="by">${esc(article.byline || article.siteName || location.hostname)}</div>${article.content}</body>`;
  scrollTo(0, 0);
  return "ok";
})
