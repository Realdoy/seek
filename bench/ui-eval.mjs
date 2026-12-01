// node bench/ui-eval.mjs <devtools page websocket url> <javascript>
// Runs JavaScript in Seek's interface for bench/shots.ps1 (throwaway profile only).
const [, , url, expr] = process.argv;
const ws = new WebSocket(url);
ws.onopen = () => ws.send(JSON.stringify({ id: 1, method: "Runtime.evaluate", params: { expression: expr, awaitPromise: true } }));
ws.onmessage = (m) => {
  const d = JSON.parse(m.data);
  const x = d.result && d.result.exceptionDetails;
  if (x) console.log("ui error: " + expr + " -> " + (x.exception && x.exception.description));
  ws.close();
  process.exit(0);
};
ws.onerror = () => { console.log("ui: no connection"); process.exit(1); };
